// SPDX-License-Identifier: AGPL-3.0-or-later
//! A small Redis-compatible store that runs inside the desktop app in the
//! single-PC mode, where no Redis or Valkey server is installed (neither
//! ships for Windows). It speaks RESP2 on a loopback port, so the API and
//! the worker use it through the same Redis client as in a server
//! installation, and it implements only the commands Rosela uses: strings
//! with expiry, hashes, sets, `MULTI`/`EXEC`, publish/subscribe and a
//! stream with one consumer group.
//!
//! Data lives in memory only. Losing it on restart means users sign in
//! again; nothing that must be kept is stored here (that is PostgreSQL's).
//! Every connection must send `AUTH` with the password first, because any
//! program on the computer can reach a loopback port.

pub mod resp;
pub mod store;

use resp::{ReadError, Reply, read_command};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use store::{Outcome, Store};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc};
use tokio::task::JoinHandle;

type Bytes = Vec<u8>;

#[derive(Default)]
struct PubSub {
    next_id: u64,
    /// Channel name to the connections subscribed to it.
    channels: HashMap<Bytes, HashMap<u64, mpsc::UnboundedSender<Bytes>>>,
}

impl PubSub {
    /// Ends a subscription; a channel without subscribers is dropped.
    fn leave(&mut self, channel: &Bytes, id: u64) {
        if let Some(subs) = self.channels.get_mut(channel) {
            subs.remove(&id);
            if subs.is_empty() {
                self.channels.remove(channel);
            }
        }
    }
}

struct Shared {
    store: Mutex<Store>,
    pubsub: Mutex<PubSub>,
    /// Woken after every write, for blocked `XREADGROUP` calls.
    changed: Notify,
    password: Option<Bytes>,
    connections: AtomicU64,
}

impl Shared {
    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pubsub(&self) -> std::sync::MutexGuard<'_, PubSub> {
        self.pubsub.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A running store. Dropping it stops accepting connections.
pub struct LocalKv {
    addr: SocketAddr,
    password: Option<String>,
    accept: JoinHandle<()>,
    sweeper: JoinHandle<()>,
}

impl LocalKv {
    /// Starts listening on `bind` (use port 0 for any free port). With a
    /// password, connections must authenticate before anything else.
    pub async fn start(bind: SocketAddr, password: Option<String>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(bind).await?;
        let addr = listener.local_addr()?;
        let shared = Arc::new(Shared {
            store: Mutex::new(Store::default()),
            pubsub: Mutex::new(PubSub::default()),
            changed: Notify::new(),
            password: password.clone().map(String::into_bytes),
            connections: AtomicU64::new(0),
        });
        let accept = tokio::spawn(accept_loop(listener, shared.clone()));
        let sweeper = tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(60));
            loop {
                every.tick().await;
                shared.store().sweep(Instant::now());
            }
        });
        tracing::info!(%addr, "local key-value store listening");
        Ok(Self {
            addr,
            password,
            accept,
            sweeper,
        })
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The URL to give the Redis client.
    pub fn url(&self) -> String {
        match &self.password {
            Some(p) => format!("redis://:{}@{}/", url_escape(p), self.addr),
            None => format!("redis://{}/", self.addr),
        }
    }
}

impl Drop for LocalKv {
    fn drop(&mut self) {
        self.accept.abort();
        self.sweeper.abort();
    }
}

fn url_escape(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

async fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    loop {
        match listener.accept().await {
            Ok((socket, _)) => {
                let _ = socket.set_nodelay(true);
                let shared = shared.clone();
                tokio::spawn(async move {
                    shared.connections.fetch_add(1, Ordering::Relaxed);
                    if let Err(err) = serve(socket, &shared).await {
                        tracing::debug!(error = ?err, "local key-value connection closed");
                    }
                    shared.connections.fetch_sub(1, Ordering::Relaxed);
                });
            }
            Err(err) => {
                tracing::warn!(error = ?err, "local key-value accept failed");
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    }
}

/// Compares without stopping at the first different byte.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

struct Connection {
    id: Option<u64>,
    authenticated: bool,
    queued: Option<Vec<Vec<Bytes>>>,
    subscribed: HashSet<Bytes>,
    sender: mpsc::UnboundedSender<Bytes>,
}

enum Incoming {
    Command(Vec<Bytes>),
    Closed,
    Failed(std::io::Error),
    Protocol(&'static str),
}

async fn serve(socket: TcpStream, shared: &Shared) -> std::io::Result<()> {
    let (read, mut write) = socket.into_split();
    // Reading runs in its own task: a partly read command is never lost
    // when a published message is written in between.
    let (commands_tx, mut commands) = mpsc::channel::<Incoming>(64);
    let reader_task = tokio::spawn(async move {
        let mut reader = BufReader::new(read);
        loop {
            let item = match read_command(&mut reader).await {
                Ok(args) => Incoming::Command(args),
                Err(ReadError::Closed) => Incoming::Closed,
                Err(ReadError::Io(e)) => Incoming::Failed(e),
                Err(ReadError::Protocol(why)) => Incoming::Protocol(why),
            };
            let last = !matches!(item, Incoming::Command(_));
            if commands_tx.send(item).await.is_err() || last {
                return;
            }
        }
    });
    let (sender, mut messages) = mpsc::unbounded_channel::<Bytes>();
    let mut conn = Connection {
        id: None,
        authenticated: shared.password.is_none(),
        queued: None,
        subscribed: HashSet::new(),
        sender,
    };
    let result = loop {
        let args = tokio::select! {
            incoming = commands.recv() => match incoming {
                Some(Incoming::Command(args)) => args,
                None | Some(Incoming::Closed) => break Ok(()),
                Some(Incoming::Failed(e)) => break Err(e),
                Some(Incoming::Protocol(why)) => {
                    let mut out = Vec::new();
                    Reply::err(format!("ERR Protocol error: {why}")).encode(&mut out);
                    let _ = write.write_all(&out).await;
                    break Ok(());
                }
            },
            Some(message) = messages.recv() => {
                if let Err(e) = write.write_all(&message).await {
                    break Err(e);
                }
                continue;
            }
        };
        let mut out = Vec::new();
        let quit = handle(&mut conn, shared, args, &mut out).await;
        if let Err(e) = write.write_all(&out).await {
            break Err(e);
        }
        if quit {
            break Ok(());
        }
    };
    reader_task.abort();
    if let Some(id) = conn.id {
        let mut pubsub = shared.pubsub();
        for channel in &conn.subscribed {
            pubsub.leave(channel, id);
        }
    }
    result
}

fn message(kind: &'static str, channel: &[u8], payload: Reply) -> Bytes {
    let mut out = Vec::new();
    Reply::Array(vec![
        Reply::bulk(kind),
        Reply::bulk(channel.to_vec()),
        payload,
    ])
    .encode(&mut out);
    out
}

fn authenticate(conn: &mut Connection, shared: &Shared, args: &[Bytes]) -> Reply {
    let given = match args.len() {
        2 => &args[1],
        3 => &args[2],
        _ => return Reply::err("ERR wrong number of arguments for 'auth' command"),
    };
    match &shared.password {
        Some(p) if same_secret(p, given) => {
            conn.authenticated = true;
            Reply::ok()
        }
        Some(_) => Reply::err("WRONGPASS invalid username-password pair or user is disabled."),
        None => Reply::err(
            "ERR AUTH <password> called without any password configured for the default user.",
        ),
    }
}

/// A command between MULTI and EXEC: queued, or the end of the transaction.
fn in_transaction(conn: &mut Connection, shared: &Shared, name: &str, args: Vec<Bytes>) -> Reply {
    match name {
        "EXEC" => {
            let commands = conn.queued.take().unwrap_or_default();
            let now = Instant::now();
            let replies: Vec<Reply> = {
                let mut store = shared.store();
                commands
                    .iter()
                    .map(|c| match store.execute(c, now, false) {
                        Outcome::Reply(r) => r,
                        Outcome::Block(_) => Reply::NilArray,
                    })
                    .collect()
            };
            shared.changed.notify_waiters();
            Reply::Array(replies)
        }
        "DISCARD" => {
            conn.queued = None;
            Reply::ok()
        }
        "MULTI" => Reply::err("ERR MULTI calls can not be nested"),
        _ => {
            conn.queued.get_or_insert_default().push(args);
            Reply::Simple("QUEUED")
        }
    }
}

fn ping(conn: &Connection, args: &[Bytes]) -> Reply {
    if !conn.subscribed.is_empty() {
        let payload = args.get(1).cloned().unwrap_or_default();
        return Reply::Array(vec![Reply::bulk("pong"), Reply::Bulk(payload)]);
    }
    match args.get(1) {
        Some(text) => Reply::bulk(text.clone()),
        None => Reply::Simple("PONG"),
    }
}

fn publish(shared: &Shared, channel: &Bytes, payload: &Bytes) -> Reply {
    let frame = message("message", channel, Reply::bulk(payload.clone()));
    let pubsub = shared.pubsub();
    let receivers = pubsub
        .channels
        .get(channel)
        .map(|subs| {
            subs.values()
                .filter(|s| s.send(frame.clone()).is_ok())
                .count()
        })
        .unwrap_or(0);
    Reply::Int(receivers as i64)
}

fn subscribe(conn: &mut Connection, shared: &Shared, channels: &[Bytes], out: &mut Bytes) {
    let mut pubsub = shared.pubsub();
    let id = *conn.id.get_or_insert_with(|| {
        pubsub.next_id += 1;
        pubsub.next_id
    });
    for channel in channels {
        pubsub
            .channels
            .entry(channel.clone())
            .or_default()
            .insert(id, conn.sender.clone());
        conn.subscribed.insert(channel.clone());
        out.extend(message(
            "subscribe",
            channel,
            Reply::Int(conn.subscribed.len() as i64),
        ));
    }
}

/// Leaves these channels, or all of them when none is named.
fn unsubscribe(conn: &mut Connection, shared: &Shared, channels: &[Bytes], out: &mut Bytes) {
    let channels: Vec<Bytes> = if !channels.is_empty() {
        channels.to_vec()
    } else {
        conn.subscribed.iter().cloned().collect()
    };
    let mut pubsub = shared.pubsub();
    for channel in channels {
        conn.subscribed.remove(&channel);
        if let Some(id) = conn.id {
            pubsub.leave(&channel, id);
        }
        out.extend(message(
            "unsubscribe",
            &channel,
            Reply::Int(conn.subscribed.len() as i64),
        ));
    }
}

/// Handles one command and writes its reply. Returns true to close.
async fn handle(conn: &mut Connection, shared: &Shared, args: Vec<Bytes>, out: &mut Bytes) -> bool {
    let name = String::from_utf8_lossy(&args[0]).to_ascii_uppercase();
    if name == "QUIT" {
        Reply::ok().encode(out);
        return true;
    }
    if name == "AUTH" {
        authenticate(conn, shared, &args).encode(out);
        return false;
    }
    if !conn.authenticated {
        Reply::err("NOAUTH Authentication required.").encode(out);
        return false;
    }
    if conn.queued.is_some() {
        in_transaction(conn, shared, &name, args).encode(out);
        return false;
    }
    match name.as_str() {
        "PING" => ping(conn, &args).encode(out),
        "ECHO" if args.len() == 2 => Reply::bulk(args[1].clone()).encode(out),
        "SELECT" => match args.get(1).map(|a| a.as_slice()) {
            Some(b"0") => Reply::ok().encode(out),
            _ => Reply::err("ERR DB index is out of range").encode(out),
        },
        // CLIENT SETINFO/SETNAME are sent by clients on connect.
        "CLIENT" => Reply::ok().encode(out),
        "INFO" => {
            Reply::bulk("# Server\r\nredis_version:7.2.0\r\nrosela_local_kv:1\r\n").encode(out)
        }
        "MULTI" => {
            conn.queued = Some(Vec::new());
            Reply::ok().encode(out);
        }
        "EXEC" => Reply::err("ERR EXEC without MULTI").encode(out),
        "DISCARD" => Reply::err("ERR DISCARD without MULTI").encode(out),
        "PUBLISH" if args.len() == 3 => publish(shared, &args[1], &args[2]).encode(out),
        "SUBSCRIBE" if args.len() >= 2 => subscribe(conn, shared, &args[1..], out),
        "UNSUBSCRIBE" => unsubscribe(conn, shared, &args[1..], out),
        _ => {
            let reply = run_blocking(shared, &args).await;
            reply.encode(out);
        }
    }
    false
}

/// Runs a data command, waiting for a stream write when it blocks.
async fn run_blocking(shared: &Shared, args: &[Bytes]) -> Reply {
    let deadline_from = Instant::now();
    loop {
        // Register for the wake-up before looking, so no write is missed.
        let changed = shared.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        let outcome = shared.store().execute(args, Instant::now(), true);
        match outcome {
            Outcome::Reply(reply) => {
                if args[0].eq_ignore_ascii_case(b"XADD") && !matches!(reply, Reply::Error(_)) {
                    shared.changed.notify_waiters();
                }
                return reply;
            }
            Outcome::Block(timeout) => match timeout {
                Some(t) => {
                    let left = t.saturating_sub(deadline_from.elapsed());
                    if left.is_zero() || tokio::time::timeout(left, changed).await.is_err() {
                        return Reply::NilArray;
                    }
                }
                None => changed.await,
            },
        }
    }
}
