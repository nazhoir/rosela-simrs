// SPDX-License-Identifier: AGPL-3.0-or-later
//! Background worker. Runs as `rosela-api worker`, from the same binary as
//! the API, so business rules exist only once (in `rosela-app`).
//!
//! It runs three loops: jobs from a Redis Stream with a consumer group,
//! the transactional outbox in PostgreSQL (messages to SATUSEHAT, BPJS and
//! other systems; handlers arrive with those integrations), and hourly
//! housekeeping, which also runs the opt-in registry sender (it checks the
//! `ROSELA_TELEMETRY=off` kill switch first and sends nothing without a
//! facility's consent).

pub mod outbox;

use anyhow::Context;
use redis::aio::ConnectionManager;
use rosela_app::App;
use std::time::Duration;

pub const STREAM: &str = "jobs";
pub const GROUP: &str = "rosela-worker";

/// How long one stream read waits on the server for a job.
const BLOCK: Duration = Duration::from_secs(5);

/// Job kinds known to this version. Unknown kinds are left pending so that a
/// newer worker can pick them up during a rolling upgrade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// Liveness check used by tests and monitoring.
    Ping,
}

impl JobKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ping" => Some(JobKind::Ping),
            _ => None,
        }
    }
}

pub async fn run(app: App, shutdown: impl std::future::Future<Output = ()>) -> anyhow::Result<()> {
    let client = redis::Client::open(app.config.redis.url.as_str()).context("parsing Redis URL")?;
    let mut redis = connect(client).await.context("connecting to Redis")?;
    let stream = format!("{}{STREAM}", app.config.redis.key_prefix);
    ensure_group(&mut redis, &stream).await?;
    let consumer = format!("worker-{}", std::process::id());
    tracing::info!(%stream, %consumer, telemetry_off = rosela_app::config::telemetry_kill_switch(), "worker started");
    tokio::pin!(shutdown);
    // Housekeeping runs in its own task so it never interrupts a stream read.
    let housekeeping = tokio::spawn(housekeeping(app.clone()));
    let outbox = tokio::spawn(outbox::run(app.clone(), outbox::Handlers::builtin()));
    loop {
        tokio::select! {
            _ = &mut shutdown => {
                housekeeping.abort();
                outbox.abort();
                tracing::info!("worker stopping");
                return Ok(());
            }
            res = read_batch(&mut redis, &stream, &consumer) => {
                if let Err(err) = res {
                    tracing::warn!(error = ?err, "worker read failed; retrying");
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    }
}

/// Hourly jobs, starting right away: next month's audit log partition, bank
/// payments whose time ran out, transfers the bank has not answered for and
/// the registry messages that are due.
async fn housekeeping(app: App) {
    let mut every_hour = tokio::time::interval(Duration::from_secs(3600));
    loop {
        every_hour.tick().await;
        if let Err(err) = rosela_app::usecase::audit_log::prepare_partitions(&app).await {
            tracing::warn!(error = ?err, "could not create next month's audit partition");
        }
        if let Err(err) = rosela_app::usecase::payments::confirm_overdue(&app).await {
            tracing::warn!(error = ?err, "could not check overdue bank payments");
        }
        if let Err(err) = rosela_app::usecase::bank_transfer::check_unsettled(&app).await {
            tracing::warn!(error = ?err, "could not check bank transfers");
        }
        match rosela_app::usecase::telemetry::send_due(&app).await {
            Ok(r) if !r.failed.is_empty() => {
                tracing::info!(failed = ?r.failed, "some registry messages were not delivered");
            }
            Ok(_) => {}
            Err(err) => tracing::warn!(error = ?err, "registry sender failed"),
        }
    }
}

/// The client gives up on a reply after 500 ms by default, which would fail
/// every read of an idle stream. It must wait longer than [`BLOCK`].
async fn connect(client: redis::Client) -> redis::RedisResult<ConnectionManager> {
    let config = redis::aio::ConnectionManagerConfig::new()
        .set_response_timeout(Some(BLOCK + Duration::from_secs(5)));
    ConnectionManager::new_with_config(client, config).await
}

async fn ensure_group(redis: &mut ConnectionManager, stream: &str) -> anyhow::Result<()> {
    let res: redis::RedisResult<()> = redis::cmd("XGROUP")
        .arg("CREATE")
        .arg(stream)
        .arg(GROUP)
        .arg("$")
        .arg("MKSTREAM")
        .query_async(redis)
        .await;
    match res {
        Ok(()) => Ok(()),
        Err(e) if e.code() == Some("BUSYGROUP") => Ok(()),
        Err(e) => Err(e.into()),
    }
}

async fn read_batch(
    redis: &mut ConnectionManager,
    stream: &str,
    consumer: &str,
) -> anyhow::Result<()> {
    let opts = redis::streams::StreamReadOptions::default()
        .group(GROUP, consumer)
        .count(16)
        .block(BLOCK.as_millis() as usize);
    let reply: Option<redis::streams::StreamReadReply> =
        redis::AsyncCommands::xread_options(redis, &[stream], &[">"], &opts).await?;
    let Some(reply) = reply else { return Ok(()) };
    for key in reply.keys {
        for entry in key.ids {
            let kind: Option<String> = entry.get("kind");
            match kind.as_deref().and_then(JobKind::parse) {
                Some(JobKind::Ping) => {
                    tracing::debug!(id = %entry.id, "ping job");
                    redis::AsyncCommands::xack::<_, _, _, ()>(redis, stream, GROUP, &[&entry.id])
                        .await?;
                }
                None => tracing::warn!(id = %entry.id, ?kind, "unknown job kind left pending"),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use rosela_local_kv::LocalKv;

    #[tokio::test]
    async fn an_idle_stream_is_not_an_error() {
        let kv = LocalKv::start("127.0.0.1:0".parse().unwrap(), None)
            .await
            .unwrap();
        let client = redis::Client::open(kv.url()).unwrap();
        let mut redis = connect(client).await.unwrap();
        ensure_group(&mut redis, STREAM).await.unwrap();
        let started = std::time::Instant::now();
        read_batch(&mut redis, STREAM, "c").await.unwrap();
        assert!(started.elapsed() >= BLOCK);
    }
}
