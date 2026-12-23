// SPDX-License-Identifier: AGPL-3.0-or-later
//! Registry and statistics settings per facility (the "Pengaturan >
//! Registri dan statistik" page). Phase 0 stores the choices and previews the payloads; the
//! worker starts sending in phase 1.

use super::{audit, validate};
use crate::config::telemetry_kill_switch;
use crate::dto::{TelemetrySettingsInput, TelemetrySettingsView};
use crate::{App, AppError, AppResult, RequestMeta, VERSION};
use rosela_auth::authz::Principal;
use rosela_auth::token;
use rosela_db::PgConnection;
use rosela_db::repo::{core, iam, telemetry as repo};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_telemetry::{
    FacilityFacts, PreviewInput, TelemetryPreview, TelemetrySettings, UsageFacts,
};
use uuid::Uuid;

pub(crate) fn build_preview(
    input: &TelemetrySettingsInput,
    installation_id: Uuid,
    facility: &FacilityFacts,
    usage: &UsageFacts,
) -> TelemetryPreview {
    let settings = TelemetrySettings {
        update_check: input.update_check,
        register_facility: input.register_facility,
        public_listing: input.public_listing,
        basic_stats: input.basic_stats,
    };
    rosela_telemetry::preview(PreviewInput {
        settings: &settings,
        kill_switch: telemetry_kill_switch(),
        installation_id,
        rosela_version: VERSION,
        os: std::env::consts::OS,
        facility,
        usage,
    })
}

/// Saves the choices, keeps the installation identity in step with them
/// and records the change in the audit log.
pub(crate) async fn store_settings(
    c: &mut PgConnection,
    meta: &RequestMeta,
    actor: Uuid,
    facility_id: Uuid,
    input: &TelemetrySettingsInput,
) -> AppResult<()> {
    let row = repo::SettingRow {
        update_check: input.update_check,
        register_facility: input.register_facility,
        // Public listing only makes sense for a registered facility.
        public_listing: input.public_listing && input.register_facility,
        basic_stats: input.basic_stats,
        contact_email: validate::email(input.contact_email.as_deref())?,
        updated_at: None,
    };
    repo::upsert_setting(c, facility_id, &row, Some(actor)).await?;
    if repo::count_consenting(c).await? > 0 {
        repo::ensure_installation(c, token::random_token(32).as_bytes()).await?;
    } else {
        repo::delete_installation(c).await?;
    }
    let mut r = audit(
        meta,
        Some(actor),
        Some(facility_id),
        "telemetry.setting.update",
        "telemetry_setting",
    );
    r.details = serde_json::json!({
        "update_check": row.update_check,
        "register_facility": row.register_facility,
        "public_listing": row.public_listing,
        "basic_stats": row.basic_stats,
        "contact_email_set": row.contact_email.is_some(),
    });
    rosela_db::repo::audit::append(c, &r).await?;
    Ok(())
}

fn view(row: repo::SettingRow) -> TelemetrySettingsView {
    TelemetrySettingsView {
        update_check: row.update_check,
        register_facility: row.register_facility,
        public_listing: row.public_listing,
        basic_stats: row.basic_stats,
        contact_email: row.contact_email,
        kill_switch_active: telemetry_kill_switch(),
        updated_at: row.updated_at,
    }
}

pub async fn get_settings(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<TelemetrySettingsView> {
    p.require(FacilityId(facility), codes::TELEMETRY_MANAGE)?;
    let mut conn = app.facility_tx(facility).await?;
    Ok(view(repo::get_setting(&mut conn, facility).await?))
}

pub async fn update_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &TelemetrySettingsInput,
) -> AppResult<TelemetrySettingsView> {
    p.require(FacilityId(facility), codes::TELEMETRY_MANAGE)?;
    // System scope: whether the installation identity stays depends on the
    // choices of every facility, not only this one.
    let mut tx = app.system_tx().await?;
    store_settings(&mut tx, meta, p.user_id.0, facility, input).await?;
    let row = repo::get_setting(&mut tx, facility).await?;
    tx.commit().await?;
    Ok(view(row))
}

pub async fn preview(app: &App, p: &Principal, facility: Uuid) -> AppResult<TelemetryPreview> {
    p.require(FacilityId(facility), codes::TELEMETRY_MANAGE)?;
    let mut conn = app.facility_tx(facility).await?;
    let f = core::get_facility(&mut conn, facility)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    let s = repo::get_setting(&mut conn, facility).await?;
    let facts = FacilityFacts {
        name: f.name,
        kind: f.kind,
        regency: f.regency,
        province: f.province,
        contact_email: s.contact_email.clone(),
    };
    let usage = UsageFacts {
        enabled_modules: vec!["core".into()],
        facility_count: core::count_facilities(&mut conn).await?.max(0) as u32,
        active_users: iam::count_users(&mut conn).await?.max(0) as u64,
        monthly_visits: 0,
        beds: 0,
    };
    let installation = repo::installation_id(&mut conn)
        .await?
        .unwrap_or(Uuid::nil());
    let input = TelemetrySettingsInput {
        update_check: s.update_check,
        register_facility: s.register_facility,
        public_listing: s.public_listing,
        basic_stats: s.basic_stats,
        contact_email: s.contact_email,
    };
    Ok(build_preview(&input, installation, &facts, &usage))
}
