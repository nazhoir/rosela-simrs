// SPDX-License-Identifier: AGPL-3.0-or-later
//! Login, second factor, token refresh, sign-out, the session list and
//! security notices.

use super::{audit, audit_alone, facilities::facility_dto};
use crate::dto::{
    ClientKind, LoginStatus, Me, MfaMethod, MyFacility, NotificationKind, RecoveryCodes,
    RevokedSessions, SecurityNotification, SessionInfo, TotpSetupResponse,
};
use crate::events::Event;
use crate::sessions::{DeviceInfo, IssuedTokens, RefreshError, Session, SessionKind};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::Outcome;
use rosela_auth::authz::Principal;
use rosela_auth::{token, totp};
use rosela_db::PgConnection;
use rosela_db::repo::{core, iam};
use rosela_domain::ids::{FacilityId, UserId};
use time::OffsetDateTime;
use uuid::Uuid;

/// Sign-in attempts allowed per IP address and window.
const LOGIN_LIMIT_PER_IP: u64 = 50;
const LOGIN_WINDOW_SECS: i64 = 15 * 60;
const MFA_LIMIT: u64 = 5;
/// Refreshes per IP address and window. Many devices of one hospital share
/// an address, and each refreshes every 15 minutes; a refresh token is 256
/// random bits, so this only caps abuse.
const REFRESH_LIMIT_PER_IP: u64 = 5_000;

pub struct LoginOutcome {
    pub status: LoginStatus,
    pub tokens: IssuedTokens,
    pub session: Session,
    /// A device ID issued with this sign-in, for the client to keep.
    pub new_device_id: Option<String>,
    /// The second factors the user can use, when one is required.
    pub mfa_methods: Vec<MfaMethod>,
}

fn now_unix() -> u64 {
    OffsetDateTime::now_utc().unix_timestamp().max(0) as u64
}

fn device_info(meta: &RequestMeta) -> DeviceInfo {
    DeviceInfo {
        ip: meta.ip.clone(),
        user_agent: meta.user_agent.clone(),
    }
}

/// Valid device IDs are what `token::random_token` makes: URL-safe base64.
pub fn valid_device_id(value: &str) -> bool {
    (16..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The device ID of this request, or a new one to hand out.
fn device_id(meta: &RequestMeta) -> (String, bool) {
    match meta.device_id.as_deref().filter(|d| valid_device_id(d)) {
        Some(d) => (d.to_owned(), false),
        None => (token::random_token(16), true),
    }
}

/// Records the device of a completed sign-in. A device the user has not
/// signed in from before gets a notice and an audit event.
async fn note_device(
    c: &mut PgConnection,
    meta: &RequestMeta,
    user_id: Uuid,
    device: &str,
) -> AppResult<bool> {
    iam::touch_last_login(c, user_id).await?;
    let new = iam::note_device(
        c,
        user_id,
        &token::digest(device),
        meta.user_agent.as_deref(),
    )
    .await?;
    if new {
        let details = serde_json::json!({ "ip": meta.ip, "user_agent": meta.user_agent });
        iam::insert_notification(
            c,
            user_id,
            NotificationKind::NewDeviceLogin.as_str(),
            &details,
        )
        .await?;
    }
    Ok(new)
}

pub async fn login(
    app: &App,
    meta: &RequestMeta,
    username: &str,
    password: &str,
    kind: SessionKind,
) -> AppResult<LoginOutcome> {
    let username = username.trim().to_lowercase();
    let ip_key = format!("login:ip:{}", meta.ip.as_deref().unwrap_or("unknown"));
    // The lock is per name, whether or not the account exists, so it tells
    // an attacker nothing about which names are real.
    let user_key = format!("login:user:{username}");
    let denied = |reason: &str| {
        let mut r = audit(meta, None, None, "auth.login", "user_account");
        r.outcome = Outcome::Denied;
        r.reason = Some(reason.into());
        r.details = serde_json::json!({ "username": username });
        r
    };
    if !app
        .limiter
        .hit(&ip_key, LOGIN_LIMIT_PER_IP, LOGIN_WINDOW_SECS)
        .await?
    {
        audit_alone(app, denied("rate_limited")).await?;
        return Err(AppError::RateLimited);
    }
    if let Some(retry_after) = app.limiter.locked_for(&user_key).await? {
        audit_alone(app, denied("locked")).await?;
        return Err(AppError::Locked { retry_after });
    }

    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user_by_username(&mut conn, &username).await?;
    drop(conn);

    let hasher = app.hasher.clone();
    let pw = password.to_owned();
    let stored = user.as_ref().map(|u| u.password_hash.clone());
    // Argon2 is CPU-heavy; keep it off the async executor threads.
    let valid = tokio::task::spawn_blocking(move || match stored {
        Some(hash) => hasher.verify(&pw, &hash),
        None => {
            hasher.burn_time(&pw);
            false
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))?;

    let known_user = user.as_ref().map(|u| u.id);
    let Some(user) = user.filter(|u| u.is_active && valid) else {
        let lock = app.limiter.record_failure(&user_key).await?;
        let mut tx = app.db.begin().await.map_err(AppError::from)?;
        let mut r = audit(meta, None, None, "auth.login", "user_account");
        r.outcome = Outcome::Failure;
        r.reason = Some("invalid_credentials".into());
        r.details =
            serde_json::json!({ "username": username, "locked_seconds": lock.map(|l| l.seconds) });
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        // Tell the real owner the first time their account gets locked.
        if let (Some(lock), Some(user_id)) = (lock.filter(|l| l.first), known_user) {
            iam::insert_notification(
                &mut tx,
                user_id,
                NotificationKind::AccountLocked.as_str(),
                &serde_json::json!({ "ip": meta.ip, "seconds": lock.seconds }),
            )
            .await?;
        }
        tx.commit().await?;
        if let (true, Some(user_id)) = (lock.is_some_and(|l| l.first), known_user) {
            app.events.to_user(user_id, Event::notification()).await;
        }
        return match lock {
            Some(l) => Err(AppError::Locked {
                retry_after: l.seconds,
            }),
            None => Err(AppError::Unauthenticated("auth.invalid_credentials")),
        };
    };

    app.limiter.clear_failures(&user_key).await?;
    begin_session(app, meta, &user, kind, user.mfa_enabled, "password").await
}

/// Starts a session after the first factor (password or single sign-on).
/// With `mfa_required` the session waits for the second factor.
pub(crate) async fn begin_session(
    app: &App,
    meta: &RequestMeta,
    user: &iam::UserRow,
    kind: SessionKind,
    mfa_required: bool,
    method: &str,
) -> AppResult<LoginOutcome> {
    let (tokens, session) = app
        .sessions
        .create(user.id, kind, mfa_required, &device_info(meta))
        .await?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let (device, issued) = device_id(meta);
    let new_device = if mfa_required {
        false
    } else {
        note_device(&mut tx, meta, user.id, &device).await?
    };
    let mut r = audit(meta, Some(user.id), None, "auth.login", "user_account");
    r.resource_id = Some(user.id.to_string());
    r.details = serde_json::json!({
        "mfa_required": mfa_required,
        "client": kind.as_str(),
        "new_device": new_device,
        "method": method,
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let mfa_methods = if mfa_required {
        mfa_methods(app, &mut tx, user.id, user.totp_enabled).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;
    if new_device {
        app.events.to_user(user.id, Event::notification()).await;
    }
    Ok(LoginOutcome {
        status: if mfa_required {
            LoginStatus::MfaRequired
        } else {
            LoginStatus::Ok
        },
        tokens,
        session,
        new_device_id: issued.then_some(device),
        mfa_methods,
    })
}

/// Second factors of a pending session's user, for a sign-in page that was
/// reached by a redirect (single sign-on).
pub async fn pending_mfa_methods(app: &App, session: &Session) -> AppResult<Vec<MfaMethod>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    mfa_methods(app, &mut conn, user.id, user.totp_enabled).await
}

/// Second factors of a user, the preferred one first.
async fn mfa_methods(
    app: &App,
    c: &mut PgConnection,
    user_id: Uuid,
    totp_enabled: bool,
) -> AppResult<Vec<MfaMethod>> {
    let mut methods = Vec::new();
    if app.passkeys.is_some() && !iam::list_passkeys(c, user_id).await?.is_empty() {
        methods.push(MfaMethod::Passkey);
    }
    if totp_enabled {
        methods.push(MfaMethod::Totp);
    }
    methods.push(MfaMethod::RecoveryCode);
    Ok(methods)
}

/// Counts one second-factor attempt for a pending session.
pub(crate) async fn limit_mfa(app: &App, session: &Session) -> AppResult<()> {
    if app
        .limiter
        .hit(
            &format!("mfa:{}", session.user_id),
            MFA_LIMIT,
            LOGIN_WINDOW_SECS,
        )
        .await?
    {
        Ok(())
    } else {
        Err(AppError::RateLimited)
    }
}

/// Finishes a sign-in after a second factor was checked inside `tx`:
/// records the device and the audit event, then replaces the pending
/// session with a full one.
pub(crate) async fn complete_second_factor(
    app: &App,
    meta: &RequestMeta,
    mut tx: crate::state::Tx,
    pending_token: &str,
    pending: &Session,
    method: &str,
) -> AppResult<LoginOutcome> {
    let (device, issued) = device_id(meta);
    let new_device = note_device(&mut tx, meta, pending.user_id, &device).await?;
    let mut r = audit(
        meta,
        Some(pending.user_id),
        None,
        "auth.mfa.verify",
        "user_account",
    );
    r.resource_id = Some(pending.user_id.to_string());
    r.details = serde_json::json!({ "method": method, "new_device": new_device });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    if new_device {
        app.events
            .to_user(pending.user_id, Event::notification())
            .await;
    }
    app.sessions.delete(pending_token).await?;
    let (tokens, session) = app
        .sessions
        .create(pending.user_id, pending.kind, false, &device_info(meta))
        .await?;
    Ok(LoginOutcome {
        status: LoginStatus::Ok,
        tokens,
        session,
        new_device_id: issued.then_some(device),
        mfa_methods: Vec::new(),
    })
}

/// Records a failed second factor and returns the error for it.
pub(crate) async fn second_factor_failed(
    app: &App,
    meta: &RequestMeta,
    pending: &Session,
    method: &str,
) -> AppError {
    let mut r = audit(
        meta,
        Some(pending.user_id),
        None,
        "auth.mfa.verify",
        "user_account",
    );
    r.resource_id = Some(pending.user_id.to_string());
    r.outcome = Outcome::Failure;
    r.details = serde_json::json!({ "method": method });
    match audit_alone(app, r).await {
        Ok(()) => AppError::Unauthenticated("auth.mfa_invalid"),
        Err(e) => e,
    }
}

/// Completes a pending login with a TOTP or recovery code. The session is
/// replaced, so a token seen before the second factor is useless after.
pub async fn verify_mfa(
    app: &App,
    meta: &RequestMeta,
    token_in: &str,
    code: &str,
) -> AppResult<LoginOutcome> {
    let session = pending_session(app, token_in).await?;
    limit_mfa(app, &session).await?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, session.user_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let code = code.trim();
    let (ok, method) = if code.contains('-') {
        let used =
            iam::consume_recovery_code(&mut tx, user.id, &token::digest(&code.to_lowercase()))
                .await?;
        (used, "recovery_code")
    } else {
        // Only a confirmed TOTP secret counts, not one still being set up.
        let ok = user.totp_enabled
            && user
                .totp_secret_enc
                .as_deref()
                .and_then(|enc| app.cipher.decrypt(enc, user.id.as_bytes()).ok())
                .is_some_and(|secret| totp::verify(&secret, &user.username, code, now_unix()));
        (ok, "totp")
    };
    if !ok {
        drop(tx);
        return Err(second_factor_failed(app, meta, &session, method).await);
    }
    complete_second_factor(app, meta, tx, token_in, &session, method).await
}

/// Native clients: exchanges a refresh token for a new access and refresh
/// token. A refresh token used twice ends its session and warns the user.
pub async fn refresh(
    app: &App,
    meta: &RequestMeta,
    refresh_token: &str,
) -> AppResult<(IssuedTokens, Session)> {
    let ip_key = format!("refresh:ip:{}", meta.ip.as_deref().unwrap_or("unknown"));
    if !app
        .limiter
        .hit(&ip_key, REFRESH_LIMIT_PER_IP, LOGIN_WINDOW_SECS)
        .await?
    {
        return Err(AppError::RateLimited);
    }
    // An active user only: a disabled account cannot refresh. Checked
    // before the rotation, so a database error leaves the client's refresh
    // token usable.
    if let Some((user_id, session_id)) = app.sessions.refresh_owner(refresh_token.trim()).await? {
        let mut conn = app.db.acquire().await.map_err(AppError::from)?;
        let active = iam::find_user(&mut conn, user_id)
            .await?
            .is_some_and(|u| u.is_active);
        if !active {
            app.sessions.revoke(user_id, session_id).await?;
            return Err(AppError::Unauthenticated("auth.session_invalid"));
        }
    }
    match app.sessions.refresh(refresh_token.trim()).await? {
        Ok((tokens, session)) => Ok((tokens, session)),
        Err(RefreshError::Invalid) => Err(AppError::Unauthenticated("auth.session_invalid")),
        Err(RefreshError::Reused {
            user_id,
            session_id,
        }) => {
            let mut tx = app.db.begin().await.map_err(AppError::from)?;
            let mut r = audit(meta, Some(user_id), None, "auth.refresh", "session");
            r.resource_id = Some(session_id.to_string());
            r.outcome = Outcome::Denied;
            r.reason = Some("refresh_token_reused".into());
            rosela_db::repo::audit::append(&mut tx, &r).await?;
            iam::insert_notification(
                &mut tx,
                user_id,
                NotificationKind::RefreshTokenReused.as_str(),
                &serde_json::json!({ "ip": meta.ip, "user_agent": meta.user_agent }),
            )
            .await?;
            tx.commit().await?;
            app.events.to_user(user_id, Event::notification()).await;
            app.events
                .to_user(user_id, Event::sessions_ended(&[session_id]))
                .await;
            Err(AppError::Unauthenticated("auth.session_invalid"))
        }
    }
}

pub async fn logout(
    app: &App,
    meta: &RequestMeta,
    token: &str,
    session: &Session,
) -> AppResult<()> {
    app.sessions.delete(token).await?;
    audit_alone(
        app,
        audit(
            meta,
            Some(session.user_id),
            None,
            "auth.logout",
            "user_account",
        ),
    )
    .await
}

/// Resolves a session token to the session and the user's permissions.
pub async fn authenticate(app: &App, token: &str) -> AppResult<(Session, Principal)> {
    let session = app
        .sessions
        .get(token)
        .await?
        .filter(|s| !s.mfa_pending)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let mut principal = Principal::new(UserId(user.id), user.username);
    // Until a temporary password is replaced the account can only change
    // its password, see itself and sign out.
    if !user.must_change_password {
        for g in iam::load_grants(&mut conn, user.id).await? {
            principal.grant(FacilityId(g.facility_id), g.permission_code);
        }
    }
    Ok((session, principal))
}

/// Pending sessions may only reach the MFA endpoint; this returns them.
pub async fn pending_session(app: &App, token: &str) -> AppResult<Session> {
    app.sessions
        .get(token)
        .await?
        .filter(|s| s.mfa_pending)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))
}

fn unix_time(secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(secs).unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// The signed-in devices of the current user.
pub async fn list_sessions(app: &App, current: &Session) -> AppResult<Vec<SessionInfo>> {
    Ok(app
        .sessions
        .list(current.user_id)
        .await?
        .into_iter()
        .map(|s| SessionInfo {
            id: s.id,
            kind: match s.kind {
                SessionKind::Browser => ClientKind::Browser,
                SessionKind::Native => ClientKind::Native,
            },
            created_at: unix_time(s.created_at),
            last_seen_at: unix_time(s.last_seen_at),
            ip: s.ip,
            user_agent: s.user_agent,
            current: s.id == current.id,
        })
        .collect())
}

/// Signs out one device of the current user.
pub async fn revoke_session(
    app: &App,
    meta: &RequestMeta,
    current: &Session,
    session_id: Uuid,
) -> AppResult<()> {
    if !app.sessions.revoke(current.user_id, session_id).await? {
        return Err(AppError::NotFound("auth.session_not_found"));
    }
    app.events
        .to_user(current.user_id, Event::sessions_ended(&[session_id]))
        .await;
    let mut r = audit(
        meta,
        Some(current.user_id),
        None,
        "auth.session.revoke",
        "session",
    );
    r.resource_id = Some(session_id.to_string());
    audit_alone(app, r).await
}

/// Signs out every device of the current user except this one.
pub async fn revoke_other_sessions(
    app: &App,
    meta: &RequestMeta,
    current: &Session,
) -> AppResult<RevokedSessions> {
    let ended = app
        .sessions
        .revoke_all(current.user_id, Some(current.id))
        .await?;
    app.events
        .to_user(current.user_id, Event::sessions_ended(&ended))
        .await;
    let ended = ended.len() as u32;
    let mut r = audit(
        meta,
        Some(current.user_id),
        None,
        "auth.session.revoke_others",
        "session",
    );
    r.details = serde_json::json!({ "ended": ended });
    audit_alone(app, r).await?;
    Ok(RevokedSessions { ended })
}

pub async fn list_notifications(
    app: &App,
    current: &Session,
) -> AppResult<Vec<SecurityNotification>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(iam::list_notifications(&mut conn, current.user_id, 50)
        .await?
        .into_iter()
        .filter_map(|n| {
            Some(SecurityNotification {
                id: n.id,
                kind: NotificationKind::parse(&n.kind)?,
                details: n.details,
                created_at: n.created_at,
                read_at: n.read_at,
            })
        })
        .collect())
}

/// Marks one notice, or all of them with `None`, as read.
pub async fn mark_notifications_read(
    app: &App,
    current: &Session,
    id: Option<Uuid>,
) -> AppResult<()> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    iam::mark_notifications_read(&mut conn, current.user_id, id).await?;
    Ok(())
}

pub async fn me(app: &App, session: &Session, principal: &Principal) -> AppResult<Me> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let role_names = iam::user_role_names(&mut conn, user.id).await?;
    let facilities = core::list_facilities_for_user(&mut conn, user.id)
        .await?
        .into_iter()
        .filter(|f| f.is_active)
        .map(|f| {
            let permissions = principal.permissions_in(FacilityId(f.id));
            let roles = role_names
                .iter()
                .filter(|r| r.facility_id == f.id)
                .map(|r| r.name.clone())
                .collect();
            MyFacility {
                facility: facility_dto(f),
                permissions,
                roles,
            }
        })
        .collect();
    Ok(Me {
        user_id: user.id,
        session_id: session.id,
        username: user.username,
        display_name: user.display_name,
        mfa_enabled: user.mfa_enabled,
        totp_enabled: user.totp_enabled,
        must_change_password: user.must_change_password,
        passkeys_available: app.passkeys.is_some(),
        csrf_token: session.csrf_token.clone(),
        facilities,
    })
}

/// Starts TOTP enrolment. MFA stays off until `confirm_totp` succeeds.
/// Refuses new sign-in methods while a temporary password from an admin is
/// still in place: the account must first be taken over by its user.
pub(crate) fn require_own_password(user: &iam::UserRow) -> AppResult<()> {
    if user.must_change_password {
        Err(AppError::Conflict("auth.password_change_required"))
    } else {
        Ok(())
    }
}

pub async fn start_totp(app: &App, principal: &Principal) -> AppResult<TotpSetupResponse> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, principal.user_id.0)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    require_own_password(&user)?;
    if user.totp_enabled {
        return Err(AppError::Conflict("auth.mfa_already_enabled"));
    }
    let enrollment =
        totp::enroll(&user.username).ok_or_else(|| anyhow::anyhow!("TOTP generation failed"))?;
    let enc = app.cipher.encrypt(&enrollment.secret, user.id.as_bytes());
    iam::set_pending_totp(&mut conn, user.id, &enc).await?;
    Ok(TotpSetupResponse {
        secret_base32: enrollment.secret_base32,
        otpauth_uri: enrollment.otpauth_uri,
    })
}

pub async fn confirm_totp(
    app: &App,
    meta: &RequestMeta,
    principal: &Principal,
    current_session: Uuid,
    code: &str,
) -> AppResult<RecoveryCodes> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, principal.user_id.0)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    require_own_password(&user)?;
    if user.totp_enabled {
        return Err(AppError::Conflict("auth.mfa_already_enabled"));
    }
    let secret = user
        .totp_secret_enc
        .as_deref()
        .and_then(|enc| app.cipher.decrypt(enc, user.id.as_bytes()).ok())
        .ok_or(AppError::Conflict("auth.mfa_not_started"))?;
    if !totp::verify(&secret, &user.username, code, now_unix()) {
        return Err(AppError::invalid("code", "auth.mfa_invalid"));
    }
    iam::enable_mfa(&mut tx, user.id, true).await?;
    // Recovery codes come with the first second factor only; adding TOTP
    // next to a passkey keeps the codes the user already saved.
    let codes = if user.mfa_enabled {
        Vec::new()
    } else {
        new_recovery_codes(&mut tx, user.id).await?
    };
    let mut r = audit(meta, Some(user.id), None, "iam.mfa.enable", "user_account");
    r.resource_id = Some(user.id.to_string());
    r.details = serde_json::json!({ "method": "totp", "first_factor": !user.mfa_enabled });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    if !user.mfa_enabled {
        // Other sessions were created before MFA; end them. This one stays:
        // it just proved the authenticator, and it shows the recovery codes.
        let ended = app
            .sessions
            .revoke_all(user.id, Some(current_session))
            .await?;
        app.events
            .to_user(user.id, Event::sessions_ended(&ended))
            .await;
    }
    Ok(RecoveryCodes { codes })
}

/// Replaces the recovery codes of a user and returns the new ones.
pub(crate) async fn new_recovery_codes(
    c: &mut PgConnection,
    user_id: Uuid,
) -> AppResult<Vec<String>> {
    let codes: Vec<String> = (0..10).map(|_| token::recovery_code()).collect();
    let hashes: Vec<String> = codes.iter().map(|c| token::digest(c)).collect();
    iam::replace_recovery_codes(c, user_id, &hashes).await?;
    Ok(codes)
}
