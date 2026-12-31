// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bed availability for BPJS Kesehatan (Aplicares) and for public displays.
//!
//! Each room is registered at BPJS with its class code, its capacity and
//! the beds free now (`bed/create`), and updated (`bed/update`) whenever a
//! bed of the room changes: an admission, a move, a discharge, cleaning
//! done or a bed taken out of use. A room out of use is deleted there
//! (`bed/delete`). Changes go through the outbox, so a bed board never
//! waits on BPJS; the worker always sends the counts as they are when it
//! runs, so several changes in a row need only one request.

use super::{audit_for, secrets, validate};
use crate::dto::{
    AplicaresClass, AplicaresRoom, AplicaresSettings, AplicaresSettingsInput, AplicaresStatus,
    BedAvailability, DeviceSelf,
};
use crate::state::Tx;
use crate::usecase::outbox::Outcome;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::aplicares::{self as repo, RoomState, Sent};
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::{CareClass, RoomSex};
use rosela_domain::permission::codes;
use rosela_integrations::bpjs::{self as client, BpjsConfig, Client, Service};
use serde_json::{Value, json};
use uuid::Uuid;

/// Outbox kind of a room whose availability changed.
pub const KIND: &str = "bpjs.aplicares";

fn code_of(codes: &[(String, String)], class: CareClass) -> String {
    codes.iter().find(|(c, _)| c == class.as_str()).map_or_else(
        || class.aplicares_code().to_owned(),
        |(_, code)| code.clone(),
    )
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<AplicaresSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility).await?;
    let set = repo::class_codes(&mut tx, facility).await?;
    Ok(AplicaresSettings {
        available: s.is_some(),
        enabled: s.as_ref().is_some_and(|s| s.enabled),
        aplicares_url: s.as_ref().and_then(|s| s.url.clone()),
        has_user_key: s.as_ref().is_some_and(|s| s.user_key.is_some()),
        classes: CareClass::ALL
            .iter()
            .map(|c| AplicaresClass {
                care_class: *c,
                code: code_of(&set, *c),
                default_code: c.aplicares_code().to_owned(),
            })
            .collect(),
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &AplicaresSettingsInput,
) -> AppResult<AplicaresSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let url = validate::optional("aplicares_url", input.aplicares_url.as_deref(), 300)?;
    if let Some(u) = &url {
        client::check_url(u).map_err(|_| AppError::invalid("aplicares_url", "bpjs.url_invalid"))?;
    }
    if input.enabled && url.is_none() {
        return Err(AppError::invalid(
            "aplicares_url",
            "aplicares.settings_incomplete",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_setting(&mut tx, facility)
        .await?
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    let user_key = match validate::optional("user_key", input.user_key.as_deref(), 500)? {
        Some(k) => Some(app.cipher.encrypt(
            k.as_bytes(),
            &secrets::bpjs_aad(facility, "aplicares_user_key"),
        )),
        None => old.user_key.clone(),
    };
    repo::save_setting(
        &mut tx,
        facility,
        input.enabled,
        url.as_deref(),
        user_key.as_deref(),
    )
    .await?;
    for c in &input.classes {
        let code = validate::optional("code", c.code.as_deref(), 10)?.map(|s| s.to_uppercase());
        if code
            .as_deref()
            .is_some_and(|s| !s.chars().all(|ch| ch.is_ascii_alphanumeric()))
        {
            return Err(AppError::invalid("code", "aplicares.class_code_invalid"));
        }
        let code = code.filter(|s| s != c.care_class.aplicares_code());
        repo::set_class_code(&mut tx, facility, c.care_class.as_str(), code.as_deref()).await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.bpjs.aplicares",
        "facility",
        facility,
    );
    r.details = json!({
        "enabled": input.enabled,
        "user_key_changed": secrets::given(input.user_key.as_deref()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    // Turning it on sends every room.
    if input.enabled && !old.enabled {
        queue_all(&mut tx, facility).await?;
    }
    tx.commit().await?;
    settings(app, p, facility).await
}

fn status(s: Option<&str>) -> Option<AplicaresStatus> {
    Some(match s? {
        "pending" => AplicaresStatus::Pending,
        "sent" => AplicaresStatus::Sent,
        "failed" => AplicaresStatus::Failed,
        "deleted" => AplicaresStatus::Deleted,
        _ => return None,
    })
}

/// Every room with what BPJS was last told.
pub async fn rooms(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<AplicaresRoom>> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let set = repo::class_codes(&mut tx, facility).await?;
    Ok(repo::rooms(&mut tx, facility)
        .await?
        .into_iter()
        .map(|r| {
            let class = CareClass::parse(&r.care_class).unwrap_or(CareClass::Class3);
            AplicaresRoom {
                room_id: r.room_id,
                code: r.code,
                name: r.name,
                unit_name: r.unit_name,
                care_class: class,
                class_code: code_of(&set, class),
                is_active: r.is_active,
                capacity: r.capacity,
                available: r.available,
                status: status(r.status.as_deref()),
                sent_capacity: r.sent_capacity,
                sent_available: r.sent_available,
                sent_at: r.sent_at,
                last_error: r.last_error,
            }
        })
        .collect())
}

async fn queue_all(tx: &mut Tx, facility: Uuid) -> AppResult<usize> {
    let rooms = repo::rooms(tx, facility).await?;
    let mut n = 0;
    for r in rooms {
        if r.is_active || r.registered == Some(true) {
            queue(tx, facility, r.room_id).await?;
            n += 1;
        }
    }
    Ok(n)
}

async fn queue(tx: &mut Tx, facility: Uuid, room_id: Uuid) -> AppResult<()> {
    repo::mark_pending(tx, facility, room_id).await?;
    crate::usecase::outbox::enqueue(tx, Some(facility), KIND, &json!({ "room_id": room_id }))
        .await?;
    Ok(())
}

/// Sends every room again, for example after the class codes changed.
pub async fn send_all(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<AplicaresRoom>> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::is_enabled(&mut tx, facility).await? {
        return Err(AppError::Conflict("aplicares.disabled"));
    }
    let n = queue_all(&mut tx, facility).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.aplicares.send_all",
        "facility",
        facility,
    );
    r.details = json!({ "rooms": n });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    rooms(app, p, facility).await
}

/// A bed of the room changed; BPJS and SIRS Online hear about it when they
/// are on.
pub(crate) async fn room_changed(tx: &mut Tx, facility: Uuid, room_id: Uuid) -> AppResult<()> {
    if repo::is_enabled(tx, facility).await? {
        queue(tx, facility, room_id).await?;
    }
    super::kemkes::room_changed(tx, facility, room_id).await
}

async fn connect(app: &App, facility: Uuid) -> AppResult<(Client, String)> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility)
        .await?
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    drop(tx);
    let url = s
        .url
        .clone()
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    let user_key = match &s.user_key {
        Some(k) => secrets::open_bpjs(app, facility, "aplicares_user_key", k)?,
        None => secrets::open_bpjs(app, facility, "user_key", &s.vclaim_user_key)?,
    };
    let c = Client::new(
        Service::Aplicares,
        &BpjsConfig {
            base_url: url,
            cons_id: s.cons_id.clone(),
            secret: secrets::open_bpjs(app, facility, "secret", &s.secret)?,
            user_key,
        },
    )
    .map_err(|_| AppError::Conflict("bpjs.not_configured"))?;
    Ok((c, s.ppk_code))
}

/// The body BPJS expects for a room: capacity and free beds, the free
/// ones split by the sex the room takes.
pub fn room_body(r: &RoomState, class_code: &str) -> Value {
    let free = r.available.to_string();
    let (male, female, mixed) = match RoomSex::parse(&r.sex).unwrap_or(RoomSex::Mixed) {
        RoomSex::Male => (free.as_str(), "0", "0"),
        RoomSex::Female => ("0", free.as_str(), "0"),
        RoomSex::Mixed => ("0", "0", free.as_str()),
    };
    json!({
        "kodekelas": class_code,
        "koderuang": r.code,
        "namaruang": format!("{} {}", r.unit_name, r.name),
        "kapasitas": r.capacity.to_string(),
        "tersedia": free,
        "tersediapria": male,
        "tersediawanita": female,
        "tersediapriawanita": mixed
    })
}

/// One room on its way to the bed service.
struct Push<'a> {
    client: &'a Client,
    ppk: &'a str,
    room: &'a repo::RoomState,
    code: &'a str,
    /// BPJS has an entry for the room.
    registered: bool,
}

impl Push<'_> {
    async fn post(&self, action: &str, body: &Value) -> Result<(), client::Error> {
        let path = format!("rest/bed/{action}/{}", self.ppk);
        self.client.post(&path, body).await.map(|_| ())
    }

    /// Takes out the entry of the room under a class code.
    async fn delete(&self, class_code: &str) -> Result<(), client::Error> {
        let body = json!({ "kodekelas": class_code, "koderuang": self.room.code });
        self.post("delete", &body).await
    }

    /// Creates or updates the entry of the room.
    async fn save(&self) -> Result<(), client::Error> {
        let old = self.room.class_code.as_deref();
        let moved_from = old.filter(|o| self.registered && *o != self.code);
        // A class that changed is a different entry at BPJS: take the old
        // one out first.
        if let Some(old) = moved_from
            && let Err(e) = self.delete(old).await
            && e.is_retryable()
        {
            return Err(e);
        }
        let body = room_body(self.room, self.code);
        if self.registered && moved_from.is_none() {
            return self.post("update", &body).await;
        }
        match self.post("create", &body).await {
            // Already there (registered by hand or before a restore).
            Err(client::Error::Refused { .. }) => self.post("update", &body).await,
            other => other,
        }
    }
}

/// Sends one room to BPJS as it is now. A refusal is recorded on the room
/// and not retried; network trouble is.
pub async fn send(app: &App, facility: Uuid, payload: &Value) -> AppResult<Outcome> {
    let Some(room_id) = payload["room_id"]
        .as_str()
        .and_then(|v| v.parse::<Uuid>().ok())
    else {
        return Ok(Outcome::Done);
    };
    let mut tx = app.facility_tx(facility).await?;
    if !repo::is_enabled(&mut tx, facility).await? {
        return Ok(Outcome::Done);
    }
    let Some(r) = repo::room(&mut tx, facility, room_id).await? else {
        return Ok(Outcome::Done);
    };
    let set = repo::class_codes(&mut tx, facility).await?;
    drop(tx);
    let class = CareClass::parse(&r.care_class).unwrap_or(CareClass::Class3);
    let code = code_of(&set, class);
    let registered = r.registered == Some(true);
    let (c, ppk) = connect(app, facility).await?;
    let push = Push {
        client: &c,
        ppk: &ppk,
        room: &r,
        code: &code,
        registered,
    };
    let out_of_use = !r.is_active || r.capacity == 0;
    let gone = Sent {
        registered: false,
        class_code: None,
        status: "deleted",
        capacity: Some(0),
        available: Some(0),
        error: None,
    };
    let result = match (out_of_use, registered) {
        // Never sent, and now out of use: nothing to take out at BPJS.
        (true, false) => Ok(()),
        (true, true) => push.delete(r.class_code.as_deref().unwrap_or(&code)).await,
        (false, _) => push.save().await,
    };
    let message;
    let sent = match result {
        Ok(()) if out_of_use => gone,
        Ok(()) => Sent {
            registered: true,
            class_code: Some(&code),
            status: "sent",
            capacity: i32::try_from(r.capacity).ok(),
            available: i32::try_from(r.available).ok(),
            error: None,
        },
        Err(e) if e.is_retryable() => return Ok(Outcome::Retry(e.to_string())),
        Err(e) => {
            message = match e {
                client::Error::Refused { message, .. } => message,
                other => other.to_string(),
            };
            Sent {
                registered,
                class_code: r.class_code.as_deref(),
                status: "failed",
                capacity: None,
                available: None,
                error: Some(&message),
            }
        }
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::record(&mut tx, facility, room_id, &sent).await?;
    tx.commit().await?;
    Ok(Outcome::Done)
}

fn availability_dto(rows: Vec<repo::ClassCount>) -> Vec<BedAvailability> {
    rows.into_iter()
        .filter_map(|r| {
            Some(BedAvailability {
                care_class: CareClass::parse(&r.care_class)?,
                capacity: r.capacity,
                available: r.available,
                occupied: r.occupied,
            })
        })
        .collect()
}

/// Beds per care class, for staff.
pub async fn availability(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<BedAvailability>> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(availability_dto(
        repo::class_counts(&mut tx, facility).await?,
    ))
}

/// Beds per care class, for a paired queue display in the lobby. Counts
/// only, never who lies where.
pub async fn display(app: &App, d: &DeviceSelf) -> AppResult<Vec<BedAvailability>> {
    crate::usecase::queue::require_display(d)?;
    let mut tx = app.facility_tx(d.facility_id).await?;
    Ok(availability_dto(
        repo::class_counts(&mut tx, d.facility_id).await?,
    ))
}
