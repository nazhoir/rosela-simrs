// SPDX-License-Identifier: AGPL-3.0-or-later
//! Registry and statistics settings per facility (the "Pengaturan >
//! Registri dan statistik" page), and the worker's sender. What is sent is
//! exactly what the preview shows, and only to `telemetry.registry_url`.

use super::{audit, validate};
use crate::config::telemetry_kill_switch;
use crate::dto::{TelemetrySettingsInput, TelemetrySettingsView};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta, VERSION};
use rosela_auth::authz::Principal;
use rosela_auth::token;
use rosela_db::PgConnection;
use rosela_db::repo::{core, telemetry as repo};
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

/// Modules of this version, as named in the statistics.
pub fn modules() -> Vec<String> {
    [
        "core",
        "outpatient",
        "emr",
        "pharmacy",
        "billing",
        "satusehat",
    ]
    .map(String::from)
    .to_vec()
}

/// What may describe one facility: its public facts and coarse counts.
async fn facts_of(
    c: &mut PgConnection,
    installation: Uuid,
    facility: Uuid,
    contact_email: Option<String>,
) -> AppResult<(FacilityFacts, UsageFacts)> {
    let f = core::get_facility(c, facility)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    let facts = FacilityFacts {
        facility_ref: rosela_telemetry::facility_ref(installation, facility),
        name: f.name,
        kind: f.kind,
        regency: f.regency,
        province: f.province,
        contact_email,
    };
    let usage = UsageFacts {
        enabled_modules: modules(),
        active_users: repo::facility_users(c, facility).await?.max(0) as u64,
        monthly_visits: repo::recent_visits(c, facility).await?.max(0) as u64,
        beds: 0,
    };
    Ok((facts, usage))
}

pub async fn preview(app: &App, p: &Principal, facility: Uuid) -> AppResult<TelemetryPreview> {
    p.require(FacilityId(facility), codes::TELEMETRY_MANAGE)?;
    let mut conn = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut conn, facility).await?;
    let installation = repo::installation_id(&mut conn)
        .await?
        .unwrap_or(Uuid::nil());
    let (facts, usage) =
        facts_of(&mut conn, installation, facility, s.contact_email.clone()).await?;
    let input = TelemetrySettingsInput {
        update_check: s.update_check,
        register_facility: s.register_facility,
        public_listing: s.public_listing,
        basic_stats: s.basic_stats,
        contact_email: s.contact_email,
    };
    Ok(build_preview(&input, installation, &facts, &usage))
}

// ----- the sender -------------------------------------------------------------------

const DAY: time::Duration = time::Duration::days(1);
const WEEK: time::Duration = time::Duration::days(7);

/// What one round of the sender did, for logs and tests.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SendReport {
    pub sent: Vec<String>,
    pub failed: Vec<String>,
}

fn hash(v: &serde_json::Value) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    Sha256::digest(v.to_string().as_bytes()).to_vec()
}

fn registry_base(app: &App) -> Option<String> {
    let url = app.config.telemetry.registry_url.as_deref()?.trim();
    if url.is_empty() {
        return None;
    }
    let ok = url.starts_with("https://")
        || url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost");
    ok.then(|| url.trim_end_matches('/').to_owned())
}

async fn post(
    http: &reqwest::Client,
    url: String,
    body: &serde_json::Value,
) -> Result<reqwest::Response, String> {
    let res = http
        .post(url)
        .json(body)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if res.status().is_success() {
        Ok(res)
    } else {
        Err(format!("registry answered {}", res.status().as_u16()))
    }
}

const UPDATE_CHECK: &str = "update_check";

/// One request to the registry; `key` names it in the delivery log.
struct Message {
    key: String,
    facility: Option<Uuid>,
    url: String,
    body: serde_json::Value,
}

/// What is due now: the update check, registrations and monthly statistics.
async fn due_messages(
    tx: &mut Tx,
    base: &str,
    installation: Uuid,
    consents: &[repo::ConsentRow],
    done: &[repo::DeliveryRow],
) -> AppResult<Vec<Message>> {
    let now = time::OffsetDateTime::now_utc();
    let last = |key: &str| done.iter().find(|d| d.key == key);
    let due = |key: &str, every: time::Duration| {
        last(key)
            .and_then(|d| d.last_sent_at)
            .is_none_or(|t| now - t >= every)
    };

    let mut messages: Vec<Message> = Vec::new();
    if consents.iter().any(|c| c.update_check) && due(UPDATE_CHECK, DAY) {
        let body = serde_json::to_value(rosela_telemetry::UpdateCheckPayload {
            schema_version: rosela_telemetry::SCHEMA_VERSION,
            installation_id: installation,
            rosela_version: VERSION.to_owned(),
            os: std::env::consts::OS.to_owned(),
        })
        .unwrap_or_default();
        messages.push(Message {
            key: UPDATE_CHECK.into(),
            facility: None,
            url: format!("{base}/v1/update-check"),
            body,
        });
    }
    for c in consents {
        let (facts, usage) =
            facts_of(tx, installation, c.facility_id, c.contact_email.clone()).await?;
        let input = TelemetrySettingsInput {
            update_check: false,
            register_facility: c.register_facility,
            public_listing: c.public_listing && c.register_facility,
            basic_stats: c.basic_stats,
            contact_email: c.contact_email.clone(),
        };
        let p = build_preview(&input, installation, &facts, &usage);
        let reg_key = format!("registration:{}", c.facility_id);
        if let Some(reg) = p.facility_registration {
            let body = serde_json::to_value(reg).unwrap_or_default();
            let changed =
                last(&reg_key).and_then(|d| d.payload_hash.as_deref()) != Some(&hash(&body)[..]);
            if changed || due(&reg_key, WEEK) {
                messages.push(Message {
                    key: reg_key,
                    facility: Some(c.facility_id),
                    url: format!("{base}/v1/facilities"),
                    body,
                });
            }
        }
        let stats_key = format!("stats:{}", c.facility_id);
        if let Some(stats) = p.basic_stats {
            let month = |t: time::OffsetDateTime| (t.year(), t.month());
            let sent_this_month = last(&stats_key)
                .and_then(|d| d.last_sent_at)
                .is_some_and(|t| month(t) == month(now));
            if !sent_this_month {
                let body = serde_json::to_value(stats).unwrap_or_default();
                messages.push(Message {
                    key: stats_key,
                    facility: Some(c.facility_id),
                    url: format!("{base}/v1/stats"),
                    body,
                });
            }
        }
    }
    Ok(messages)
}

/// A facility that withdrew its registration is removed from the registry.
fn due_withdrawals(
    base: &str,
    installation: Uuid,
    consents: &[repo::ConsentRow],
    done: &[repo::DeliveryRow],
) -> Vec<Message> {
    let mut withdrawals = Vec::new();
    for d in done {
        if let Some(f) = d.key.strip_prefix("registration:")
            && let Ok(f) = f.parse::<Uuid>()
            && d.last_sent_at.is_some()
            && !consents
                .iter()
                .any(|c| c.facility_id == f && c.register_facility)
        {
            let body = serde_json::json!({
                "schema_version": rosela_telemetry::SCHEMA_VERSION,
                "installation_id": installation,
                "facility_ref": rosela_telemetry::facility_ref(installation, f),
            });
            withdrawals.push(Message {
                key: d.key.clone(),
                facility: None,
                url: format!("{base}/v1/facilities/withdraw"),
                body,
            });
        }
    }
    withdrawals
}

/// Keeps the newest release the registry reported.
async fn store_release(tx: &mut Tx, res: reqwest::Response) -> AppResult<()> {
    if let Ok(answer) = res.json::<rosela_telemetry::UpdateAnswer>().await {
        repo::set_release(
            tx,
            &answer.latest_version,
            answer.release_url.as_deref(),
            answer.security,
        )
        .await?;
    }
    Ok(())
}

/// Sends what is due: the daily update check, facility registrations when
/// they changed or weekly (and their withdrawal), and monthly statistics.
/// Nothing at all with the kill switch, without a registry URL, or before
/// a facility consented.
pub async fn send_due(app: &App) -> AppResult<SendReport> {
    let mut report = SendReport::default();
    if telemetry_kill_switch() {
        return Ok(report);
    }
    let Some(base) = registry_base(app) else {
        return Ok(report);
    };
    let mut tx = app.system_tx().await?;
    let Some(installation) = repo::installation_id(&mut tx).await? else {
        return Ok(report);
    };
    let consents = repo::list_consents(&mut tx).await?;
    let done = repo::deliveries(&mut tx).await?;
    // Build every message first, inside the transaction.
    let messages = due_messages(&mut tx, &base, installation, &consents, &done).await?;
    let withdrawals = due_withdrawals(&base, installation, &consents, &done);
    tx.commit().await?;

    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(format!("rosela-simrs/{VERSION}"))
        .build()
        .map_err(|e| anyhow::anyhow!(e))?;
    for m in messages {
        let result = post(&http, m.url, &m.body).await;
        let mut tx = app.system_tx().await?;
        match result {
            Ok(res) => {
                if m.key == UPDATE_CHECK {
                    store_release(&mut tx, res).await?;
                }
                repo::record_sent(&mut tx, &m.key, m.facility, &hash(&m.body)).await?;
                report.sent.push(m.key);
            }
            Err(e) => {
                repo::record_error(&mut tx, &m.key, m.facility, &e).await?;
                report.failed.push(m.key);
            }
        }
        tx.commit().await?;
    }
    for m in withdrawals {
        let result = post(&http, m.url, &m.body).await;
        let mut tx = app.system_tx().await?;
        match result {
            Ok(_) => {
                repo::forget_delivery(&mut tx, &m.key).await?;
                report.sent.push(format!("withdraw:{}", m.key));
            }
            Err(e) => {
                repo::record_error(&mut tx, &m.key, None, &e).await?;
                report.failed.push(format!("withdraw:{}", m.key));
            }
        }
        tx.commit().await?;
    }
    Ok(report)
}

/// The newest release the registry reported, for the update notice.
pub async fn release(app: &App) -> AppResult<Option<crate::dto::ReleaseInfo>> {
    let mut tx = app.system_tx().await?;
    let r = repo::release(&mut tx).await?;
    tx.commit().await?;
    Ok(r.map(|r| crate::dto::ReleaseInfo {
        newer: rosela_telemetry::is_newer(&r.latest_version, VERSION),
        current_version: VERSION.to_owned(),
        latest_version: r.latest_version,
        // Only an https page is offered as a link.
        release_url: r.release_url.filter(|u| u.starts_with("https://")),
        security: r.security,
        checked_at: r.checked_at,
    }))
}
