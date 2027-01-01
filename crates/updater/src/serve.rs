// SPDX-License-Identifier: AGPL-3.0-or-later
//! Answers the API on a Unix socket: one request and one reply per
//! connection. Only root and the socket's group can connect.

use crate::host;
use crate::store::{Checked, Record, Store};
use crate::{Settings, blocked, now};
use anyhow::Context;
use rosela_release::agent::{Job, MAX_DELAY_MINUTES, Offer, Phase, Reply, Request, Status, codes};
use rosela_release::{Error, Version};
use std::os::unix::fs::{PermissionsExt, chown};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;

const MAX_REQUEST_BYTES: u64 = 4096;

pub struct Agent {
    settings: Settings,
    store: Store,
    http: reqwest::Client,
    /// Starting and calling off happen one at a time.
    turn: Mutex<()>,
}

fn refused(code: &str) -> Reply {
    Reply::Refused {
        code: code.into(),
        detail: None,
    }
}

impl From<Error> for RefusedWith {
    fn from(e: Error) -> Self {
        RefusedWith(Reply::Refused {
            code: e.code().into(),
            detail: Some(e.to_string()),
        })
    }
}

/// A refusal on its way out through `?`.
struct RefusedWith(Reply);

impl Agent {
    pub fn new(settings: Settings) -> anyhow::Result<Self> {
        Ok(Self {
            store: Store::new(&settings.state_dir)?,
            http: rosela_release::http_client()?,
            turn: Mutex::new(()),
            settings,
        })
    }

    pub fn status(&self) -> Status {
        let checked = self.store.checked();
        Status {
            kind: self.settings.kind,
            version: self.settings.version.clone(),
            // An offer from before the last update may not be newer now.
            offer: checked.offer.filter(|o| o.version > self.settings.version),
            checked_at: checked.at,
            job: self.store.record().map(|r| r.job),
        }
    }

    fn reply(&self) -> Reply {
        Reply::Status(Box::new(self.status()))
    }

    pub async fn answer(&self, request: Request) -> Reply {
        let result = match request {
            Request::Status {} => Ok(self.reply()),
            Request::Check {} => self.check().await,
            Request::Start {
                version,
                delay_minutes,
            } => self.start(version, delay_minutes).await,
            Request::Cancel {} => self.cancel().await,
        };
        result.unwrap_or_else(|RefusedWith(reply)| reply)
    }

    async fn check(&self) -> Result<Reply, RefusedWith> {
        let newest = match self.settings.newest(&self.http).await {
            Ok(m) => Some(m),
            Err(Error::NotFound) => None,
            Err(e) => return Err(e.into()),
        };
        let installed = &self.settings.version;
        let offer = match newest.filter(|m| m.is_update_for(installed)) {
            None => None,
            Some(m) => {
                let mut reason = blocked(&m, installed);
                if reason.is_none() {
                    // Say it now rather than after the button is pressed.
                    match self.settings.release(&self.http, installed).await {
                        Ok(_) => {}
                        Err(Error::NotFound) => reason = Some(codes::NOT_A_RELEASE),
                        Err(e) => return Err(e.into()),
                    }
                }
                Some(Offer {
                    page: self.settings.feed.page(&m.version),
                    version: m.version,
                    pub_date: m.pub_date,
                    blocked: reason.map(str::to_owned),
                })
            }
        };
        let checked = Checked {
            offer,
            at: Some(now()),
        };
        if let Err(err) = self.store.save_checked(&checked) {
            tracing::error!(error = ?err, "the check could not be saved");
        }
        Ok(self.reply())
    }

    async fn start(&self, version: Version, delay_minutes: u32) -> Result<Reply, RefusedWith> {
        let _turn = self.turn.lock().await;
        if delay_minutes > MAX_DELAY_MINUTES {
            return Err(RefusedWith(refused(codes::BAD_DELAY)));
        }
        if self.settings.public_key.is_none() {
            return Err(Error::NoKey.into());
        }
        if version <= self.settings.version {
            return Err(RefusedWith(refused(codes::NOT_NEWER)));
        }
        if self.store.record().is_some_and(|r| !r.job.phase.ended()) {
            return Err(RefusedWith(refused(codes::BUSY)));
        }
        // Whoever can reach the socket cannot pick another signed release,
        // such as a pre-release or one with a known fault.
        let offer = self.store.checked().offer;
        if offer.is_none_or(|o| o.version != version || o.blocked.is_some()) {
            return Err(RefusedWith(refused(codes::NOT_OFFERED)));
        }
        self.store.clear_cancel();
        let _ = std::fs::remove_file(self.store.log_file());
        let record = Record {
            job: Job {
                from: self.settings.version.clone(),
                to: version,
                phase: Phase::Preparing,
                failed_in: None,
                progress: None,
                planned_at: now() + i64::from(delay_minutes) * 60,
                started_at: now(),
                finished_at: None,
                error: None,
                detail: None,
                warnings: Vec::new(),
            },
            restore_target: None,
            schema: None,
            committed: false,
        };
        let started = async {
            self.store.save_record(&record)?;
            host::launch_runner(&self.settings).await
        };
        if let Err(err) = started.await {
            tracing::error!(error = ?err, "the update could not be started");
            let mut record = record;
            record.job.phase = Phase::Failed;
            record.job.failed_in = Some(Phase::Preparing);
            record.job.error = Some(codes::STEP_FAILED.into());
            record.job.detail = Some(format!("{err:#}"));
            record.job.finished_at = Some(now());
            let _ = self.store.save_record(&record);
        }
        Ok(self.reply())
    }

    async fn cancel(&self) -> Result<Reply, RefusedWith> {
        let _turn = self.turn.lock().await;
        match self.store.record() {
            Some(r) if r.job.phase.cancellable() => {}
            _ => return Err(RefusedWith(refused(codes::TOO_LATE))),
        }
        if let Err(err) = self.store.request_cancel() {
            return Err(RefusedWith(Reply::Refused {
                code: codes::STEP_FAILED.into(),
                detail: Some(err.to_string()),
            }));
        }
        // The runner looks at least once a second while it waits.
        for _ in 0..10 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if self.store.record().is_some_and(|r| r.job.phase.ended()) {
                break;
            }
        }
        Ok(self.reply())
    }

    /// An update that is not finished and has no process was cut short by a
    /// power cut or a crash: go on with it.
    pub async fn resume(&self) {
        let _turn = self.turn.lock().await;
        let unfinished = self.store.record().is_some_and(|r| !r.job.phase.ended());
        if unfinished && !host::runner_alive(&self.settings).await {
            tracing::warn!("going on with an update that was cut short");
            if let Err(err) = host::launch_runner(&self.settings).await {
                tracing::error!(error = ?err, "the update could not be resumed");
            }
        }
    }

    async fn handle(&self, stream: UnixStream) -> anyhow::Result<()> {
        let (read, mut write) = stream.into_split();
        let mut line = String::new();
        let mut read = BufReader::new(read.take(MAX_REQUEST_BYTES));
        tokio::time::timeout(Duration::from_secs(5), read.read_line(&mut line))
            .await
            .context("no request")??;
        let request: Request = serde_json::from_str(&line).context("unknown request")?;
        let mut reply = serde_json::to_vec(&self.answer(request).await)?;
        reply.push(b'\n');
        write.write_all(&reply).await?;
        Ok(())
    }
}

/// Opens the socket for root and one group.
fn listen(socket: &Path, group: u32) -> anyhow::Result<UnixListener> {
    let dir = socket.parent().context("the socket has no folder")?;
    std::fs::create_dir_all(dir)?;
    chown(dir, None, Some(group))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o750))?;
    let _ = std::fs::remove_file(socket);
    let listener =
        UnixListener::bind(socket).with_context(|| format!("listening on {}", socket.display()))?;
    chown(socket, None, Some(group))?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}

pub async fn serve(agent: Agent, socket: &Path, group: u32) -> anyhow::Result<()> {
    let listener = listen(socket, group)?;
    let agent = Arc::new(agent);
    tracing::info!(
        socket = %socket.display(),
        version = %agent.settings.version,
        key = agent.settings.public_key.is_some(),
        "update agent ready"
    );
    // Also later: the process may die without the agent.
    let watch = agent.clone();
    tokio::spawn(async move {
        loop {
            watch.resume().await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
    loop {
        let (stream, _) = listener.accept().await?;
        let agent = agent.clone();
        tokio::spawn(async move {
            if let Err(err) = agent.handle(stream).await {
                tracing::warn!(error = format!("{err:#}"), "request not answered");
            }
        });
    }
}
