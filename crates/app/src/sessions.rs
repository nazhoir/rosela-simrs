// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server-side sessions in Redis.
//!
//! The client holds an opaque random token; Redis stores only its SHA-256,
//! so a Redis dump cannot be replayed. Sessions expire after the idle time
//! and at the absolute limit, and every session of a user can be revoked.

use crate::config::SessionConfig;
use redis::aio::ConnectionManager;
use rosela_auth::token;
use std::collections::HashMap;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Session {
    pub user_id: Uuid,
    pub csrf_token: String,
    pub created_at: i64,
    /// Password accepted, second factor still required.
    pub mfa_pending: bool,
}

#[derive(Clone)]
pub struct SessionStore {
    redis: ConnectionManager,
    prefix: String,
    idle_secs: i64,
    absolute_secs: i64,
}

impl SessionStore {
    pub fn new(redis: ConnectionManager, prefix: String, cfg: &SessionConfig) -> Self {
        Self {
            redis,
            prefix,
            idle_secs: (cfg.idle_minutes * 60) as i64,
            absolute_secs: (cfg.absolute_minutes * 60) as i64,
        }
    }

    fn key(&self, digest: &str) -> String {
        format!("{}session:{digest}", self.prefix)
    }

    fn user_key(&self, user_id: Uuid) -> String {
        format!("{}user_sessions:{user_id}", self.prefix)
    }

    /// Creates a session and returns its token (shown to the client once).
    pub async fn create(
        &self,
        user_id: Uuid,
        mfa_pending: bool,
    ) -> redis::RedisResult<(String, Session)> {
        let token = token::random_token(32);
        let digest = token::digest(&token);
        let session = Session {
            user_id,
            csrf_token: token::random_token(24),
            created_at: OffsetDateTime::now_utc().unix_timestamp(),
            mfa_pending,
        };
        // A pending-MFA session lives only ten minutes.
        let ttl = if mfa_pending { 600 } else { self.idle_secs };
        let mut conn = self.redis.clone();
        redis::pipe()
            .atomic()
            .hset_multiple(
                self.key(&digest),
                &[
                    ("user_id", session.user_id.to_string()),
                    ("csrf", session.csrf_token.clone()),
                    ("created_at", session.created_at.to_string()),
                    (
                        "mfa_pending",
                        if mfa_pending { "1".into() } else { "0".into() },
                    ),
                ],
            )
            .ignore()
            .expire(self.key(&digest), ttl)
            .ignore()
            .sadd(self.user_key(user_id), &digest)
            .ignore()
            .expire(self.user_key(user_id), self.absolute_secs)
            .ignore()
            .query_async::<()>(&mut conn)
            .await?;
        Ok((token, session))
    }

    /// Looks up a session and extends its idle timeout.
    pub async fn get(&self, token: &str) -> redis::RedisResult<Option<Session>> {
        let digest = token::digest(token);
        let key = self.key(&digest);
        let mut conn = self.redis.clone();
        let map: HashMap<String, String> = redis::cmd("HGETALL")
            .arg(&key)
            .query_async(&mut conn)
            .await?;
        let Some(session) = parse(&map) else {
            return Ok(None);
        };
        let now = OffsetDateTime::now_utc().unix_timestamp();
        if now - session.created_at > self.absolute_secs {
            self.delete(token).await?;
            return Ok(None);
        }
        if !session.mfa_pending {
            redis::cmd("EXPIRE")
                .arg(&key)
                .arg(self.idle_secs)
                .query_async::<()>(&mut conn)
                .await?;
        }
        Ok(Some(session))
    }

    pub async fn delete(&self, token: &str) -> redis::RedisResult<()> {
        let digest = token::digest(token);
        let mut conn = self.redis.clone();
        let map: HashMap<String, String> = redis::cmd("HGETALL")
            .arg(self.key(&digest))
            .query_async(&mut conn)
            .await?;
        let mut pipe = redis::pipe();
        pipe.del(self.key(&digest)).ignore();
        if let Some(session) = parse(&map) {
            pipe.srem(self.user_key(session.user_id), &digest).ignore();
        }
        pipe.query_async::<()>(&mut conn).await
    }

    /// Ends every session of a user (password change, account disabled).
    pub async fn revoke_all(&self, user_id: Uuid) -> redis::RedisResult<()> {
        let mut conn = self.redis.clone();
        let digests: Vec<String> = redis::cmd("SMEMBERS")
            .arg(self.user_key(user_id))
            .query_async(&mut conn)
            .await?;
        let mut pipe = redis::pipe();
        for d in digests {
            pipe.del(self.key(&d)).ignore();
        }
        pipe.del(self.user_key(user_id)).ignore();
        pipe.query_async::<()>(&mut conn).await
    }
}

fn parse(map: &HashMap<String, String>) -> Option<Session> {
    Some(Session {
        user_id: map.get("user_id")?.parse().ok()?,
        csrf_token: map.get("csrf")?.clone(),
        created_at: map.get("created_at")?.parse().ok()?,
        mfa_pending: map.get("mfa_pending")? == "1",
    })
}
