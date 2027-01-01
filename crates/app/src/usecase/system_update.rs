// SPDX-License-Identifier: AGPL-3.0-or-later
//! Updating the installation from the app. The API only passes the wish on
//! to the update agent (`rosela-updater`) and shows its state; the agent
//! decides what is genuine and does the work (see docs/updates.md).

use super::audit;
use crate::dto::{SystemUpdate, UpdateJob, UpdateNotice, UpdateOffer};
use crate::events::Event;
use crate::{App, AppError, AppResult, RequestMeta, VERSION};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_release::agent::{self, MAX_DELAY_MINUTES, Phase, Reply, Request, Status};
use time::OffsetDateTime;

/// An update stops the work of every facility on the installation, so the
/// permission counts only when held in each of them.
async fn authorize(app: &App, p: &Principal) -> AppResult<()> {
    p.require_anywhere(codes::SYSTEM_UPDATE)?;
    let mut tx = app.system_tx().await?;
    let facilities = core::list_active_ids(&mut tx).await?;
    tx.commit().await?;
    if facilities
        .iter()
        .all(|f| p.can(FacilityId(*f), codes::SYSTEM_UPDATE))
    {
        Ok(())
    } else {
        Err(AppError::Conflict("system.not_every_facility"))
    }
}

/// Asks the agent. `None` when there is no agent or it does not answer.
#[cfg(unix)]
async fn ask(app: &App, request: &Request) -> Option<Reply> {
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    // Within the API's own time limit; only a check goes to the internet.
    const LIMIT: Duration = Duration::from_secs(25);
    let socket = app.config.update.socket.as_deref()?;
    let talk = async {
        let mut stream = tokio::net::UnixStream::connect(socket).await?;
        let mut line = serde_json::to_vec(request)?;
        line.push(b'\n');
        stream.write_all(&line).await?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).await?;
        anyhow::Ok(serde_json::from_str(&reply)?)
    };
    match tokio::time::timeout(LIMIT, talk).await {
        Ok(Ok(reply)) => Some(reply),
        Ok(Err(err)) => {
            tracing::debug!(error = %err, "no answer from the update agent");
            None
        }
        Err(_) => None,
    }
}

#[cfg(not(unix))]
async fn ask(_app: &App, _request: &Request) -> Option<Reply> {
    None
}

/// A refusal reaches the client as one error code with the agent's reason
/// in it, for which the update page has the text.
fn refused(reason: &str) -> AppError {
    AppError::Refused {
        code: "system.update_refused",
        message: reason.to_owned(),
    }
}

async fn ask_or_refuse(app: &App, request: &Request) -> AppResult<Status> {
    match ask(app, request).await {
        Some(Reply::Status(status)) => Ok(*status),
        Some(Reply::Refused { code, detail }) => {
            tracing::warn!(%code, ?detail, "the update agent refused");
            Err(refused(&code))
        }
        None => Err(refused(agent::codes::UNAVAILABLE)),
    }
}

fn at(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(seconds).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

fn view(status: Option<Status>) -> SystemUpdate {
    let (kind, offer, checked_at, job) = match status {
        Some(s) => (Some(s.kind.into()), s.offer, s.checked_at, s.job),
        None => (None, None, None, None),
    };
    SystemUpdate {
        version: VERSION.to_owned(),
        available: kind.is_some(),
        kind,
        offer: offer.map(|o| UpdateOffer {
            version: o.version.to_string(),
            // Only an https page is offered as a link.
            page: Some(o.page).filter(|u| u.starts_with("https://")),
            released_at: o.pub_date,
            blocked: o.blocked,
        }),
        checked_at: checked_at.map(at),
        job: job.map(|j| UpdateJob {
            from: j.from.to_string(),
            to: j.to.to_string(),
            phase: j.phase.into(),
            ended: j.phase.ended(),
            cancellable: j.phase.cancellable(),
            failed_in: j.failed_in.map(Into::into),
            progress: j.progress,
            planned_at: at(j.planned_at),
            started_at: at(j.started_at),
            finished_at: j.finished_at.map(at),
            error: j.error,
            detail: j.detail,
            warnings: j.warnings,
        }),
    }
}

pub async fn status(app: &App, p: &Principal) -> AppResult<SystemUpdate> {
    authorize(app, p).await?;
    Ok(match ask(app, &Request::Status {}).await {
        Some(Reply::Status(status)) => view(Some(*status)),
        _ => view(None),
    })
}

/// Looks for a newer release. This only reads public files and says nothing
/// about the installation, so it is not one of the opt-in registry messages.
pub async fn check(app: &App, p: &Principal) -> AppResult<SystemUpdate> {
    authorize(app, p).await?;
    Ok(view(Some(ask_or_refuse(app, &Request::Check {}).await?)))
}

pub async fn start(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    version: &str,
    delay_minutes: u32,
) -> AppResult<SystemUpdate> {
    authorize(app, p).await?;
    let version = rosela_release::parse_version(version)
        .ok_or_else(|| AppError::invalid("version", "system.update_invalid"))?;
    if delay_minutes > MAX_DELAY_MINUTES {
        return Err(AppError::invalid("delay_minutes", "system.update_invalid"));
    }
    // Recorded before the agent is asked: once it starts, this process may
    // not live long enough to write anything.
    record(
        app,
        meta,
        p,
        "system.update.start",
        serde_json::json!({
            "from": VERSION,
            "to": version.to_string(),
            "delay_minutes": delay_minutes,
        }),
    )
    .await?;
    let request = Request::Start {
        version,
        delay_minutes,
    };
    let status = ask_or_refuse(app, &request).await?;
    app.events.to_everyone(Event::system_update()).await;
    Ok(view(Some(status)))
}

pub async fn cancel(app: &App, meta: &RequestMeta, p: &Principal) -> AppResult<SystemUpdate> {
    authorize(app, p).await?;
    let status = ask_or_refuse(app, &Request::Cancel {}).await?;
    record(
        app,
        meta,
        p,
        "system.update.cancel",
        serde_json::json!({ "from": VERSION }),
    )
    .await?;
    app.events.to_everyone(Event::system_update()).await;
    Ok(view(Some(status)))
}

async fn record(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    action: &str,
    details: serde_json::Value,
) -> AppResult<()> {
    let mut tx = app.system_tx().await?;
    let mut r = audit(meta, Some(p.user_id.0), None, action, "installation");
    r.details = details;
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// When the server will stop for an update, for everyone who is signed in.
pub async fn notice(app: &App) -> Option<UpdateNotice> {
    let Some(Reply::Status(status)) = ask(app, &Request::Status {}).await else {
        return None;
    };
    status
        .job
        .filter(|j| !j.phase.ended() && j.phase != Phase::RollingBack)
        .map(|j| UpdateNotice {
            version: j.to.to_string(),
            planned_at: at(j.planned_at),
        })
}
