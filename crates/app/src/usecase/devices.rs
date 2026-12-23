// SPDX-License-Identifier: AGPL-3.0-or-later
//! Kiosk and queue display devices. An admin adds a device and gets a
//! one-time pairing code; the device exchanges it for its own token. A
//! device token reaches only device endpoints of its facility, never a
//! person's data or actions.

use super::{audit, validate};
use crate::dto::{Device, DeviceKind, DevicePaired, DevicePairing, DeviceSelf, NewDevice};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_auth::token;
use rosela_db::repo::{core, iam};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const PAIRING_MINUTES: i64 = 15;
/// No 0/O or 1/I/L, so a code read off a screen is typed right.
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const PAIR_LIMIT_PER_IP: u64 = 10;
const PAIR_WINDOW_SECS: i64 = 15 * 60;

fn pairing_code() -> String {
    use rand::Rng;
    let mut rng = rand::rng();
    (0..8)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect()
}

/// Codes are compared without spaces, dashes or case.
fn normalise(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn dto(d: iam::DeviceRow) -> Device {
    let status = if d.revoked_at.is_some() {
        "revoked"
    } else if d.paired_at.is_some() {
        "paired"
    } else {
        "waiting"
    };
    Device {
        id: d.id,
        name: d.name,
        kind: DeviceKind::parse(&d.kind).unwrap_or(DeviceKind::Kiosk),
        status: status.into(),
        pairing_expires_at: d.pairing_expires_at,
        paired_at: d.paired_at,
        last_seen_at: d.last_seen_at,
        created_at: d.created_at,
    }
}

pub async fn list(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Device>> {
    p.require(FacilityId(facility), codes::DEVICE_MANAGE)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(iam::list_devices(&mut conn, facility)
        .await?
        .into_iter()
        .map(dto)
        .collect())
}

async fn find(c: &mut rosela_db::PgConnection, facility: Uuid, id: Uuid) -> AppResult<Device> {
    iam::list_devices(c, facility)
        .await?
        .into_iter()
        .find(|d| d.id == id)
        .map(dto)
        .ok_or(AppError::NotFound("iam.device_not_found"))
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewDevice,
) -> AppResult<DevicePairing> {
    p.require(FacilityId(facility), codes::DEVICE_MANAGE)?;
    let name = validate::required("name", &input.name, 100)?;
    let code = pairing_code();
    let expires_at = OffsetDateTime::now_utc() + Duration::minutes(PAIRING_MINUTES);
    let id = Uuid::now_v7();
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    iam::insert_device(
        &mut tx,
        id,
        facility,
        &name,
        input.kind.as_str(),
        &token::digest(&code),
        expires_at,
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.device.create",
        "device",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "name": name, "kind": input.kind.as_str() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let device = find(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(DevicePairing {
        device,
        pairing_code: code,
        expires_at,
    })
}

/// A new code for a device that was not paired in time or must be paired
/// again (a replaced screen). The old token stops working.
pub async fn renew(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<DevicePairing> {
    p.require(FacilityId(facility), codes::DEVICE_MANAGE)?;
    let code = pairing_code();
    let expires_at = OffsetDateTime::now_utc() + Duration::minutes(PAIRING_MINUTES);
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    if !iam::renew_pairing(&mut tx, facility, id, &token::digest(&code), expires_at).await? {
        return Err(AppError::NotFound("iam.device_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.device.renew",
        "device",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let device = find(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(DevicePairing {
        device,
        pairing_code: code,
        expires_at,
    })
}

pub async fn revoke(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::DEVICE_MANAGE)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    if !iam::revoke_device(&mut tx, facility, id).await? {
        return Err(AppError::NotFound("iam.device_not_found"));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.device.revoke",
        "device",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

async fn device_self(c: &mut rosela_db::PgConnection, d: iam::DeviceRow) -> AppResult<DeviceSelf> {
    let facility = core::get_facility(c, d.facility_id)
        .await?
        .filter(|f| f.is_active)
        .ok_or(AppError::Unauthenticated("device.invalid"))?;
    Ok(DeviceSelf {
        id: d.id,
        name: d.name,
        kind: DeviceKind::parse(&d.kind).unwrap_or(DeviceKind::Kiosk),
        facility_id: facility.id,
        facility_name: facility.name,
    })
}

/// Called by the device itself, without a signed-in person.
pub async fn pair(app: &App, meta: &RequestMeta, code: &str) -> AppResult<DevicePaired> {
    let key = format!("pair:ip:{}", meta.ip.as_deref().unwrap_or("unknown"));
    if !app
        .limiter
        .hit(&key, PAIR_LIMIT_PER_IP, PAIR_WINDOW_SECS)
        .await?
    {
        return Err(AppError::RateLimited);
    }
    let device_token = token::random_token(32);
    let mut tx = app.system_tx().await?;
    let Some(device) = iam::pair_device(
        &mut tx,
        &token::digest(&normalise(code)),
        &token::digest(&device_token),
    )
    .await?
    else {
        return Err(AppError::invalid(
            "pairing_code",
            "device.pairing_code_invalid",
        ));
    };
    let mut r = audit(
        meta,
        None,
        Some(device.facility_id),
        "iam.device.pair",
        "device",
    );
    r.resource_id = Some(device.id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let me = device_self(&mut tx, device).await?;
    tx.commit().await?;
    Ok(DevicePaired {
        device_token,
        device: me,
    })
}

/// The device behind a device token.
pub async fn authenticate(app: &App, device_token: &str) -> AppResult<DeviceSelf> {
    let mut tx = app.system_tx().await?;
    let device = iam::device_by_token(&mut tx, &token::digest(device_token))
        .await?
        .ok_or(AppError::Unauthenticated("device.invalid"))?;
    let me = device_self(&mut tx, device).await?;
    tx.commit().await?;
    Ok(me)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_codes_avoid_look_alike_characters() {
        for _ in 0..200 {
            let code = pairing_code();
            assert_eq!(code.len(), 8);
            assert!(!code.contains(['0', 'O', '1', 'I', 'L']));
        }
        assert_eq!(normalise("ab3d-ef7h"), "AB3DEF7H");
    }
}
