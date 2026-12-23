// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server-side sessions in Redis.
//!
//! A session (`session:{id}`) describes one signed-in device. Clients never
//! see the session ID; they hold opaque random tokens, and Redis stores only
//! each token's SHA-256 (`token:{digest}`), so a Redis dump cannot be
//! replayed.
//!
//! - Browsers hold one cookie token. It lives as long as the session's idle
//!   time and is extended on every request, up to the absolute limit.
//! - Native clients (desktop, mobile) hold a short-lived access token and a
//!   refresh token. Each refresh returns a new pair and retires the old
//!   refresh token. Presenting a retired refresh token again means it was
//!   copied, so the whole session is ended.
//!
//! Deleting the session hash ends it at once: tokens that still point at it
//! resolve to nothing.

use crate::config::SessionConfig;
use redis::aio::ConnectionManager;
use rosela_auth::token;
use std::collections::HashMap;
use time::OffsetDateTime;
use uuid::Uuid;

/// A pending sign-in (password accepted, second factor still needed) may
/// wait this long.
const PENDING_SECS: i64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Browser,
    Native,
}

impl SessionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SessionKind::Browser => "browser",
            SessionKind::Native => "native",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "browser" => Some(SessionKind::Browser),
            "native" => Some(SessionKind::Native),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: Uuid,
    pub user_id: Uuid,
    pub kind: SessionKind,
    pub csrf_token: String,
    pub created_at: i64,
    pub last_seen_at: i64,
    /// Password accepted, second factor still required.
    pub mfa_pending: bool,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    refresh_gen: u64,
    access_digest: Option<String>,
    /// When the refresh token last rotated (unix seconds).
    refreshed_at: Option<i64>,
}

/// A refresh token retired less than this many seconds ago is accepted
/// once more: the client may have lost the response of the refresh that
/// retired it. Older copies count as reuse.
const REFRESH_RETRY_SECS: i64 = 60;

/// Facts about the device that signs in, kept for the session list.
#[derive(Debug, Clone, Default)]
pub struct DeviceInfo {
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

/// Tokens handed to the client once.
#[derive(Debug, Clone)]
pub struct IssuedTokens {
    /// Cookie token (browser) or access token (native).
    pub token: String,
    /// Native clients only, and only for a completed sign-in.
    pub refresh_token: Option<String>,
    /// Seconds until `token` expires without use (browser) or at all (native).
    pub expires_in: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RefreshError {
    /// Unknown or expired refresh token.
    Invalid,
    /// A retired refresh token was used again; the session has been ended.
    Reused { user_id: Uuid, session_id: Uuid },
}

#[derive(Clone)]
pub struct SessionStore {
    redis: ConnectionManager,
    prefix: String,
    browser_idle: i64,
    browser_absolute: i64,
    native_access: i64,
    native_idle: i64,
    native_absolute: i64,
}

fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

impl SessionStore {
    pub fn new(redis: ConnectionManager, prefix: String, cfg: &SessionConfig) -> Self {
        Self {
            redis,
            prefix,
            browser_idle: (cfg.idle_minutes * 60) as i64,
            browser_absolute: (cfg.absolute_minutes * 60) as i64,
            native_access: (cfg.native_access_minutes * 60) as i64,
            native_idle: (cfg.native_idle_days * 86_400) as i64,
            native_absolute: (cfg.native_absolute_days * 86_400) as i64,
        }
    }

    fn session_key(&self, id: Uuid) -> String {
        format!("{}session:{id}", self.prefix)
    }

    fn token_key(&self, digest: &str) -> String {
        format!("{}token:{digest}", self.prefix)
    }

    fn refresh_key(&self, digest: &str) -> String {
        format!("{}refresh:{digest}", self.prefix)
    }

    fn user_key(&self, user_id: Uuid) -> String {
        format!("{}user_sessions:{user_id}", self.prefix)
    }

    fn idle(&self, kind: SessionKind) -> i64 {
        match kind {
            SessionKind::Browser => self.browser_idle,
            SessionKind::Native => self.native_idle,
        }
    }

    fn absolute(&self, kind: SessionKind) -> i64 {
        match kind {
            SessionKind::Browser => self.browser_absolute,
            SessionKind::Native => self.native_absolute,
        }
    }

    /// When the session ends at the latest (unix seconds), whatever its use.
    pub fn hard_deadline(&self, session: &Session) -> i64 {
        session.created_at + self.absolute(session.kind)
    }

    /// Lifetime of the cookie (browser) or access token (native).
    pub fn token_lifetime(&self, kind: SessionKind) -> i64 {
        match kind {
            SessionKind::Browser => self.browser_absolute,
            SessionKind::Native => self.native_access,
        }
    }

    /// Creates a session and returns its tokens (shown to the client once).
    pub async fn create(
        &self,
        user_id: Uuid,
        kind: SessionKind,
        mfa_pending: bool,
        device: &DeviceInfo,
    ) -> redis::RedisResult<(IssuedTokens, Session)> {
        let at = now();
        let mut session = Session {
            id: Uuid::now_v7(),
            user_id,
            kind,
            csrf_token: token::random_token(24),
            created_at: at,
            last_seen_at: at,
            mfa_pending,
            ip: device.ip.clone(),
            user_agent: device.user_agent.clone(),
            refresh_gen: 0,
            access_digest: None,
            refreshed_at: None,
        };
        let session_ttl = if mfa_pending {
            PENDING_SECS
        } else {
            self.idle(kind)
        };
        let token = token::random_token(32);
        let digest = token::digest(&token);
        let token_ttl = match (mfa_pending, kind) {
            (true, _) => PENDING_SECS,
            (false, SessionKind::Browser) => self.browser_idle,
            (false, SessionKind::Native) => self.native_access,
        };
        let refresh =
            (kind == SessionKind::Native && !mfa_pending).then(|| token::random_token(32));
        session.access_digest = Some(digest.clone());

        let mut pipe = redis::pipe();
        pipe.atomic()
            .hset_multiple(self.session_key(session.id), &fields(&session))
            .ignore()
            .expire(self.session_key(session.id), session_ttl)
            .ignore()
            .set_ex(
                self.token_key(&digest),
                session.id.to_string(),
                token_ttl as u64,
            )
            .ignore()
            .sadd(self.user_key(user_id), session.id.to_string())
            .ignore()
            .expire(
                self.user_key(user_id),
                self.native_absolute.max(self.browser_absolute),
            )
            .ignore();
        if let Some(r) = &refresh {
            pipe.set_ex(
                self.refresh_key(&token::digest(r)),
                format!("{}:0", session.id),
                self.native_idle as u64,
            )
            .ignore();
        }
        let mut conn = self.redis.clone();
        pipe.query_async::<()>(&mut conn).await?;
        Ok((
            IssuedTokens {
                token,
                refresh_token: refresh,
                expires_in: token_ttl,
            },
            session,
        ))
    }

    async fn load(&self, id: Uuid) -> redis::RedisResult<Option<Session>> {
        let mut conn = self.redis.clone();
        let map: HashMap<String, String> = redis::cmd("HGETALL")
            .arg(self.session_key(id))
            .query_async(&mut conn)
            .await?;
        let Some(session) = parse(id, &map) else {
            return Ok(None);
        };
        if now() - session.created_at > self.absolute(session.kind) {
            self.end(&session).await?;
            return Ok(None);
        }
        Ok(Some(session))
    }

    /// Looks up the session behind a cookie or access token. Browser
    /// sessions are extended on use; native access tokens are not.
    pub async fn get(&self, token: &str) -> redis::RedisResult<Option<Session>> {
        let digest = token::digest(token);
        let mut conn = self.redis.clone();
        let id: Option<String> = redis::cmd("GET")
            .arg(self.token_key(&digest))
            .query_async(&mut conn)
            .await?;
        let Some(id) = id.and_then(|v| v.parse::<Uuid>().ok()) else {
            return Ok(None);
        };
        let Some(mut session) = self.load(id).await? else {
            return Ok(None);
        };
        if session.access_digest.as_deref() != Some(digest.as_str()) {
            // A token from before a refresh or a second factor.
            return Ok(None);
        }
        if !session.mfa_pending {
            let at = now();
            let mut pipe = redis::pipe();
            pipe.hset(self.session_key(id), "last_seen_at", at).ignore();
            if session.kind == SessionKind::Browser {
                pipe.expire(self.session_key(id), self.browser_idle)
                    .ignore()
                    .expire(self.token_key(&digest), self.browser_idle)
                    .ignore();
            }
            pipe.query_async::<()>(&mut conn).await?;
            session.last_seen_at = at;
        }
        Ok(Some(session))
    }

    /// Whether the session is still valid (not ended, not past its idle or
    /// absolute lifetime), without counting as activity.
    pub async fn alive(&self, id: Uuid) -> redis::RedisResult<bool> {
        Ok(self.load(id).await?.is_some())
    }

    /// The user and session a refresh token belongs to, without using it.
    pub async fn refresh_owner(
        &self,
        refresh_token: &str,
    ) -> redis::RedisResult<Option<(Uuid, Uuid)>> {
        let mut conn = self.redis.clone();
        let value: Option<String> = redis::cmd("GET")
            .arg(self.refresh_key(&token::digest(refresh_token)))
            .query_async(&mut conn)
            .await?;
        let Some(id) = value
            .as_deref()
            .and_then(|v| v.split_once(':'))
            .and_then(|(id, _)| id.parse::<Uuid>().ok())
        else {
            return Ok(None);
        };
        Ok(self.load(id).await?.map(|s| (s.user_id, s.id)))
    }

    /// Exchanges a native refresh token for a new access and refresh token.
    pub async fn refresh(
        &self,
        refresh_token: &str,
    ) -> redis::RedisResult<Result<(IssuedTokens, Session), RefreshError>> {
        let digest = token::digest(refresh_token);
        let mut conn = self.redis.clone();
        let value: Option<String> = redis::cmd("GET")
            .arg(self.refresh_key(&digest))
            .query_async(&mut conn)
            .await?;
        let Some((id, generation)) = value.as_deref().and_then(|v| {
            let (id, g) = v.split_once(':')?;
            Some((id.parse::<Uuid>().ok()?, g.parse::<u64>().ok()?))
        }) else {
            return Ok(Err(RefreshError::Invalid));
        };
        let Some(mut session) = self.load(id).await? else {
            return Ok(Err(RefreshError::Invalid));
        };
        if session.kind != SessionKind::Native || session.mfa_pending {
            return Ok(Err(RefreshError::Invalid));
        }
        // The current token, or the one just retired when the response that
        // retired it may have been lost on the way to the client.
        let retry = generation + 1 == session.refresh_gen
            && session
                .refreshed_at
                .is_some_and(|at| now() - at <= REFRESH_RETRY_SECS);
        let current = if generation == session.refresh_gen || retry {
            session.refresh_gen
        } else {
            u64::MAX
        };
        // Claim the next generation atomically: of two refreshes with the
        // same token, only one can win; the other counts as reuse.
        let claimed: u64 = if current != u64::MAX {
            redis::cmd("HINCRBY")
                .arg(self.session_key(id))
                .arg("refresh_gen")
                .arg(1)
                .query_async(&mut conn)
                .await?
        } else {
            0
        };
        if current == u64::MAX || claimed != current + 1 {
            self.end(&session).await?;
            return Ok(Err(RefreshError::Reused {
                user_id: session.user_id,
                session_id: session.id,
            }));
        }
        let access = token::random_token(32);
        let access_digest = token::digest(&access);
        let next = token::random_token(32);
        let next_gen = current + 1;
        let mut pipe = redis::pipe();
        pipe.atomic();
        if let Some(old) = &session.access_digest {
            pipe.del(self.token_key(old)).ignore();
        }
        pipe.set_ex(
            self.token_key(&access_digest),
            id.to_string(),
            self.native_access as u64,
        )
        .ignore()
        // The retired token stays known until it would have expired, so a
        // copy presented later is recognised as reuse.
        .set_ex(
            self.refresh_key(&token::digest(&next)),
            format!("{id}:{next_gen}"),
            self.native_idle as u64,
        )
        .ignore()
        .hset_multiple(
            self.session_key(id),
            &[
                ("access_digest", access_digest.clone()),
                ("last_seen_at", now().to_string()),
                ("refreshed_at", now().to_string()),
            ],
        )
        .ignore()
        .expire(self.session_key(id), self.native_idle)
        .ignore();
        pipe.query_async::<()>(&mut conn).await?;
        session.refresh_gen = next_gen;
        session.access_digest = Some(access_digest);
        Ok(Ok((
            IssuedTokens {
                token: access,
                refresh_token: Some(next),
                expires_in: self.native_access,
            },
            session,
        )))
    }

    async fn end(&self, session: &Session) -> redis::RedisResult<()> {
        let mut conn = self.redis.clone();
        let mut pipe = redis::pipe();
        pipe.del(self.session_key(session.id)).ignore();
        if let Some(d) = &session.access_digest {
            pipe.del(self.token_key(d)).ignore();
        }
        pipe.srem(self.user_key(session.user_id), session.id.to_string())
            .ignore();
        pipe.query_async::<()>(&mut conn).await
    }

    /// Ends the session behind a token (sign-out).
    pub async fn delete(&self, token: &str) -> redis::RedisResult<()> {
        if let Some(session) = self.get(token).await? {
            self.end(&session).await?;
        }
        Ok(())
    }

    /// Active sessions of a user, newest first. Expired entries are pruned.
    pub async fn list(&self, user_id: Uuid) -> redis::RedisResult<Vec<Session>> {
        let mut conn = self.redis.clone();
        let ids: Vec<String> = redis::cmd("SMEMBERS")
            .arg(self.user_key(user_id))
            .query_async(&mut conn)
            .await?;
        let mut out = Vec::new();
        for raw in ids {
            let Ok(id) = raw.parse::<Uuid>() else {
                continue;
            };
            match self.load(id).await? {
                Some(s) if s.user_id == user_id && !s.mfa_pending => out.push(s),
                Some(_) => {}
                None => {
                    redis::cmd("SREM")
                        .arg(self.user_key(user_id))
                        .arg(&raw)
                        .query_async::<()>(&mut conn)
                        .await?;
                }
            }
        }
        out.sort_by_key(|s| std::cmp::Reverse(s.last_seen_at));
        Ok(out)
    }

    /// Ends one session of a user. Returns false when it does not exist.
    pub async fn revoke(&self, user_id: Uuid, session_id: Uuid) -> redis::RedisResult<bool> {
        match self.load(session_id).await? {
            Some(s) if s.user_id == user_id => {
                self.end(&s).await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Ends every session of a user except `keep` (password change, MFA
    /// turned on, account disabled).
    pub async fn revoke_all(
        &self,
        user_id: Uuid,
        keep: Option<Uuid>,
    ) -> redis::RedisResult<Vec<Uuid>> {
        let mut ended = Vec::new();
        for s in self.list_all(user_id).await? {
            if Some(s.id) != keep {
                self.end(&s).await?;
                ended.push(s.id);
            }
        }
        Ok(ended)
    }

    /// Keeps the state of a passkey ceremony between its two requests.
    pub async fn stash(
        &self,
        name: &str,
        session_id: Uuid,
        value: &str,
        ttl_secs: u64,
    ) -> redis::RedisResult<()> {
        let mut conn = self.redis.clone();
        redis::cmd("SET")
            .arg(format!("{}ceremony:{name}:{session_id}", self.prefix))
            .arg(value)
            .arg("EX")
            .arg(ttl_secs)
            .query_async(&mut conn)
            .await
    }

    /// Takes a stashed ceremony state; it can be used once.
    pub async fn take(&self, name: &str, session_id: Uuid) -> redis::RedisResult<Option<String>> {
        let mut conn = self.redis.clone();
        redis::cmd("GETDEL")
            .arg(format!("{}ceremony:{name}:{session_id}", self.prefix))
            .query_async(&mut conn)
            .await
    }

    /// Like `list`, but includes sessions still waiting for a second factor.
    async fn list_all(&self, user_id: Uuid) -> redis::RedisResult<Vec<Session>> {
        let mut conn = self.redis.clone();
        let ids: Vec<String> = redis::cmd("SMEMBERS")
            .arg(self.user_key(user_id))
            .query_async(&mut conn)
            .await?;
        let mut out = Vec::new();
        for id in ids.iter().filter_map(|v| v.parse::<Uuid>().ok()) {
            if let Some(s) = self.load(id).await? {
                out.push(s);
            }
        }
        Ok(out)
    }
}

fn fields(s: &Session) -> Vec<(&'static str, String)> {
    let mut f = vec![
        ("user_id", s.user_id.to_string()),
        ("kind", s.kind.as_str().to_owned()),
        ("csrf", s.csrf_token.clone()),
        ("created_at", s.created_at.to_string()),
        ("last_seen_at", s.last_seen_at.to_string()),
        (
            "mfa_pending",
            if s.mfa_pending { "1" } else { "0" }.to_owned(),
        ),
        ("refresh_gen", s.refresh_gen.to_string()),
    ];
    if let Some(d) = &s.access_digest {
        f.push(("access_digest", d.clone()));
    }
    if let Some(ip) = &s.ip {
        f.push(("ip", ip.clone()));
    }
    if let Some(ua) = &s.user_agent {
        f.push(("user_agent", ua.clone()));
    }
    f
}

fn parse(id: Uuid, map: &HashMap<String, String>) -> Option<Session> {
    Some(Session {
        id,
        user_id: map.get("user_id")?.parse().ok()?,
        kind: SessionKind::parse(map.get("kind")?)?,
        csrf_token: map.get("csrf")?.clone(),
        created_at: map.get("created_at")?.parse().ok()?,
        last_seen_at: map.get("last_seen_at")?.parse().ok()?,
        mfa_pending: map.get("mfa_pending")? == "1",
        ip: map.get("ip").cloned(),
        user_agent: map.get("user_agent").cloned(),
        refresh_gen: map.get("refresh_gen")?.parse().ok()?,
        access_digest: map.get("access_digest").cloned(),
        refreshed_at: map.get("refreshed_at").and_then(|v| v.parse().ok()),
    })
}
