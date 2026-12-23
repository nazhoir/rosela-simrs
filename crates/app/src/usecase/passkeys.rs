// SPDX-License-Identifier: AGPL-3.0-or-later
//! Passkeys: adding and removing them, and signing in with one as the
//! second factor.

use super::auth::{
    self, LoginOutcome, complete_second_factor, limit_mfa, new_recovery_codes, second_factor_failed,
};
use super::{audit, validate};
use crate::dto::{PasskeyAdded, PasskeyInfo, PasskeyOptions};
use crate::sessions::Session;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::passkey::{PasskeyError, PasskeyService, credential_id_of};
use rosela_db::repo::iam;
use uuid::Uuid;

/// A ceremony must finish within five minutes of its start.
const CEREMONY_SECS: u64 = 300;
const REGISTER: &str = "passkey_register";
const SIGN_IN: &str = "passkey_login";

fn service(app: &App) -> AppResult<&PasskeyService> {
    app.passkeys
        .as_ref()
        .ok_or(AppError::Conflict("auth.passkey_unavailable"))
}

fn info(row: iam::PasskeyRow) -> PasskeyInfo {
    PasskeyInfo {
        id: row.id,
        name: row.name,
        created_at: row.created_at,
        last_used_at: row.last_used_at,
    }
}

fn from_passkey_error(err: PasskeyError) -> AppError {
    match err {
        PasskeyError::Rejected(reason) => {
            tracing::info!(%reason, "passkey rejected");
            AppError::invalid("credential", "auth.passkey_invalid")
        }
        other => AppError::Internal(other.into()),
    }
}

pub async fn list(app: &App, session: &Session) -> AppResult<Vec<PasskeyInfo>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(iam::list_passkeys(&mut conn, session.user_id)
        .await?
        .into_iter()
        .map(info)
        .collect())
}

/// Options for `navigator.credentials.create()`.
pub async fn start_registration(app: &App, session: &Session) -> AppResult<PasskeyOptions> {
    let service = service(app)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    super::auth::require_own_password(&user)?;
    let existing: Vec<_> = iam::list_passkeys(&mut conn, user.id)
        .await?
        .into_iter()
        .map(|p| p.passkey)
        .collect();
    let ceremony = service
        .start_registration(user.id, &user.username, &user.display_name, &existing)
        .map_err(from_passkey_error)?;
    app.sessions
        .stash(REGISTER, session.id, &ceremony.state, CEREMONY_SECS)
        .await?;
    Ok(PasskeyOptions {
        options: ceremony.options,
    })
}

/// Stores the new passkey. The first second factor of an account also turns
/// two-step verification on, returns recovery codes and signs out every
/// other session of the user.
pub async fn finish_registration(
    app: &App,
    meta: &RequestMeta,
    session: &Session,
    name: &str,
    credential: &serde_json::Value,
) -> AppResult<PasskeyAdded> {
    let service = service(app)?;
    let name = validate::required("name", name, 60)?;
    let state = app
        .sessions
        .take(REGISTER, session.id)
        .await?
        .ok_or(AppError::Conflict("auth.passkey_ceremony_expired"))?;
    let (credential_id, passkey) = service
        .finish_registration(credential, &state)
        .map_err(from_passkey_error)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, session.user_id)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    super::auth::require_own_password(&user)?;
    let row = iam::insert_passkey(&mut tx, user.id, &credential_id, &name, &passkey).await?;
    let first = !user.mfa_enabled;
    let recovery_codes = if first {
        iam::enable_mfa(&mut tx, user.id, false).await?;
        Some(new_recovery_codes(&mut tx, user.id).await?)
    } else {
        None
    };
    let mut r = audit(meta, Some(user.id), None, "iam.passkey.add", "passkey");
    r.resource_id = Some(row.id.to_string());
    r.details = serde_json::json!({ "first_factor": first });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    if first {
        // Keep this session: it just proved possession of the passkey.
        let ended = app.sessions.revoke_all(user.id, Some(session.id)).await?;
        app.events
            .to_user(user.id, crate::events::Event::sessions_ended(&ended))
            .await;
    }
    Ok(PasskeyAdded {
        passkey: info(row),
        recovery_codes,
    })
}

/// Removes a passkey, unless it is the account's only second factor.
pub async fn delete(
    app: &App,
    meta: &RequestMeta,
    session: &Session,
    passkey_id: Uuid,
) -> AppResult<()> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, session.user_id)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    let keys = iam::list_passkeys(&mut tx, user.id).await?;
    if !keys.iter().any(|k| k.id == passkey_id) {
        return Err(AppError::NotFound("auth.passkey_not_found"));
    }
    if keys.len() == 1 && !user.totp_enabled {
        return Err(AppError::Conflict("auth.passkey_last_factor"));
    }
    iam::delete_passkey(&mut tx, user.id, passkey_id).await?;
    let mut r = audit(meta, Some(user.id), None, "iam.passkey.remove", "passkey");
    r.resource_id = Some(passkey_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

/// Options for `navigator.credentials.get()` during a pending sign-in.
pub async fn start_sign_in(app: &App, pending_token: &str) -> AppResult<PasskeyOptions> {
    let service = service(app)?;
    let pending = auth::pending_session(app, pending_token).await?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let keys: Vec<_> = iam::list_passkeys(&mut conn, pending.user_id)
        .await?
        .into_iter()
        .map(|p| p.passkey)
        .collect();
    if keys.is_empty() {
        return Err(AppError::Conflict("auth.passkey_none"));
    }
    let ceremony = service
        .start_authentication(&keys)
        .map_err(from_passkey_error)?;
    app.sessions
        .stash(SIGN_IN, pending.id, &ceremony.state, CEREMONY_SECS)
        .await?;
    Ok(PasskeyOptions {
        options: ceremony.options,
    })
}

/// Completes a pending sign-in with the browser's passkey answer.
pub async fn finish_sign_in(
    app: &App,
    meta: &RequestMeta,
    pending_token: &str,
    credential: &serde_json::Value,
) -> AppResult<LoginOutcome> {
    let service = service(app)?;
    let pending = auth::pending_session(app, pending_token).await?;
    limit_mfa(app, &pending).await?;
    let state = app
        .sessions
        .take(SIGN_IN, pending.id)
        .await?
        .ok_or(AppError::Conflict("auth.passkey_ceremony_expired"))?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut tx, pending.user_id)
        .await?
        .filter(|u| u.is_active)
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    let wanted = credential_id_of(credential).map_err(from_passkey_error)?;
    let stored = iam::list_passkeys(&mut tx, user.id)
        .await?
        .into_iter()
        .find(|p| p.credential_id == wanted);
    let verified = match stored {
        Some(row) => service.finish_authentication(credential, &state, &row.passkey),
        None => Err(PasskeyError::Rejected("unknown credential".into())),
    };
    let verified = match verified {
        Ok(v) => v,
        Err(PasskeyError::Rejected(reason)) => {
            tracing::info!(%reason, "passkey sign-in rejected");
            drop(tx);
            return Err(second_factor_failed(app, meta, &pending, "passkey").await);
        }
        Err(other) => return Err(AppError::Internal(other.into())),
    };
    iam::touch_passkey(
        &mut tx,
        user.id,
        &verified.credential_id,
        verified.updated.as_ref(),
    )
    .await?;
    complete_second_factor(app, meta, tx, pending_token, &pending, "passkey").await
}
