// SPDX-License-Identifier: AGPL-3.0-or-later
//! `Idempotency-Key`: a client that repeats a request with the same key
//! (after a timeout or a lost connection) gets the first response again
//! instead of a second change. Keys are per user and kept for 24 hours.

use crate::{App, AppError, AppResult};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// How long a finished response is replayed.
const KEEP_SECS: u64 = 24 * 3600;
/// How long a request may run before its key is free again.
const PENDING_SECS: u64 = 60;
/// Responses larger than this are not stored (the key is released).
pub const MAX_STORED_BYTES: usize = 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
struct Stored {
    fingerprint: String,
    done: bool,
    /// The request was cut off (timeout, dropped connection) while it ran:
    /// whether it changed anything is unknown, so it is never run again.
    #[serde(default)]
    unknown: bool,
    status: u16,
    content_type: Option<String>,
    body: String,
}

/// A response kept for replay.
#[derive(Debug, Clone)]
pub struct StoredResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

pub enum Begin {
    /// First time: run the request, then call `finish` or `release`.
    Proceed,
    /// Same key, same request, finished: send this again.
    Replay(StoredResponse),
}

/// A key is 1 to 255 visible ASCII characters (a UUID is typical).
pub fn valid_key(key: &str) -> bool {
    (1..=255).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_graphic())
}

/// SHA-256 over method, path and body: what makes two requests "the same".
pub fn fingerprint(method: &str, path: &str, body: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(method.as_bytes());
    h.update([0]);
    h.update(path.as_bytes());
    h.update([0]);
    h.update(body);
    hex(&h.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn redis_key(app: &App, user_id: Uuid, key: &str) -> String {
    let digest = hex(&Sha256::digest(key.as_bytes()));
    format!("{}idem:{user_id}:{digest}", app.config.redis.key_prefix)
}

/// Reserves the key, or tells why the request must not run again.
pub async fn begin(app: &App, user_id: Uuid, key: &str, fingerprint: &str) -> AppResult<Begin> {
    let redis_key = redis_key(app, user_id, key);
    let pending = serde_json::to_string(&Stored {
        fingerprint: fingerprint.to_owned(),
        done: false,
        unknown: false,
        status: 0,
        content_type: None,
        body: String::new(),
    })
    .map_err(|e| AppError::Internal(e.into()))?;
    let mut conn = app.sessions_redis();
    let reserved: Option<String> = redis::cmd("SET")
        .arg(&redis_key)
        .arg(&pending)
        .arg("NX")
        .arg("EX")
        .arg(PENDING_SECS)
        .query_async(&mut conn)
        .await?;
    if reserved.is_some() {
        return Ok(Begin::Proceed);
    }
    let existing: Option<String> = redis::cmd("GET")
        .arg(&redis_key)
        .query_async(&mut conn)
        .await?;
    let Some(stored) = existing.and_then(|s| serde_json::from_str::<Stored>(&s).ok()) else {
        // Expired between the two commands; the caller may simply retry.
        return Err(AppError::Conflict("common.idempotency_in_progress"));
    };
    if stored.fingerprint != fingerprint {
        return Err(AppError::invalid(
            "Idempotency-Key",
            "common.idempotency_key_reused",
        ));
    }
    if stored.unknown {
        return Err(AppError::Conflict("common.idempotency_unknown"));
    }
    if !stored.done {
        return Err(AppError::Conflict("common.idempotency_in_progress"));
    }
    Ok(Begin::Replay(StoredResponse {
        status: stored.status,
        content_type: stored.content_type,
        body: STANDARD.decode(stored.body).unwrap_or_default(),
    }))
}

/// Keeps the response for replay.
pub async fn finish(
    app: &App,
    user_id: Uuid,
    key: &str,
    fingerprint: &str,
    response: &StoredResponse,
) -> AppResult<()> {
    let value = serde_json::to_string(&Stored {
        fingerprint: fingerprint.to_owned(),
        done: true,
        unknown: false,
        status: response.status,
        content_type: response.content_type.clone(),
        body: STANDARD.encode(&response.body),
    })
    .map_err(|e| AppError::Internal(e.into()))?;
    let mut conn = app.sessions_redis();
    redis::cmd("SET")
        .arg(redis_key(app, user_id, key))
        .arg(value)
        .arg("EX")
        .arg(KEEP_SECS)
        .query_async::<()>(&mut conn)
        .await?;
    Ok(())
}

/// Records that the request was cut off while it ran. A repeat with the key
/// is then refused for 24 hours instead of possibly running twice; the
/// client reloads to see what happened.
pub async fn mark_unknown(app: &App, user_id: Uuid, key: &str, fingerprint: &str) -> AppResult<()> {
    let value = serde_json::to_string(&Stored {
        fingerprint: fingerprint.to_owned(),
        done: false,
        unknown: true,
        status: 0,
        content_type: None,
        body: String::new(),
    })
    .map_err(|e| AppError::Internal(e.into()))?;
    let mut conn = app.sessions_redis();
    redis::cmd("SET")
        .arg(redis_key(app, user_id, key))
        .arg(value)
        .arg("EX")
        .arg(KEEP_SECS)
        .query_async::<()>(&mut conn)
        .await?;
    Ok(())
}

/// Frees the key, so the client may try again (server error, huge response).
pub async fn release(app: &App, user_id: Uuid, key: &str) -> AppResult<()> {
    let mut conn = app.sessions_redis();
    redis::cmd("DEL")
        .arg(redis_key(app, user_id, key))
        .query_async::<()>(&mut conn)
        .await?;
    Ok(())
}
