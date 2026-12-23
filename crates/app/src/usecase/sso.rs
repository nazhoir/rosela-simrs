// SPDX-License-Identifier: AGPL-3.0-or-later
//! Single sign-on with OpenID Connect: start, callback, link and unlink.
//!
//! The provider sign-in only replaces the password. An account is found by
//! the identity linked to it from the account security page, never by its
//! e-mail address, and accounts are never created here. With
//! `require_local_mfa` the account's own passkey or code is asked next.

use super::audit;
use super::auth::{LoginOutcome, begin_session};
use crate::dto::SsoIdentity;
use crate::sessions::{Session, SessionKind};
use crate::sso::{Pending, SsoService};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_audit::Outcome;
use rosela_db::repo::iam;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// How long the user has at the provider.
const FLOW_SECS: u64 = 600;
const STASH: &str = "oidc";

#[derive(Serialize, Deserialize)]
struct Flow {
    pending: Pending,
    /// Set when a signed-in user links an identity.
    link_user: Option<Uuid>,
}

/// What the callback did, for the redirect back to the web app.
pub enum CallbackResult {
    SignedIn(Box<LoginOutcome>),
    Linked,
}

fn service(app: &App) -> AppResult<&SsoService> {
    app.sso
        .as_ref()
        .ok_or(AppError::NotFound("auth.sso_not_configured"))
}

fn provider_error(err: crate::sso::SsoError) -> AppError {
    tracing::warn!(error = %err, "single sign-on failed");
    AppError::Unauthenticated("auth.sso_failed")
}

/// Starts a provider sign-in. Returns the provider URL and the value of
/// the short-lived browser cookie that ties the callback to this browser.
pub async fn start(app: &App, link: Option<&Session>) -> AppResult<(String, String)> {
    let sso = service(app)?;
    if let Some(session) = link {
        let mut conn = app.db.acquire().await.map_err(AppError::from)?;
        let user = iam::find_user(&mut conn, session.user_id)
            .await?
            .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
        super::auth::require_own_password(&user)?;
    }
    let (url, pending) = sso.start().await.map_err(provider_error)?;
    let binding = Uuid::new_v4();
    let flow = Flow {
        pending,
        link_user: link.map(|s| s.user_id),
    };
    let value = serde_json::to_string(&flow).map_err(|e| AppError::Internal(e.into()))?;
    app.sessions
        .stash(STASH, binding, &value, FLOW_SECS)
        .await?;
    Ok((url, binding.to_string()))
}

pub async fn callback(
    app: &App,
    meta: &RequestMeta,
    binding: Option<&str>,
    state: &str,
    code: &str,
) -> AppResult<CallbackResult> {
    let sso = service(app)?;
    let binding = binding
        .and_then(|b| b.parse::<Uuid>().ok())
        .ok_or(AppError::Unauthenticated("auth.sso_failed"))?;
    let flow: Flow = app
        .sessions
        .take(STASH, binding)
        .await?
        .and_then(|v| serde_json::from_str(&v).ok())
        .ok_or(AppError::Unauthenticated("auth.sso_failed"))?;
    // The state proves the provider answered this browser's own request.
    if !rosela_auth::token::constant_time_eq(state, &flow.pending.state) {
        return Err(AppError::Unauthenticated("auth.sso_failed"));
    }
    let identity = sso
        .finish(code, &flow.pending)
        .await
        .map_err(provider_error)?;

    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    if let Some(user_id) = flow.link_user {
        if !iam::link_identity(
            &mut tx,
            user_id,
            &identity.issuer,
            &identity.subject,
            identity.email.as_deref(),
        )
        .await?
        {
            return Err(AppError::Conflict("auth.sso_taken"));
        }
        let mut r = audit(meta, Some(user_id), None, "auth.sso_link", "user_account");
        r.resource_id = Some(user_id.to_string());
        r.details = serde_json::json!({ "issuer": identity.issuer });
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        tx.commit().await?;
        return Ok(CallbackResult::Linked);
    }

    let user_id = iam::use_identity(&mut tx, &identity.issuer, &identity.subject).await?;
    let user = match user_id {
        Some(id) => iam::find_user(&mut tx, id).await?.filter(|u| u.is_active),
        None => None,
    };
    let Some(user) = user else {
        let mut r = audit(meta, user_id, None, "auth.login", "user_account");
        r.outcome = Outcome::Denied;
        r.reason = Some(
            if user_id.is_some() {
                "inactive"
            } else {
                "sso_not_linked"
            }
            .into(),
        );
        r.details = serde_json::json!({ "method": "oidc", "issuer": identity.issuer });
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        tx.commit().await?;
        return Err(AppError::Unauthenticated(if user_id.is_some() {
            "auth.invalid_credentials"
        } else {
            "auth.sso_not_linked"
        }));
    };
    tx.commit().await?;
    let mfa = user.mfa_enabled && sso.require_local_mfa();
    let outcome = begin_session(app, meta, &user, SessionKind::Browser, mfa, "oidc").await?;
    Ok(CallbackResult::SignedIn(Box::new(outcome)))
}

pub async fn identities(app: &App, session: &Session) -> AppResult<Vec<SsoIdentity>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(iam::list_identities(&mut conn, session.user_id)
        .await?
        .into_iter()
        .map(|i| SsoIdentity {
            issuer: i.issuer,
            email: i.email,
            linked_at: i.linked_at,
            last_used_at: i.last_used_at,
        })
        .collect())
}

pub async fn unlink(app: &App, meta: &RequestMeta, session: &Session) -> AppResult<()> {
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let removed = iam::unlink_identities(&mut tx, session.user_id).await?;
    if removed > 0 {
        let mut r = audit(
            meta,
            Some(session.user_id),
            None,
            "auth.sso_unlink",
            "user_account",
        );
        r.resource_id = Some(session.user_id.to_string());
        rosela_db::repo::audit::append(&mut tx, &r).await?;
    }
    tx.commit().await?;
    Ok(())
}
