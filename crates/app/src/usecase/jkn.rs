// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue (Antrean Online).
//!
//! Rosela tells BPJS about each JKN outpatient visit once its SEP is
//! issued (`antrean/add`), then about its steps (`antrean/updatewaktu`,
//! task ids 3 to 7) and a cancellation (`antrean/batal`), through the
//! outbox so that a slow gateway never holds up the desk. Mobile JKN calls
//! Rosela (the facility's web service) to see a doctor's queue, take a
//! queue number for a day, see how many are ahead, cancel and check in.
//!
//! Field names follow the Antrean Online catalogue as bridging libraries
//! describe it; check them against the version BPJS gives the facility.

use super::{audit_for, secrets, validate};
use crate::dto::{
    AntreanSettings, AntreanSettingsInput, JknBookRequest, JknBookingRequest, JknStatusRequest,
};
use crate::state::Tx;
use crate::usecase::outbox::Outcome;
use crate::usecase::visits::take_number;
use crate::{App, AppError, AppResult, RequestMeta};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rosela_auth::authz::Principal;
use rosela_db::repo::jkn::{self as repo, QueueRow};
use rosela_db::repo::visit::{self as visits, NewVisit};
use rosela_db::repo::{bpjs, core, emergency, patient};
use rosela_domain::bpjs::{SepBasis, SepService};
use rosela_domain::ids::FacilityId;
use rosela_domain::jkn::{
    booking_code, format_hours, parse_hours, task, utc_offset_hours, visit_kind,
};
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitSource, VisitStatus};
use rosela_integrations::bpjs::{self as client, BpjsConfig, Client, Service};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};
use uuid::Uuid;

/// Outbox kind of a message to the Antrean gateway.
pub const KIND: &str = "bpjs.antrean";
const TOKEN_AAD: &[u8] = b"jkn-ws-token";
const TOKEN_SECS: i64 = 3600;
/// Minutes Rosela estimates per patient.
const MINUTES_PER_PATIENT: i64 = 10;
/// The quota reported for a schedule without one.
const OPEN_QUOTA: i64 = 999;

fn ws_path(facility: Uuid) -> String {
    format!("/api/v1/jkn/{facility}")
}

// ----- settings ------------------------------------------------------------------

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<AntreanSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility).await?;
    Ok(AntreanSettings {
        available: s.is_some(),
        enabled: s.as_ref().is_some_and(|s| s.antrean_enabled),
        antrean_url: s.as_ref().and_then(|s| s.antrean_url.clone()),
        has_user_key: s.as_ref().is_some_and(|s| s.antrean_user_key.is_some()),
        ws_username: s.as_ref().and_then(|s| s.ws_username.clone()),
        has_ws_password: s.as_ref().is_some_and(|s| s.ws_password_hash.is_some()),
        ws_path: ws_path(facility),
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AntreanSettingsInput,
) -> AppResult<AntreanSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let url = validate::optional("antrean_url", input.antrean_url.as_deref(), 300)?;
    if let Some(u) = &url {
        client::check_url(u).map_err(|_| AppError::invalid("antrean_url", "bpjs.url_invalid"))?;
    }
    let username = validate::optional("ws_username", input.ws_username.as_deref(), 100)?;
    let new_password = input.ws_password.as_deref().unwrap_or_default();
    let new_hash = if new_password.trim().is_empty() {
        None
    } else if new_password.chars().count() < 12 {
        return Err(AppError::invalid("ws_password", "jkn.password_short"));
    } else {
        let (hasher, pw) = (app.hasher.clone(), new_password.to_owned());
        let hash = tokio::task::spawn_blocking(move || hasher.hash(&pw))
            .await
            .map_err(|e| AppError::Internal(e.into()))?
            .map_err(|e| AppError::Internal(anyhow::anyhow!(e.to_string())))?;
        Some(hash)
    };
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_setting(&mut tx, facility)
        .await?
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    let user_key = match validate::optional("user_key", input.user_key.as_deref(), 500)? {
        Some(k) => Some(app.cipher.encrypt(
            k.as_bytes(),
            &secrets::bpjs_aad(facility, "antrean_user_key"),
        )),
        None => old.antrean_user_key.clone(),
    };
    let password = new_hash.or_else(|| old.ws_password_hash.clone());
    if input.enabled && (url.is_none() || user_key.is_none()) {
        return Err(AppError::invalid("antrean_url", "jkn.settings_incomplete"));
    }
    if username.is_some() != password.is_some() {
        return Err(AppError::invalid(
            "ws_password",
            "jkn.ws_credentials_incomplete",
        ));
    }
    repo::save_setting(
        &mut tx,
        facility,
        input.enabled,
        url.as_deref(),
        user_key.as_deref(),
        username.as_deref(),
        password.as_deref(),
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.bpjs.antrean",
        "facility",
        facility,
    );
    r.details = json!({
        "enabled": input.enabled,
        "user_key_changed": secrets::given(input.user_key.as_deref()),
        "password_changed": secrets::given(input.ws_password.as_deref()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    settings(app, p, facility).await
}

// ----- telling BPJS --------------------------------------------------------------

async fn enabled(tx: &mut Tx, facility: Uuid) -> AppResult<bool> {
    Ok(repo::get_setting(tx, facility)
        .await?
        .is_some_and(|s| s.antrean_enabled))
}

fn now_ms() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// A SEP was issued: a desk visit is added to the online queue; a visit
/// booked in Mobile JKN moves on to "admission done".
pub(crate) async fn on_sep(
    tx: &mut Tx,
    facility: Uuid,
    visit: &visits::VisitView,
    sep: &bpjs::SepRow,
) -> AppResult<()> {
    // Online queue tasks are for polyclinic visits only.
    if sep.service != SepService::Outpatient.as_str()
        || !enabled(tx, facility).await?
        || emergency::is_arrival(tx, facility, visit.id).await?
    {
        return Ok(());
    }
    let basis = SepBasis::parse(&sep.basis).unwrap_or(SepBasis::PrimaryReferral);
    let existing = repo::get(tx, facility, visit.id).await?;
    if existing.is_none() {
        let nik = patient::get(tx, facility, visit.patient_id)
            .await?
            .and_then(|p| p.nik);
        repo::insert(
            tx,
            &QueueRow {
                visit_id: visit.id,
                facility_id: facility,
                booking_code: booking_code(visit.visit_date, &visit.queue_code),
                origin: "rosela".into(),
                status: "pending".into(),
                card_number: Some(sep.card_number.clone()),
                nik,
                phone: None,
                referral_number: sep
                    .control_number
                    .clone()
                    .or_else(|| sep.referral_number.clone()),
                visit_kind: visit_kind(basis),
                last_task: 0,
                sent_task: 0,
                problem: None,
            },
        )
        .await?;
        crate::usecase::outbox::enqueue(
            tx,
            Some(facility),
            KIND,
            &json!({ "visit_id": visit.id, "event": "add" }),
        )
        .await?;
    }
    step(tx, facility, visit.id, task::ADMISSION_DONE).await
}

/// A visit reached a step; earlier steps not yet queued are queued first,
/// in order.
pub(crate) async fn step(tx: &mut Tx, facility: Uuid, visit_id: Uuid, to: i16) -> AppResult<()> {
    let Some(row) = repo::get(tx, facility, visit_id).await? else {
        return Ok(());
    };
    if row.status == "cancelled" || row.last_task >= to {
        return Ok(());
    }
    let from = (row.last_task + 1).max(task::ADMISSION_DONE);
    if repo::raise_task(tx, facility, visit_id, to).await? {
        let at = now_ms();
        for t in from..=to {
            crate::usecase::outbox::enqueue(
                tx,
                Some(facility),
                KIND,
                &json!({ "visit_id": visit_id, "event": "task", "task": t, "at": at }),
            )
            .await?;
        }
    }
    Ok(())
}

/// A visit was cancelled at the desk.
pub(crate) async fn cancelled(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    reason: &str,
) -> AppResult<()> {
    let Some(row) = repo::get(tx, facility, visit_id).await? else {
        return Ok(());
    };
    if row.status == "cancelled" {
        return Ok(());
    }
    repo::mark(tx, facility, visit_id, "cancelled", None, None).await?;
    crate::usecase::outbox::enqueue(
        tx,
        Some(facility),
        KIND,
        &json!({ "visit_id": visit_id, "event": "cancel", "reason": reason }),
    )
    .await?;
    Ok(())
}

pub(super) async fn connect(app: &App, facility: Uuid) -> AppResult<Client> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility)
        .await?
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    drop(tx);
    let (Some(url), Some(key)) = (s.antrean_url.as_deref(), s.antrean_user_key.as_deref()) else {
        return Err(AppError::Conflict("bpjs.not_configured"));
    };
    Client::new(
        Service::Antrean,
        &BpjsConfig {
            base_url: url.to_owned(),
            cons_id: s.cons_id.clone(),
            secret: secrets::open_bpjs(app, facility, "secret", &s.secret)?,
            user_key: secrets::open_bpjs(app, facility, "antrean_user_key", key)?,
        },
    )
    .map_err(|_| AppError::Conflict("bpjs.not_configured"))
}

fn local_ms(day: Date, at: Time, zone: &str) -> i64 {
    let offset = UtcOffset::from_hms(utc_offset_hours(zone), 0, 0).unwrap_or(UtcOffset::UTC);
    PrimitiveDateTime::new(day, at)
        .assume_offset(offset)
        .unix_timestamp()
        * 1000
}

/// Quota, remaining quota and the estimated time of a queue number.
struct Numbers {
    quota: i64,
    left: i64,
    estimate_ms: i64,
    hours: String,
}

async fn numbers(
    tx: &mut Tx,
    facility: Uuid,
    schedule: &repo::Slot,
    day: Date,
    number: i32,
) -> AppResult<Numbers> {
    let tally = repo::tally(tx, schedule.id, day).await?;
    let quota = schedule.quota.map_or(OPEN_QUOTA, i64::from);
    let zone = core::get_facility(tx, facility)
        .await?
        .map(|f| f.time_zone)
        .unwrap_or_default();
    Ok(Numbers {
        quota,
        left: (quota - tally.total).max(0),
        estimate_ms: local_ms(day, schedule.starts_at, &zone)
            + i64::from(number - 1).max(0) * MINUTES_PER_PATIENT * 60_000,
        hours: format_hours(schedule.starts_at, schedule.ends_at),
    })
}

async fn add_body(tx: &mut Tx, facility: Uuid, row: &QueueRow) -> AppResult<Value> {
    let v = visits::get(tx, facility, row.visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let poli = bpjs::poli_code(tx, facility, v.unit_id)
        .await?
        .ok_or(AppError::Conflict("bpjs.poli_unmapped"))?;
    let doctor = v
        .practitioner_id
        .ok_or(AppError::Conflict("bpjs.doctor_missing"))?;
    let dpjp = bpjs::dpjp_code(tx, facility, doctor)
        .await?
        .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
    let schedule = match v.schedule_id {
        Some(id) => core::get_schedule(tx, facility, id)
            .await?
            .map(|s| repo::Slot {
                id: s.id,
                starts_at: s.starts_at,
                ends_at: s.ends_at,
                quota: s.quota,
            }),
        None => None,
    }
    .ok_or(AppError::Conflict("jkn.schedule_missing"))?;
    let n = numbers(tx, facility, &schedule, v.visit_date, v.queue_number).await?;
    let new_patient = match patient::get(tx, facility, v.patient_id).await? {
        Some(p) => core::facility_date(tx, facility, p.created_at).await? == v.visit_date,
        None => false,
    };
    Ok(json!({
        "kodebooking": row.booking_code,
        "jenispasien": "JKN",
        "nomorkartu": row.card_number.clone().unwrap_or_default(),
        "nik": row.nik.clone().unwrap_or_default(),
        "nohp": row.phone.clone().unwrap_or_default(),
        "kodepoli": poli,
        "namapoli": v.unit_name,
        "pasienbaru": i32::from(new_patient),
        "norm": v.mrn,
        "tanggalperiksa": v.visit_date.to_string(),
        "kodedokter": dpjp.parse::<i64>().unwrap_or_default(),
        "namadokter": v.practitioner_name.unwrap_or_default(),
        "jampraktek": n.hours,
        "jeniskunjungan": row.visit_kind,
        "nomorreferensi": row.referral_number.clone().unwrap_or_default(),
        "nomorantrean": v.queue_code,
        "angkaantrean": v.queue_number,
        "estimasidilayani": n.estimate_ms,
        "sisakuotajkn": n.left,
        "kuotajkn": n.quota,
        "sisakuotanonjkn": n.left,
        "kuotanonjkn": n.quota,
        "keterangan": "Peserta harap datang 30 menit lebih awal untuk pendaftaran."
    }))
}

/// Sends one outbox message to the Antrean gateway. A refusal is recorded
/// on the queue entry and not retried; network trouble is.
pub async fn send(app: &App, facility: Uuid, payload: &Value) -> AppResult<Outcome> {
    let visit_id: Uuid = payload["visit_id"]
        .as_str()
        .and_then(|v| v.parse().ok())
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let mut tx = app.facility_tx(facility).await?;
    let Some(row) = repo::get(&mut tx, facility, visit_id).await? else {
        return Ok(Outcome::Done);
    };
    let event = payload["event"].as_str().unwrap_or_default();
    let (path, body, sent_task) = match event {
        "add" => {
            if row.status != "pending" {
                return Ok(Outcome::Done);
            }
            match add_body(&mut tx, facility, &row).await {
                Ok(b) => ("antrean/add", b, None),
                Err(e) => {
                    repo::mark(&mut tx, facility, visit_id, "failed", None, Some(e.code())).await?;
                    tx.commit().await?;
                    return Ok(Outcome::Done);
                }
            }
        }
        "task" => {
            let t = payload["task"]
                .as_i64()
                .and_then(|t| i16::try_from(t).ok())
                .unwrap_or_default();
            match row.status.as_str() {
                "pending" => return Ok(Outcome::Retry("waiting for the booking".into())),
                "added" => {}
                _ => return Ok(Outcome::Done),
            }
            if row.sent_task >= t {
                return Ok(Outcome::Done);
            }
            if t > task::ADMISSION_DONE && row.sent_task < t - 1 {
                return Ok(Outcome::Retry(format!("waiting for task {}", t - 1)));
            }
            let at = payload["at"].as_i64().unwrap_or_else(now_ms);
            (
                "antrean/updatewaktu",
                json!({ "kodebooking": row.booking_code, "taskid": t, "waktu": at }),
                Some(t),
            )
        }
        "cancel" => (
            "antrean/batal",
            json!({ "kodebooking": row.booking_code,
                    "keterangan": payload["reason"].as_str().unwrap_or("Dibatalkan") }),
            None,
        ),
        _ => return Ok(Outcome::Done),
    };
    drop(tx);
    let c = connect(app, facility).await?;
    let result = c.post(path, &body).await;
    let mut tx = app.facility_tx(facility).await?;
    let status = match event {
        "add" => "added",
        "cancel" => "cancelled",
        _ => row.status.as_str(),
    };
    let outcome = match result {
        Ok(_) => {
            repo::mark(&mut tx, facility, visit_id, status, sent_task, None).await?;
            Outcome::Done
        }
        Err(e) if e.is_retryable() => Outcome::Retry(e.to_string()),
        Err(client::Error::Refused { message, .. }) => {
            let failed = if event == "add" { "failed" } else { status };
            repo::mark(&mut tx, facility, visit_id, failed, None, Some(&message)).await?;
            Outcome::Done
        }
        Err(e) => {
            repo::mark(
                &mut tx,
                facility,
                visit_id,
                row.status.as_str(),
                None,
                Some(&e.to_string()),
            )
            .await?;
            Outcome::Retry(e.to_string())
        }
    };
    tx.commit().await?;
    Ok(outcome)
}

// ----- the web service Mobile JKN calls -------------------------------------------

/// What the web service answers: `metadata.code` 200 for success, 201 for
/// a refusal and 202 for a patient not known here, with a message the
/// patient reads in Mobile JKN.
pub struct WsReply {
    pub code: u16,
    pub message: String,
    pub response: Option<Value>,
}

impl WsReply {
    fn ok(response: Value) -> Self {
        WsReply {
            code: 200,
            message: "Ok".into(),
            response: Some(response),
        }
    }

    fn done() -> Self {
        WsReply {
            code: 200,
            message: "Ok".into(),
            response: None,
        }
    }

    fn refuse(message: &str) -> Self {
        WsReply {
            code: 201,
            message: message.into(),
            response: None,
        }
    }
}

fn internal<E: std::fmt::Display>(e: E) -> WsReply {
    tracing::warn!(error = %e, "Mobile JKN request failed");
    WsReply::refuse("Terjadi kesalahan. Silakan coba lagi.")
}

/// Checks the credentials the facility gave BPJS. Hashing is slow on
/// purpose, so it runs outside the transaction and the async threads, and
/// also when the username is wrong, so that the answer takes as long.
async fn ws_password_matches(
    app: &App,
    facility: Uuid,
    username: &str,
    password: &str,
) -> AppResult<bool> {
    let mut tx = app.facility_tx(facility).await?;
    let stored = repo::get_setting(&mut tx, facility)
        .await?
        .filter(|s| s.ws_username.as_deref() == Some(username))
        .and_then(|s| s.ws_password_hash);
    drop(tx);
    let (hasher, pw) = (app.hasher.clone(), password.to_owned());
    tokio::task::spawn_blocking(move || match stored {
        Some(h) => hasher.verify(&pw, &h),
        None => {
            hasher.burn_time(&pw);
            false
        }
    })
    .await
    .map_err(|e| AppError::Internal(e.into()))
}

/// Issues a token for an hour when the user name and password match.
pub async fn ws_token(
    app: &App,
    meta: &RequestMeta,
    facility: Uuid,
    username: &str,
    password: &str,
) -> WsReply {
    // An address that keeps failing waits, longer each time. The lock is
    // per address, so guessing from elsewhere does not lock BPJS out.
    let key = format!(
        "jkn:{facility}:ip:{}",
        meta.ip.as_deref().unwrap_or("unknown")
    );
    match app.limiter.locked_for(&key).await {
        Ok(None) => {}
        Ok(Some(_)) => {
            return WsReply::refuse("Terlalu banyak percobaan. Silakan coba lagi nanti.");
        }
        Err(e) => return internal(e),
    }
    match ws_password_matches(app, facility, username, password).await {
        Ok(true) => {}
        Ok(false) => {
            if let Err(e) = app.limiter.record_failure(&key).await {
                return internal(e);
            }
            return WsReply::refuse("Username atau password tidak sesuai");
        }
        Err(e) => return internal(e),
    }
    if let Err(e) = app.limiter.clear_failures(&key).await {
        return internal(e);
    }
    let expires = OffsetDateTime::now_utc().unix_timestamp() + TOKEN_SECS;
    let sealed = app.cipher.encrypt(
        format!("{facility}|{username}|{expires}").as_bytes(),
        TOKEN_AAD,
    );
    WsReply::ok(json!({ "token": URL_SAFE_NO_PAD.encode(sealed) }))
}

/// Checks the token and user name of a call.
pub fn ws_check(app: &App, facility: Uuid, username: &str, token: &str) -> Result<(), WsReply> {
    let expired = || WsReply::refuse("Token tidak valid atau kedaluwarsa");
    let data = URL_SAFE_NO_PAD
        .decode(token.trim())
        .map_err(|_| expired())?;
    let plain = app
        .cipher
        .decrypt(&data, TOKEN_AAD)
        .map_err(|_| expired())?;
    let text = String::from_utf8(plain).map_err(|_| expired())?;
    let mut parts = text.splitn(3, '|');
    let (Some(f), Some(u), Some(exp)) = (parts.next(), parts.next(), parts.next()) else {
        return Err(expired());
    };
    let exp: i64 = exp.parse().map_err(|_| expired())?;
    if f != facility.to_string()
        || u != username
        || exp < OffsetDateTime::now_utc().unix_timestamp()
    {
        return Err(expired());
    }
    Ok(())
}

fn code_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn parse_day(value: &str) -> Option<Date> {
    Date::parse(
        value.trim(),
        time::macros::format_description!("[year]-[month]-[day]"),
    )
    .ok()
}

/// How many days ahead Mobile JKN may book.
const BOOKING_DAYS: i64 = 90;

struct Target {
    unit: repo::Named,
    doctor: repo::Named,
    slot: repo::Slot,
    day: Date,
}

/// Finds the unit, doctor and schedule a request names.
async fn target(
    tx: &mut Tx,
    facility: Uuid,
    poli: &str,
    doctor: &Value,
    day: &str,
    hours: &str,
) -> Result<Target, WsReply> {
    let day = parse_day(day).ok_or_else(|| WsReply::refuse("Format tanggal tidak sesuai"))?;
    let unit = repo::unit_by_poli(tx, facility, poli.trim())
        .await
        .map_err(internal)?
        .ok_or_else(|| WsReply::refuse("Poli tidak ditemukan"))?;
    let doctor = repo::doctor_by_dpjp(tx, facility, &code_text(doctor))
        .await
        .map_err(internal)?
        .ok_or_else(|| WsReply::refuse("Dokter tidak ditemukan"))?;
    let (start, end) =
        parse_hours(hours).map_err(|_| WsReply::refuse("Format jam praktik tidak sesuai"))?;
    let weekday = i16::from(day.weekday().number_from_monday());
    let slot = repo::slots(tx, facility, unit.id, doctor.id, weekday)
        .await
        .map_err(internal)?
        .into_iter()
        .find(|s| s.starts_at == start && s.ends_at == end)
        .ok_or_else(|| {
            WsReply::refuse("Jadwal dokter tidak ditemukan pada tanggal dan jam tersebut")
        })?;
    Ok(Target {
        unit,
        doctor,
        slot,
        day,
    })
}

/// `statusantrean`: the queue of a doctor on a day.
pub async fn ws_status(app: &App, facility: Uuid, req: &JknStatusRequest) -> WsReply {
    let Ok(mut tx) = app.facility_tx(facility).await else {
        return WsReply::refuse("Terjadi kesalahan. Silakan coba lagi.");
    };
    let t = match target(
        &mut tx,
        facility,
        &req.kodepoli,
        &req.kodedokter,
        &req.tanggalperiksa,
        &req.jampraktek,
    )
    .await
    {
        Ok(t) => t,
        Err(r) => return r,
    };
    let (Ok(tally), Ok(n)) = (
        repo::tally(&mut tx, t.slot.id, t.day).await,
        numbers(&mut tx, facility, &t.slot, t.day, 1).await,
    ) else {
        return WsReply::refuse("Terjadi kesalahan. Silakan coba lagi.");
    };
    WsReply::ok(json!({
        "namapoli": t.unit.name,
        "namadokter": t.doctor.name,
        "totalantrean": tally.total,
        "sisaantrean": tally.waiting,
        "antreanpanggil": tally.called.unwrap_or_else(|| "-".into()),
        "sisakuotajkn": n.left,
        "kuotajkn": n.quota,
        "sisakuotanonjkn": n.left,
        "kuotanonjkn": n.quota,
        "keterangan": ""
    }))
}

/// `ambilantrean`: books a JKN visit for a day on the doctor's schedule.
pub async fn ws_book(app: &App, facility: Uuid, req: &JknBookRequest) -> WsReply {
    match book(app, facility, req).await {
        Ok(r) | Err(r) => r,
    }
}

/// The patient by NIK, or else by the record number Mobile JKN sends.
async fn registered_patient(
    tx: &mut Tx,
    facility: Uuid,
    req: &JknBookRequest,
) -> Result<Option<patient::PatientRow>, WsReply> {
    let found = patient::find_by_identifier(tx, facility, None, Some(req.nik.trim()))
        .await
        .map_err(internal)?;
    Ok(
        match (
            found,
            req.norm.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        ) {
            (Some(p), _) => Some(p),
            (None, Some(mrn)) => patient::find_by_identifier(tx, facility, Some(mrn), None)
                .await
                .map_err(internal)?,
            (None, None) => None,
        },
    )
}

/// Bookings are taken from today up to `BOOKING_DAYS` ahead.
async fn check_day(tx: &mut Tx, facility: Uuid, day: Date) -> Result<(), WsReply> {
    let (today, _) = core::facility_today(tx, facility).await.map_err(internal)?;
    if day < today {
        return Err(WsReply::refuse("Tanggal periksa sudah lewat"));
    }
    if day > today + time::Duration::days(BOOKING_DAYS) {
        return Err(WsReply::refuse("Tanggal periksa terlalu jauh"));
    }
    Ok(())
}

/// One number per patient, unit and day, while the schedule has room. The
/// schedule stays locked until the booking is stored, as at the desk, so two
/// bookings cannot both take the last place.
async fn check_free(
    tx: &mut Tx,
    facility: Uuid,
    t: &Target,
    patient_id: Uuid,
) -> Result<(), WsReply> {
    core::lock_schedule(tx, facility, t.slot.id)
        .await
        .map_err(internal)?;
    if visits::has_open_visit(tx, patient_id, t.unit.id, t.day)
        .await
        .map_err(internal)?
    {
        return Err(WsReply::refuse(
            "Nomor antrean hanya dapat diambil 1 kali pada tanggal dan poli yang sama",
        ));
    }
    if let Some(q) = t.slot.quota
        && visits::count_on_schedule(tx, t.slot.id, t.day)
            .await
            .map_err(internal)?
            >= i64::from(q)
    {
        return Err(WsReply::refuse("Kuota jadwal dokter sudah penuh"));
    }
    Ok(())
}

/// An audit record of something Mobile JKN did to a visit.
fn queue_audit(action: &'static str, facility: Uuid, visit_id: Uuid) -> rosela_audit::AuditRecord {
    let mut r = rosela_audit::AuditRecord::now(action, "visit");
    r.facility_id = Some(facility);
    r.resource_id = Some(visit_id.to_string());
    r
}

/// Registers the visit with the next queue number of the unit.
async fn insert_visit(
    tx: &mut Tx,
    facility: Uuid,
    t: &Target,
    patient_id: Uuid,
) -> Result<(Uuid, i32, String), WsReply> {
    let unit = core::get_unit(tx, facility, t.unit.id)
        .await
        .map_err(internal)?
        .ok_or_else(|| WsReply::refuse("Poli tidak ditemukan"))?;
    let (number, code) = take_number(tx, facility, &unit, t.day)
        .await
        .map_err(internal)?;
    let visit_id = Uuid::now_v7();
    visits::insert(
        tx,
        &NewVisit {
            id: visit_id,
            facility_id: facility,
            patient_id,
            unit_id: unit.id,
            practitioner_id: Some(t.doctor.id),
            schedule_id: Some(t.slot.id),
            visit_date: t.day,
            payer: Payer::Bpjs.as_str().into(),
            queue_number: number,
            queue_code: code.clone(),
            source: VisitSource::MobileJkn.as_str().into(),
            registered_by: None,
            registered_device: None,
        },
    )
    .await
    .map_err(internal)?;
    Ok((visit_id, number, code))
}

async fn book(app: &App, facility: Uuid, req: &JknBookRequest) -> Result<WsReply, WsReply> {
    let mut tx = app.facility_tx(facility).await.map_err(internal)?;
    let card = rosela_domain::bpjs::check_card(&req.nomorkartu)
        .map_err(|_| WsReply::refuse("Nomor kartu tidak sesuai"))?;
    let kind = code_text(&req.jeniskunjungan)
        .parse::<i16>()
        .ok()
        .filter(|k| (1..=4).contains(k))
        .ok_or_else(|| WsReply::refuse("Jenis kunjungan tidak sesuai"))?;
    let t = target(
        &mut tx,
        facility,
        &req.kodepoli,
        &req.kodedokter,
        &req.tanggalperiksa,
        &req.jampraktek,
    )
    .await?;
    check_day(&mut tx, facility, t.day).await?;
    let Some(person) = registered_patient(&mut tx, facility, req).await? else {
        return Err(WsReply {
            code: 202,
            message: "Pasien baru. Silakan mendaftar di loket pendaftaran.".into(),
            response: None,
        });
    };
    check_free(&mut tx, facility, &t, person.id).await?;
    let (visit_id, number, code) = insert_visit(&mut tx, facility, &t, person.id).await?;
    let booking = booking_code(t.day, &code);
    repo::insert(
        &mut tx,
        &QueueRow {
            visit_id,
            facility_id: facility,
            booking_code: booking.clone(),
            origin: "mobile_jkn".into(),
            // BPJS made the booking, so it already knows it.
            status: "added".into(),
            card_number: Some(card),
            nik: Some(req.nik.trim().to_owned()),
            phone: req.nohp.clone(),
            referral_number: req.nomorreferensi.clone(),
            visit_kind: kind,
            last_task: 0,
            sent_task: 0,
            problem: None,
        },
    )
    .await
    .map_err(internal)?;
    let mut r = queue_audit("jkn.queue.book", facility, visit_id);
    r.details = json!({ "booking": booking });
    rosela_db::repo::audit::append(&mut tx, &r)
        .await
        .map_err(internal)?;
    let n = numbers(&mut tx, facility, &t.slot, t.day, number)
        .await
        .map_err(|_| WsReply::refuse("Terjadi kesalahan. Silakan coba lagi."))?;
    tx.commit().await.map_err(internal)?;
    Ok(WsReply::ok(json!({
        "nomorantrean": code,
        "angkaantrean": number,
        "kodebooking": booking,
        "norm": person.mrn,
        "namapoli": t.unit.name,
        "namadokter": t.doctor.name,
        "estimasidilayani": n.estimate_ms,
        "sisakuotajkn": n.left,
        "kuotajkn": n.quota,
        "sisakuotanonjkn": n.left,
        "kuotanonjkn": n.quota,
        "keterangan": "Peserta harap datang 30 menit lebih awal untuk pendaftaran."
    })))
}

async fn booked(
    tx: &mut Tx,
    facility: Uuid,
    code: &str,
) -> Result<(QueueRow, visits::VisitView), WsReply> {
    let row = repo::by_booking(tx, facility, code.trim())
        .await
        .map_err(internal)?
        .ok_or_else(|| WsReply::refuse("Kode booking tidak ditemukan"))?;
    let v = visits::get(tx, facility, row.visit_id)
        .await
        .map_err(internal)?
        .ok_or_else(|| WsReply::refuse("Kode booking tidak ditemukan"))?;
    Ok((row, v))
}

/// `sisaantrean`: how many are ahead of a booking.
pub async fn ws_remaining(app: &App, facility: Uuid, req: &JknBookingRequest) -> WsReply {
    let r: Result<WsReply, WsReply> = async {
        let mut tx = app.facility_tx(facility).await.map_err(internal)?;
        let (row, v) = booked(&mut tx, facility, &req.kodebooking).await?;
        if row.status == "cancelled" || v.status == VisitStatus::Cancelled.as_str() {
            return Err(WsReply::refuse("Antrean sudah dibatalkan"));
        }
        let schedule = v
            .schedule_id
            .ok_or_else(|| WsReply::refuse("Jadwal dokter tidak ditemukan"))?;
        let ahead = repo::ahead(&mut tx, schedule, v.visit_date, v.queue_number)
            .await
            .map_err(internal)?;
        let tally = repo::tally(&mut tx, schedule, v.visit_date)
            .await
            .map_err(internal)?;
        Ok(WsReply::ok(json!({
            "nomorantrean": v.queue_code,
            "namapoli": v.unit_name,
            "namadokter": v.practitioner_name.unwrap_or_default(),
            "sisaantrean": ahead,
            "antreanpanggil": tally.called.unwrap_or_else(|| "-".into()),
            "waktutunggu": ahead * MINUTES_PER_PATIENT * 60,
            "keterangan": ""
        })))
    }
    .await;
    match r {
        Ok(x) | Err(x) => x,
    }
}

/// `batalantrean`: the patient cancels a booking that is still waiting.
pub async fn ws_cancel(app: &App, facility: Uuid, req: &JknBookingRequest) -> WsReply {
    let r: Result<WsReply, WsReply> = async {
        let mut tx = app.facility_tx(facility).await.map_err(internal)?;
        let (row, v) = booked(&mut tx, facility, &req.kodebooking).await?;
        let status = VisitStatus::parse(&v.status).unwrap_or(VisitStatus::Waiting);
        if row.status == "cancelled" || status == VisitStatus::Cancelled {
            return Err(WsReply::refuse("Antrean sudah dibatalkan"));
        }
        if status.check_move(VisitStatus::Cancelled).is_err() || row.last_task >= task::DOCTOR_START
        {
            return Err(WsReply::refuse(
                "Pasien sudah dilayani, antrean tidak dapat dibatalkan",
            ));
        }
        let reason = req
            .keterangan
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Dibatalkan dari Mobile JKN");
        visits::set_status(
            &mut tx,
            facility,
            v.id,
            status.as_str(),
            VisitStatus::Cancelled.as_str(),
            Some(reason),
        )
        .await
        .map_err(internal)?;
        // BPJS cancelled it, so nothing is sent back.
        repo::mark(&mut tx, facility, v.id, "cancelled", None, None)
            .await
            .map_err(internal)?;
        let mut r = queue_audit("jkn.queue.cancel", facility, v.id);
        r.reason = Some(reason.to_owned());
        rosela_db::repo::audit::append(&mut tx, &r)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(WsReply::done())
    }
    .await;
    match r {
        Ok(x) | Err(x) => x,
    }
}

/// `checkin`: the patient arrived for a booking of today.
pub async fn ws_checkin(app: &App, facility: Uuid, req: &JknBookingRequest) -> WsReply {
    let r: Result<WsReply, WsReply> = async {
        let mut tx = app.facility_tx(facility).await.map_err(internal)?;
        let (row, v) = booked(&mut tx, facility, &req.kodebooking).await?;
        if row.status == "cancelled" || v.status == VisitStatus::Cancelled.as_str() {
            return Err(WsReply::refuse("Antrean sudah dibatalkan"));
        }
        let (today, _) = core::facility_today(&mut tx, facility)
            .await
            .map_err(internal)?;
        if v.visit_date != today {
            return Err(WsReply::refuse("Check-in hanya pada tanggal periksa"));
        }
        let r = queue_audit("jkn.queue.checkin", facility, v.id);
        rosela_db::repo::audit::append(&mut tx, &r)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(WsReply::done())
    }
    .await;
    match r {
        Ok(x) | Err(x) => x,
    }
}
