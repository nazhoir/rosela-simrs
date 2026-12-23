// SPDX-License-Identifier: AGPL-3.0-or-later
//! Login, second factor, logout and the current user.

use super::{audit, audit_alone, facilities::facility_dto};
use crate::dto::{LoginStatus, Me, MyFacility, RecoveryCodes, TotpSetupResponse};
use crate::sessions::Session;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::Outcome;
use rosela_auth::authz::Principal;
use rosela_auth::{token, totp};
use rosela_db::repo::{core, iam};
use rosela_domain::ids::{FacilityId, UserId};
use time::OffsetDateTime;

/// Attempts allowed per window before logins are refused.
const LOGIN_LIMIT_PER_ACCOUNT: u64 = 10;
const LOGIN_LIMIT_PER_IP: u64 = 50;
const LOGIN_WINDOW_SECS: i64 = 15 * 60;
const MFA_LIMIT: u64 = 5;

pub struct LoginOutcome {
    pub status: LoginStatus,
    pub token: String,
    pub session: Session,
}

fn now_unix() -> u64 {
    OffsetDateTime::now_utc().unix_timestamp().max(0) as u64
}

pub async fn login(
    app: &App,
    meta: &RequestMeta,
    username: &str,
    password: &str,
) -> AppResult<LoginOutcome> {
    let username = username.trim().to_lowercase();
    let ip_key = format!("login:ip:{}", meta.ip.as_deref().unwrap_or("unknown"));
    let user_key = format!("login:user:{username}");
    let ip_ok = app
        .limiter
        .hit(&ip_key, LOGIN_LIMIT_PER_IP, LOGIN_WINDOW_SECS)
        .await?;
    let user_ok = app
        .limiter
        .hit(&user_key, LOGIN_LIMIT_PER_ACCOUNT, LOGIN_WINDOW_SECS)
        .await?;
    if !ip_ok || !user_ok {
        let mut r = audit(meta, None, None, "auth.login", "user_account");
        r.outcome = Outcome::Denied;
        r.reason = Some("rate_limited".into());
        r.details = serde_json::json!({ "username": username });
        audit_alone(app, r).await?;
        return Err(AppError::RateLimited);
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

    let Some(user) = user.filter(|u| u.is_active && valid) else {
        let mut r = audit(meta, None, None, "auth.login", "user_account");
        r.outcome = Outcome::Failure;
        r.reason = Some("invalid_credentials".into());
        r.details = serde_json::json!({ "username": username });
        audit_alone(app, r).await?;
        return Err(AppError::Unauthenticated("auth.invalid_credentials"));
    };

    app.limiter.reset(&user_key).await?;
    let (token, session) = app.sessions.create(user.id, user.mfa_enabled).await?;
    let mut r = audit(meta, Some(user.id), None, "auth.login", "user_account");
    r.resource_id = Some(user.id.to_string());
    r.details = serde_json::json!({ "mfa_required": user.mfa_enabled });
    audit_alone(app, r).await?;
    Ok(LoginOutcome {
        status: if user.mfa_enabled {
            LoginStatus::MfaRequired
        } else {
            LoginStatus::Ok
        },
        token,
        session,
    })
}

/// Completes a pending login with a TOTP or recovery code. The session token
/// is replaced, so a token seen before the second factor is useless after.
pub async fn verify_mfa(
    app: &App,
    meta: &RequestMeta,
    token_in: &str,
    code: &str,
) -> AppResult<LoginOutcome> {
    let session = app
        .sessions
        .get(token_in)
        .await?
        .filter(|s| s.mfa_pending)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    if !app
        .limiter
        .hit(
            &format!("mfa:{}", session.user_id),
            MFA_LIMIT,
            LOGIN_WINDOW_SECS,
        )
        .await?
    {
        return Err(AppError::RateLimited);
    }
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, session.user_id)
        .await?
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let code = code.trim();
    let ok = if code.contains('-') {
        iam::consume_recovery_code(&mut tx, user.id, &token::digest(&code.to_lowercase())).await?
    } else {
        let secret = user
            .totp_secret_enc
            .as_deref()
            .and_then(|enc| app.cipher.decrypt(enc, user.id.as_bytes()).ok())
            .ok_or(AppError::Unauthenticated("auth.mfa_invalid"))?;
        totp::verify(&secret, &user.username, code, now_unix())
    };
    let mut r = audit(meta, Some(user.id), None, "auth.mfa.verify", "user_account");
    r.resource_id = Some(user.id.to_string());
    if !ok {
        r.outcome = Outcome::Failure;
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        tx.commit().await?;
        return Err(AppError::Unauthenticated("auth.mfa_invalid"));
    }
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    app.sessions.delete(token_in).await?;
    let (token, session) = app.sessions.create(user.id, false).await?;
    Ok(LoginOutcome {
        status: LoginStatus::Ok,
        token,
        session,
    })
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
    for g in iam::load_grants(&mut conn, user.id).await? {
        principal.grant(FacilityId(g.facility_id), g.permission_code);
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

pub async fn me(app: &App, session: &Session, principal: &Principal) -> AppResult<Me> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let facilities = core::list_facilities_for_user(&mut conn, user.id)
        .await?
        .into_iter()
        .filter(|f| f.is_active)
        .map(|f| {
            let permissions = principal.permissions_in(FacilityId(f.id));
            MyFacility {
                facility: facility_dto(f),
                permissions,
            }
        })
        .collect();
    Ok(Me {
        user_id: user.id,
        username: user.username,
        display_name: user.display_name,
        mfa_enabled: user.mfa_enabled,
        csrf_token: session.csrf_token.clone(),
        facilities,
    })
}

/// Starts TOTP enrolment. MFA stays off until `confirm_totp` succeeds.
pub async fn start_totp(app: &App, principal: &Principal) -> AppResult<TotpSetupResponse> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, principal.user_id.0)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    if user.mfa_enabled {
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
    code: &str,
) -> AppResult<RecoveryCodes> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, principal.user_id.0)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    if user.mfa_enabled {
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
    let codes: Vec<String> = (0..10).map(|_| token::recovery_code()).collect();
    let hashes: Vec<String> = codes.iter().map(|c| token::digest(c)).collect();
    iam::enable_mfa(&mut tx, user.id).await?;
    iam::replace_recovery_codes(&mut tx, user.id, &hashes).await?;
    let mut r = audit(meta, Some(user.id), None, "iam.mfa.enable", "user_account");
    r.resource_id = Some(user.id.to_string());
    r.details = serde_json::json!({ "method": "totp" });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    // Other sessions were created before MFA; end them.
    app.sessions.revoke_all(user.id).await?;
    Ok(RecoveryCodes { codes })
}
