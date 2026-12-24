// SPDX-License-Identifier: AGPL-3.0-or-later
//! First-run setup wizard: the first facility, the first administrator and
//! the registry and statistics choices (all off unless ticked).

use super::{audit, facilities::insert_facility, telemetry, validate};
use crate::dto::{SetupRequest, SetupStatus, TelemetryPreviewRequest};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::token::constant_time_eq;
use rosela_db::repo::iam;
use rosela_telemetry::TelemetryPreview;
use uuid::Uuid;

pub async fn status(app: &App) -> AppResult<SetupStatus> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(SetupStatus {
        needs_setup: iam::count_users(&mut conn).await? == 0,
    })
}

fn check_token(app: &App, token: &str) -> AppResult<()> {
    if constant_time_eq(token.trim(), app.setup_token.as_str()) {
        Ok(())
    } else {
        Err(AppError::Unauthenticated("setup.token_invalid"))
    }
}

/// Builds the exact data that would be sent, for the wizard's "Lihat contoh
/// data" button. Nothing is stored or sent.
pub async fn preview_telemetry(
    app: &App,
    req: &TelemetryPreviewRequest,
) -> AppResult<TelemetryPreview> {
    if !status(app).await?.needs_setup {
        return Err(AppError::Conflict("setup.already_done"));
    }
    check_token(app, &req.setup_token)?;
    let facts = rosela_telemetry::FacilityFacts {
        facility_ref: Uuid::nil(),
        name: req.facility.name.trim().to_owned(),
        kind: req.facility.kind.as_str().to_owned(),
        regency: req.facility.regency.clone(),
        province: req.facility.province.clone(),
        contact_email: validate::email(req.telemetry.contact_email.as_deref())?,
    };
    let usage = rosela_telemetry::UsageFacts {
        enabled_modules: crate::usecase::telemetry::modules(),
        active_users: 1,
        ..Default::default()
    };
    Ok(telemetry::build_preview(
        &req.telemetry,
        Uuid::nil(),
        &facts,
        &usage,
    ))
}

pub async fn initialize(app: &App, meta: &RequestMeta, req: &SetupRequest) -> AppResult<()> {
    check_token(app, &req.setup_token)?;
    let username = validate::username(&req.admin.username)?;
    let display_name = validate::required("display_name", &req.admin.display_name, 200)?;
    app.hasher
        .check_policy(&req.admin.password, app.breached.as_ref())
        .map_err(|e| AppError::invalid("password", e.code()))?;
    if req.admin.password.trim().eq_ignore_ascii_case(&username) {
        return Err(AppError::invalid("password", "auth.password_is_username"));
    }
    let hasher = app.hasher.clone();
    let pw = req.admin.password.clone();
    let hash = tokio::task::spawn_blocking(move || hasher.hash(&pw))
        .await
        .map_err(|e| AppError::Internal(e.into()))?
        .map_err(|e| AppError::Internal(anyhow::anyhow!("{e}")))?;

    // System scope: the wizard creates the first facility and its settings.
    let mut tx = app.system_tx().await?;
    // Two browsers finishing the wizard at once: only one may win.
    rosela_db::sqlx::query("LOCK TABLE iam.user_account IN EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    if iam::count_users(&mut tx).await? > 0 {
        return Err(AppError::Conflict("setup.already_done"));
    }
    let facility_id = insert_facility(&mut tx, &req.facility).await?;
    let user_id = Uuid::now_v7();
    iam::insert_user(&mut tx, user_id, &username, &display_name, &hash).await?;
    iam::grant_role(&mut tx, user_id, "system_admin", facility_id).await?;
    let mut r = audit(
        meta,
        Some(user_id),
        Some(facility_id),
        "system.setup",
        "installation",
    );
    r.details = serde_json::json!({ "admin_username": username });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    telemetry::store_settings(&mut tx, meta, user_id, facility_id, &req.telemetry).await?;
    tx.commit().await?;
    Ok(())
}
