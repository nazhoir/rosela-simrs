// SPDX-License-Identifier: AGPL-3.0-or-later
//! The data and the commands that act on it. Every command runs with the
//! store locked, so a `MULTI`/`EXEC` block is atomic like in Redis.

use crate::resp::Reply;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

type Bytes = Vec<u8>;

/// A stream entry ID: milliseconds and a sequence number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct StreamId(pub u64, pub u64);

impl StreamId {
    fn format(self) -> String {
        format!("{}-{}", self.0, self.1)
    }

    fn parse(value: &[u8]) -> Option<Self> {
        let s = std::str::from_utf8(value).ok()?;
        match s.split_once('-') {
            Some((ms, seq)) => Some(StreamId(ms.parse().ok()?, seq.parse().ok()?)),
            None => Some(StreamId(s.parse().ok()?, 0)),
        }
    }
}

#[derive(Debug, Default)]
struct Group {
    last_delivered: StreamId,
    /// Delivered but not yet acknowledged, with the consumer it went to.
    pending: BTreeMap<StreamId, Bytes>,
}

#[derive(Debug, Default)]
struct Stream {
    entries: BTreeMap<StreamId, Vec<(Bytes, Bytes)>>,
    last_id: StreamId,
    groups: HashMap<Bytes, Group>,
}

#[derive(Debug)]
enum Value {
    Str(Bytes),
    Hash(HashMap<Bytes, Bytes>),
    Set(HashSet<Bytes>),
    Stream(Stream),
}

#[derive(Debug)]
struct Entry {
    value: Value,
    expires_at: Option<Instant>,
}

const WRONGTYPE: &str = "WRONGTYPE Operation against a key holding the wrong kind of value";
const NOT_INT: &str = "ERR value is not an integer or out of range";
const SYNTAX: &str = "ERR syntax error";

fn wrong_args(name: &str) -> Reply {
    Reply::err(format!(
        "ERR wrong number of arguments for '{}' command",
        name.to_ascii_lowercase()
    ))
}

fn parse_i64(value: &[u8]) -> Option<i64> {
    std::str::from_utf8(value).ok()?.parse().ok()
}

fn upper(value: &[u8]) -> String {
    String::from_utf8_lossy(value).to_ascii_uppercase()
}

/// What a blocking `XREADGROUP` needs to wait.
pub enum Outcome {
    Reply(Reply),
    /// Nothing to read yet: try again when a stream changes, until the
    /// timeout (`None` waits forever).
    Block(Option<Duration>),
}

#[derive(Debug, Default)]
pub struct Store {
    data: HashMap<Bytes, Entry>,
}

impl Store {
    fn live(&mut self, key: &[u8], now: Instant) -> Option<&mut Entry> {
        let expired = self
            .data
            .get(key)
            .is_some_and(|e| e.expires_at.is_some_and(|at| at <= now));
        if expired {
            self.data.remove(key);
        }
        self.data.get_mut(key)
    }

    /// Removes expired keys. Reads also skip them, so this only frees memory.
    pub fn sweep(&mut self, now: Instant) {
        self.data
            .retain(|_, e| e.expires_at.is_none_or(|at| at > now));
    }

    fn remove_if_empty(&mut self, key: &[u8]) {
        let empty = match self.data.get(key).map(|e| &e.value) {
            Some(Value::Hash(h)) => h.is_empty(),
            Some(Value::Set(s)) => s.is_empty(),
            _ => false,
        };
        if empty {
            self.data.remove(key);
        }
    }

    /// Runs one command. `allow_block` is false inside `MULTI`.
    pub fn execute(&mut self, args: &[Bytes], now: Instant, allow_block: bool) -> Outcome {
        let name = upper(&args[0]);
        let reply = match name.as_str() {
            "GET" => self.get(args, now),
            "SET" => self.set(args, now),
            "SETEX" | "PSETEX" => self.setex(&name, args, now),
            "GETDEL" => self.getdel(args, now),
            "DEL" | "UNLINK" => self.del(args, now),
            "EXISTS" => self.exists(args, now),
            "EXPIRE" | "PEXPIRE" => self.expire(&name, args, now),
            "TTL" | "PTTL" => self.ttl(&name, args, now),
            "PERSIST" => self.persist(args, now),
            "INCR" | "INCRBY" | "DECR" | "DECRBY" => self.incr(&name, args, now),
            "HSET" | "HMSET" => self.hset(&name, args, now),
            "HGET" => self.hget(args, now),
            "HGETALL" => self.hgetall(args, now),
            "HDEL" => self.hdel(args, now),
            "HINCRBY" => self.hincrby(args, now),
            "SADD" => self.sadd(args, now),
            "SREM" => self.srem(args, now),
            "SMEMBERS" => self.smembers(args, now),
            "SISMEMBER" => self.sismember(args, now),
            "SCARD" => self.scard(args, now),
            "XADD" => self.xadd(args, now),
            "XLEN" => self.xlen(args, now),
            "XGROUP" => self.xgroup(args, now),
            "XACK" => self.xack(args, now),
            "XREADGROUP" => return self.xreadgroup(args, now, allow_block),
            "DBSIZE" => {
                self.sweep(now);
                Reply::Int(self.data.len() as i64)
            }
            "FLUSHDB" | "FLUSHALL" => {
                self.data.clear();
                Reply::ok()
            }
            _ => Reply::err(format!(
                "ERR unknown command '{}'",
                String::from_utf8_lossy(&args[0])
            )),
        };
        Outcome::Reply(reply)
    }

    fn get(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("get");
        }
        match self.live(&args[1], now).map(|e| &e.value) {
            None => Reply::Nil,
            Some(Value::Str(v)) => Reply::bulk(v.clone()),
            Some(_) => Reply::err(WRONGTYPE),
        }
    }

    fn set(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 3 {
            return wrong_args("set");
        }
        let (mut ttl, mut nx, mut xx, mut keep_ttl, mut get) = (None, false, false, false, false);
        let mut i = 3;
        while i < args.len() {
            match upper(&args[i]).as_str() {
                opt @ ("EX" | "PX") => {
                    let Some(n) = args.get(i + 1).and_then(|v| parse_i64(v)) else {
                        return Reply::err(SYNTAX);
                    };
                    if n <= 0 {
                        return Reply::err("ERR invalid expire time in 'set' command");
                    }
                    let n = n as u64;
                    ttl = Some(if opt == "EX" {
                        Duration::from_secs(n)
                    } else {
                        Duration::from_millis(n)
                    });
                    i += 2;
                    continue;
                }
                "NX" => nx = true,
                "XX" => xx = true,
                "KEEPTTL" => keep_ttl = true,
                "GET" => get = true,
                _ => return Reply::err(SYNTAX),
            }
            i += 1;
        }
        if (nx && xx) || (keep_ttl && ttl.is_some()) {
            return Reply::err(SYNTAX);
        }
        let key = &args[1];
        let existing = self.live(key, now);
        let old = match existing.as_ref().map(|e| &e.value) {
            None => None,
            Some(Value::Str(v)) => Some(v.clone()),
            Some(_) if get => return Reply::err(WRONGTYPE),
            Some(_) => None,
        };
        let exists = existing.is_some();
        let kept = existing.and_then(|e| e.expires_at).filter(|_| keep_ttl);
        let old_reply = || old.clone().map_or(Reply::Nil, Reply::Bulk);
        if (nx && exists) || (xx && !exists) {
            return if get { old_reply() } else { Reply::Nil };
        }
        self.data.insert(
            key.clone(),
            Entry {
                value: Value::Str(args[2].clone()),
                expires_at: ttl.map(|d| now + d).or(kept),
            },
        );
        if get { old_reply() } else { Reply::ok() }
    }

    fn setex(&mut self, name: &str, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 4 {
            return wrong_args(name);
        }
        let Some(n) = parse_i64(&args[2]) else {
            return Reply::err(NOT_INT);
        };
        if n <= 0 {
            return Reply::err(format!(
                "ERR invalid expire time in '{}' command",
                name.to_ascii_lowercase()
            ));
        }
        let ttl = if name == "PSETEX" {
            Duration::from_millis(n as u64)
        } else {
            Duration::from_secs(n as u64)
        };
        self.data.insert(
            args[1].clone(),
            Entry {
                value: Value::Str(args[3].clone()),
                expires_at: Some(now + ttl),
            },
        );
        Reply::ok()
    }

    fn getdel(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("getdel");
        }
        match self.live(&args[1], now).map(|e| &e.value) {
            None => Reply::Nil,
            Some(Value::Str(_)) => match self.data.remove(&args[1]).map(|e| e.value) {
                Some(Value::Str(v)) => Reply::Bulk(v),
                _ => Reply::Nil,
            },
            Some(_) => Reply::err(WRONGTYPE),
        }
    }

    fn del(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 2 {
            return wrong_args("del");
        }
        let mut n = 0;
        for key in &args[1..] {
            if self.live(key, now).is_some() {
                self.data.remove(key);
                n += 1;
            }
        }
        Reply::Int(n)
    }

    fn exists(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 2 {
            return wrong_args("exists");
        }
        let n = args[1..]
            .iter()
            .filter(|k| self.live(k, now).is_some())
            .count();
        Reply::Int(n as i64)
    }

    fn expire(&mut self, name: &str, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 3 || args.len() > 4 {
            return wrong_args(name);
        }
        let Some(n) = parse_i64(&args[2]) else {
            return Reply::err(NOT_INT);
        };
        let condition = args.get(3).map(|c| upper(c));
        let Some(entry) = self.live(&args[1], now) else {
            return Reply::Int(0);
        };
        let at = if n <= 0 {
            now
        } else if name == "PEXPIRE" {
            now + Duration::from_millis(n as u64)
        } else {
            now + Duration::from_secs(n as u64)
        };
        let allowed = match condition.as_deref() {
            None => true,
            Some("NX") => entry.expires_at.is_none(),
            Some("XX") => entry.expires_at.is_some(),
            Some("GT") => entry.expires_at.is_some_and(|cur| at > cur),
            Some("LT") => entry.expires_at.is_none_or(|cur| at < cur),
            Some(_) => return Reply::err(SYNTAX),
        };
        if !allowed {
            return Reply::Int(0);
        }
        if n <= 0 {
            self.data.remove(&args[1]);
        } else {
            entry.expires_at = Some(at);
        }
        Reply::Int(1)
    }

    fn ttl(&mut self, name: &str, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args(name);
        }
        match self.live(&args[1], now) {
            None => Reply::Int(-2),
            Some(Entry {
                expires_at: None, ..
            }) => Reply::Int(-1),
            Some(Entry {
                expires_at: Some(at),
                ..
            }) => {
                let left = at.saturating_duration_since(now).as_millis() as i64;
                Reply::Int(if name == "PTTL" {
                    left
                } else {
                    (left + 500) / 1000
                })
            }
        }
    }

    fn persist(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("persist");
        }
        match self.live(&args[1], now) {
            Some(e) if e.expires_at.is_some() => {
                e.expires_at = None;
                Reply::Int(1)
            }
            _ => Reply::Int(0),
        }
    }

    fn incr(&mut self, name: &str, args: &[Bytes], now: Instant) -> Reply {
        let by = match (name, args.len()) {
            ("INCR", 2) => 1,
            ("DECR", 2) => -1,
            ("INCRBY", 3) | ("DECRBY", 3) => match parse_i64(&args[2]) {
                Some(n) if name == "DECRBY" => match n.checked_neg() {
                    Some(n) => n,
                    None => return Reply::err(NOT_INT),
                },
                Some(n) => n,
                None => return Reply::err(NOT_INT),
            },
            _ => return wrong_args(name),
        };
        let key = &args[1];
        // INCR keeps the key's expiry, like Redis.
        let (current, expires_at) = match self.live(key, now) {
            None => (0, None),
            Some(Entry {
                value: Value::Str(v),
                expires_at,
            }) => match parse_i64(v) {
                Some(n) => (n, *expires_at),
                None => return Reply::err(NOT_INT),
            },
            Some(_) => return Reply::err(WRONGTYPE),
        };
        let Some(next) = current.checked_add(by) else {
            return Reply::err("ERR increment or decrement would overflow");
        };
        self.data.insert(
            key.clone(),
            Entry {
                value: Value::Str(next.to_string().into_bytes()),
                expires_at,
            },
        );
        Reply::Int(next)
    }

    fn hash_mut(
        &mut self,
        key: &[u8],
        now: Instant,
        create: bool,
    ) -> Result<Option<&mut HashMap<Bytes, Bytes>>, Reply> {
        if self.live(key, now).is_none() {
            if !create {
                return Ok(None);
            }
            self.data.insert(
                key.to_vec(),
                Entry {
                    value: Value::Hash(HashMap::new()),
                    expires_at: None,
                },
            );
        }
        match self.data.get_mut(key).map(|e| &mut e.value) {
            Some(Value::Hash(h)) => Ok(Some(h)),
            Some(_) => Err(Reply::err(WRONGTYPE)),
            None => Ok(None),
        }
    }

    fn hset(&mut self, name: &str, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 4 || !args.len().is_multiple_of(2) {
            return wrong_args(name);
        }
        let hash = match self.hash_mut(&args[1], now, true) {
            Ok(Some(h)) => h,
            Ok(None) => return Reply::Int(0),
            Err(e) => return e,
        };
        let mut added = 0;
        for pair in args[2..].chunks(2) {
            if hash.insert(pair[0].clone(), pair[1].clone()).is_none() {
                added += 1;
            }
        }
        if name == "HMSET" {
            Reply::ok()
        } else {
            Reply::Int(added)
        }
    }

    fn hget(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 3 {
            return wrong_args("hget");
        }
        match self.hash_mut(&args[1], now, false) {
            Ok(Some(h)) => h.get(&args[2]).cloned().map_or(Reply::Nil, Reply::Bulk),
            Ok(None) => Reply::Nil,
            Err(e) => e,
        }
    }

    fn hgetall(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("hgetall");
        }
        match self.hash_mut(&args[1], now, false) {
            Ok(Some(h)) => Reply::Array(
                h.iter()
                    .flat_map(|(k, v)| [Reply::bulk(k.clone()), Reply::bulk(v.clone())])
                    .collect(),
            ),
            Ok(None) => Reply::Array(Vec::new()),
            Err(e) => e,
        }
    }

    fn hdel(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 3 {
            return wrong_args("hdel");
        }
        let n = match self.hash_mut(&args[1], now, false) {
            Ok(Some(h)) => args[2..].iter().filter(|f| h.remove(*f).is_some()).count(),
            Ok(None) => 0,
            Err(e) => return e,
        };
        self.remove_if_empty(&args[1]);
        Reply::Int(n as i64)
    }

    fn hincrby(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 4 {
            return wrong_args("hincrby");
        }
        let Some(by) = parse_i64(&args[3]) else {
            return Reply::err(NOT_INT);
        };
        let hash = match self.hash_mut(&args[1], now, true) {
            Ok(Some(h)) => h,
            Ok(None) => return Reply::Int(0),
            Err(e) => return e,
        };
        let current = match hash.get(&args[2]) {
            None => 0,
            Some(v) => match parse_i64(v) {
                Some(n) => n,
                None => return Reply::err("ERR hash value is not an integer"),
            },
        };
        let Some(next) = current.checked_add(by) else {
            return Reply::err("ERR increment or decrement would overflow");
        };
        hash.insert(args[2].clone(), next.to_string().into_bytes());
        Reply::Int(next)
    }

    fn set_mut(
        &mut self,
        key: &[u8],
        now: Instant,
        create: bool,
    ) -> Result<Option<&mut HashSet<Bytes>>, Reply> {
        if self.live(key, now).is_none() {
            if !create {
                return Ok(None);
            }
            self.data.insert(
                key.to_vec(),
                Entry {
                    value: Value::Set(HashSet::new()),
                    expires_at: None,
                },
            );
        }
        match self.data.get_mut(key).map(|e| &mut e.value) {
            Some(Value::Set(s)) => Ok(Some(s)),
            Some(_) => Err(Reply::err(WRONGTYPE)),
            None => Ok(None),
        }
    }

    fn sadd(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 3 {
            return wrong_args("sadd");
        }
        match self.set_mut(&args[1], now, true) {
            Ok(Some(s)) => {
                Reply::Int(args[2..].iter().filter(|m| s.insert((*m).clone())).count() as i64)
            }
            Ok(None) => Reply::Int(0),
            Err(e) => e,
        }
    }

    fn srem(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 3 {
            return wrong_args("srem");
        }
        let n = match self.set_mut(&args[1], now, false) {
            Ok(Some(s)) => args[2..].iter().filter(|m| s.remove(*m)).count(),
            Ok(None) => 0,
            Err(e) => return e,
        };
        self.remove_if_empty(&args[1]);
        Reply::Int(n as i64)
    }

    fn smembers(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("smembers");
        }
        match self.set_mut(&args[1], now, false) {
            Ok(Some(s)) => Reply::Array(s.iter().map(|m| Reply::bulk(m.clone())).collect()),
            Ok(None) => Reply::Array(Vec::new()),
            Err(e) => e,
        }
    }

    fn sismember(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 3 {
            return wrong_args("sismember");
        }
        match self.set_mut(&args[1], now, false) {
            Ok(Some(s)) => Reply::Int(i64::from(s.contains(&args[2]))),
            Ok(None) => Reply::Int(0),
            Err(e) => e,
        }
    }

    fn scard(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("scard");
        }
        match self.set_mut(&args[1], now, false) {
            Ok(Some(s)) => Reply::Int(s.len() as i64),
            Ok(None) => Reply::Int(0),
            Err(e) => e,
        }
    }

    fn stream_mut(&mut self, key: &[u8], now: Instant) -> Result<Option<&mut Stream>, Reply> {
        match self.live(key, now).map(|e| &mut e.value) {
            None => Ok(None),
            Some(Value::Stream(s)) => Ok(Some(s)),
            Some(_) => Err(Reply::err(WRONGTYPE)),
        }
    }

    fn create_stream(&mut self, key: &[u8]) {
        self.data.insert(
            key.to_vec(),
            Entry {
                value: Value::Stream(Stream::default()),
                expires_at: None,
            },
        );
    }

    fn xadd(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 5 || args.len().is_multiple_of(2) {
            return wrong_args("xadd");
        }
        match self.stream_mut(&args[1], now) {
            Ok(Some(_)) => {}
            Ok(None) => self.create_stream(&args[1]),
            Err(e) => return e,
        }
        let Ok(Some(stream)) = self.stream_mut(&args[1], now) else {
            return Reply::err(WRONGTYPE);
        };
        let id = if args[2] == b"*" {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            if ms > stream.last_id.0 {
                StreamId(ms, 0)
            } else {
                StreamId(stream.last_id.0, stream.last_id.1 + 1)
            }
        } else {
            match StreamId::parse(&args[2]) {
                Some(id) if id > stream.last_id => id,
                Some(_) => {
                    return Reply::err(
                        "ERR The ID specified in XADD is equal or smaller than the target stream top item",
                    );
                }
                None => {
                    return Reply::err(
                        "ERR Invalid stream ID specified as stream command argument",
                    );
                }
            }
        };
        let fields = args[3..]
            .chunks(2)
            .map(|p| (p[0].clone(), p[1].clone()))
            .collect();
        stream.entries.insert(id, fields);
        stream.last_id = id;
        Reply::bulk(id.format())
    }

    fn xlen(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() != 2 {
            return wrong_args("xlen");
        }
        match self.stream_mut(&args[1], now) {
            Ok(Some(s)) => Reply::Int(s.entries.len() as i64),
            Ok(None) => Reply::Int(0),
            Err(e) => e,
        }
    }

    fn xgroup(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 2 {
            return wrong_args("xgroup");
        }
        match upper(&args[1]).as_str() {
            "CREATE" => {
                if args.len() < 5 {
                    return wrong_args("xgroup");
                }
                let mkstream = args[5..].iter().any(|a| upper(a) == "MKSTREAM");
                match self.stream_mut(&args[2], now) {
                    Ok(Some(_)) => {}
                    Ok(None) if mkstream => self.create_stream(&args[2]),
                    Ok(None) => {
                        return Reply::err(
                            "ERR The XGROUP subcommand requires the key to exist. Note that for CREATE you may want to use the MKSTREAM option to create an empty stream automatically.",
                        );
                    }
                    Err(e) => return e,
                }
                let Ok(Some(stream)) = self.stream_mut(&args[2], now) else {
                    return Reply::err(WRONGTYPE);
                };
                if stream.groups.contains_key(&args[3]) {
                    return Reply::err("BUSYGROUP Consumer Group name already exists");
                }
                let start = if args[4] == b"$" {
                    stream.last_id
                } else {
                    match StreamId::parse(&args[4]) {
                        Some(id) => id,
                        None => {
                            return Reply::err(
                                "ERR Invalid stream ID specified as stream command argument",
                            );
                        }
                    }
                };
                stream.groups.insert(
                    args[3].clone(),
                    Group {
                        last_delivered: start,
                        pending: BTreeMap::new(),
                    },
                );
                Reply::ok()
            }
            "DESTROY" => {
                if args.len() != 4 {
                    return wrong_args("xgroup");
                }
                match self.stream_mut(&args[2], now) {
                    Ok(Some(s)) => Reply::Int(i64::from(s.groups.remove(&args[3]).is_some())),
                    Ok(None) => Reply::err("ERR The XGROUP subcommand requires the key to exist."),
                    Err(e) => e,
                }
            }
            _ => Reply::err(SYNTAX),
        }
    }

    fn xack(&mut self, args: &[Bytes], now: Instant) -> Reply {
        if args.len() < 4 {
            return wrong_args("xack");
        }
        let stream = match self.stream_mut(&args[1], now) {
            Ok(Some(s)) => s,
            Ok(None) => return Reply::Int(0),
            Err(e) => return e,
        };
        let Some(group) = stream.groups.get_mut(&args[2]) else {
            return Reply::Int(0);
        };
        let n = args[3..]
            .iter()
            .filter_map(|id| StreamId::parse(id))
            .filter(|id| group.pending.remove(id).is_some())
            .count();
        Reply::Int(n as i64)
    }

    fn xreadgroup(&mut self, args: &[Bytes], now: Instant, allow_block: bool) -> Outcome {
        let reply = |r| Outcome::Reply(r);
        // XREADGROUP GROUP g c [COUNT n] [BLOCK ms] [NOACK] STREAMS k... id...
        if args.len() < 7 || upper(&args[1]) != "GROUP" {
            return reply(Reply::err(SYNTAX));
        }
        let (group_name, consumer) = (&args[2], &args[3]);
        let (mut count, mut block, mut noack) = (None, None, false);
        let mut i = 4;
        let streams_at = loop {
            let Some(arg) = args.get(i) else {
                return reply(Reply::err(SYNTAX));
            };
            match upper(arg).as_str() {
                "COUNT" => match args.get(i + 1).and_then(|v| parse_i64(v)) {
                    Some(n) if n > 0 => {
                        count = Some(n as usize);
                        i += 2;
                    }
                    _ => return reply(Reply::err(SYNTAX)),
                },
                "BLOCK" => match args.get(i + 1).and_then(|v| parse_i64(v)) {
                    Some(n) if n >= 0 => {
                        block = Some(n as u64);
                        i += 2;
                    }
                    _ => return reply(Reply::err(SYNTAX)),
                },
                "NOACK" => {
                    noack = true;
                    i += 1;
                }
                "STREAMS" => break i + 1,
                _ => return reply(Reply::err(SYNTAX)),
            }
        };
        let rest = &args[streams_at..];
        if rest.is_empty() || !rest.len().is_multiple_of(2) {
            return reply(Reply::err(
                "ERR Unbalanced 'xreadgroup' list of streams: for each stream key an ID or '>' must be specified.",
            ));
        }
        let (keys, ids) = rest.split_at(rest.len() / 2);
        let mut out = Vec::new();
        let mut only_new = true;
        for (key, id) in keys.iter().zip(ids) {
            let stream = match self.stream_mut(key, now) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    return reply(Reply::err(format!(
                        "NOGROUP No such key '{}' or consumer group '{}' in XREADGROUP with GROUP option",
                        String::from_utf8_lossy(key),
                        String::from_utf8_lossy(group_name)
                    )));
                }
                Err(e) => return reply(e),
            };
            let Some(group) = stream.groups.get_mut(group_name) else {
                return reply(Reply::err(format!(
                    "NOGROUP No such key '{}' or consumer group '{}' in XREADGROUP with GROUP option",
                    String::from_utf8_lossy(key),
                    String::from_utf8_lossy(group_name)
                )));
            };
            let limit = count.unwrap_or(usize::MAX);
            let mut entries = Vec::new();
            if id.as_slice() == b">" {
                let new: Vec<StreamId> = stream
                    .entries
                    .range((
                        std::ops::Bound::Excluded(group.last_delivered),
                        std::ops::Bound::Unbounded,
                    ))
                    .take(limit)
                    .map(|(id, _)| *id)
                    .collect();
                for entry_id in new {
                    group.last_delivered = entry_id;
                    if !noack {
                        group.pending.insert(entry_id, consumer.clone());
                    }
                    entries.push(entry_reply(entry_id, &stream.entries[&entry_id]));
                }
            } else {
                // Re-read this consumer's pending entries after the given ID.
                only_new = false;
                let Some(after) = StreamId::parse(id) else {
                    return reply(Reply::err(
                        "ERR Invalid stream ID specified as stream command argument",
                    ));
                };
                for (entry_id, owner) in group
                    .pending
                    .range((std::ops::Bound::Excluded(after), std::ops::Bound::Unbounded))
                {
                    if entries.len() >= limit {
                        break;
                    }
                    if owner == consumer {
                        match stream.entries.get(entry_id) {
                            Some(fields) => entries.push(entry_reply(*entry_id, fields)),
                            None => entries.push(Reply::Array(vec![
                                Reply::bulk(entry_id.format()),
                                Reply::NilArray,
                            ])),
                        }
                    }
                }
            }
            if !entries.is_empty() || !only_new {
                out.push(Reply::Array(vec![
                    Reply::bulk(key.clone()),
                    Reply::Array(entries),
                ]));
            }
        }
        if out.is_empty() {
            return match block {
                Some(ms) if allow_block => {
                    Outcome::Block((ms > 0).then(|| Duration::from_millis(ms)))
                }
                _ => reply(Reply::NilArray),
            };
        }
        reply(Reply::Array(out))
    }
}

fn entry_reply(id: StreamId, fields: &[(Bytes, Bytes)]) -> Reply {
    Reply::Array(vec![
        Reply::bulk(id.format()),
        Reply::Array(
            fields
                .iter()
                .flat_map(|(f, v)| [Reply::bulk(f.clone()), Reply::bulk(v.clone())])
                .collect(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(store: &mut Store, now: Instant, cmd: &str) -> Reply {
        let args: Vec<Bytes> = cmd.split(' ').map(|s| s.as_bytes().to_vec()).collect();
        match store.execute(&args, now, false) {
            Outcome::Reply(r) => r,
            Outcome::Block(_) => Reply::err("blocked"),
        }
    }

    #[test]
    fn keys_expire() {
        let mut s = Store::default();
        let t = Instant::now();
        assert_eq!(run(&mut s, t, "SET a 1 EX 10"), Reply::ok());
        assert_eq!(run(&mut s, t, "TTL a"), Reply::Int(10));
        assert_eq!(
            run(&mut s, t + Duration::from_secs(10), "GET a"),
            Reply::Nil
        );
        assert_eq!(run(&mut s, t, "TTL a"), Reply::Int(-2));
    }

    #[test]
    fn set_nx_only_sets_missing_keys() {
        let mut s = Store::default();
        let t = Instant::now();
        assert_eq!(run(&mut s, t, "SET a 1 NX EX 5"), Reply::ok());
        assert_eq!(run(&mut s, t, "SET a 2 NX EX 5"), Reply::Nil);
        assert_eq!(run(&mut s, t, "GET a"), Reply::bulk("1"));
    }

    #[test]
    fn incr_keeps_the_expiry_and_expire_nx_does_not_extend_it() {
        let mut s = Store::default();
        let t = Instant::now();
        assert_eq!(run(&mut s, t, "INCRBY c 1"), Reply::Int(1));
        assert_eq!(run(&mut s, t, "EXPIRE c 60 NX"), Reply::Int(1));
        assert_eq!(run(&mut s, t, "INCRBY c 1"), Reply::Int(2));
        assert_eq!(run(&mut s, t, "EXPIRE c 600 NX"), Reply::Int(0));
        assert_eq!(run(&mut s, t, "TTL c"), Reply::Int(60));
    }

    #[test]
    fn wrong_type_is_an_error() {
        let mut s = Store::default();
        let t = Instant::now();
        run(&mut s, t, "SADD s a");
        assert_eq!(run(&mut s, t, "GET s"), Reply::err(WRONGTYPE));
        assert_eq!(run(&mut s, t, "SREM s a"), Reply::Int(1));
        assert_eq!(run(&mut s, t, "EXISTS s"), Reply::Int(0));
    }

    #[test]
    fn consumer_group_reads_new_entries_once() {
        let mut s = Store::default();
        let t = Instant::now();
        assert_eq!(run(&mut s, t, "XGROUP CREATE j g $ MKSTREAM"), Reply::ok());
        assert!(matches!(
            run(&mut s, t, "XGROUP CREATE j g $ MKSTREAM"),
            Reply::Error(e) if e.starts_with("BUSYGROUP")
        ));
        let Reply::Bulk(id) = run(&mut s, t, "XADD j * kind ping") else {
            panic!("no id");
        };
        let first = run(&mut s, t, "XREADGROUP GROUP g c COUNT 16 STREAMS j >");
        assert!(matches!(first, Reply::Array(ref keys) if keys.len() == 1));
        assert_eq!(
            run(&mut s, t, "XREADGROUP GROUP g c STREAMS j >"),
            Reply::NilArray
        );
        let ack = format!("XACK j g {}", String::from_utf8_lossy(&id));
        assert_eq!(run(&mut s, t, &ack), Reply::Int(1));
    }
}
