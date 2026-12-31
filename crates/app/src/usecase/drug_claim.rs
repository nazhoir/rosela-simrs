// SPDX-License-Identifier: AGPL-3.0-or-later
//! Apotek Online: medicines BPJS pays for besides the package of a visit.
//!
//! After the handover the pharmacy claims the prescription on the visit's
//! SEP and gets a number; then each medicine is sent with how many are
//! claimed and how many days they last. Field names follow the Apotek
//! Online catalogue; check them against the version the facility receives.

use super::bpjs::{text, upstream};
use super::{audit_for, bpjs_service, lookup, validate};
use crate::dto::{
    ClaimableMedicine, DrugClaim, DrugClaimEntry, DrugClaimInput, DrugClaimItem, PeriodQuery,
    PrescriptionClaim, SepDeleteInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::drug_claim::{self as repo, DrugClaimItemRow, DrugClaimRow};
use rosela_db::repo::pcare::HandedRow;
use rosela_db::repo::{bpjs, core, pcare};
use rosela_domain::bpjs::{BpjsService, SentState};
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::{DrugClaimKind, signa, supply_days};
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// How often a day and how much at once.
fn doses(h: &HandedRow) -> (i32, Decimal) {
    signa(
        h.compound_dose.as_deref().unwrap_or(&h.dose),
        h.compound_frequency.as_deref().unwrap_or(&h.frequency),
    )
}

fn a_day((times, each): (i32, Decimal)) -> Decimal {
    Decimal::from(times) * each
}

/// Whole units, as BPJS counts them.
fn units(h: &HandedRow) -> i32 {
    h.quantity.ceil().to_i32().unwrap_or(0)
}

async fn handed(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    prescription_id: Uuid,
) -> AppResult<Vec<HandedRow>> {
    Ok(
        pcare::handed_over(tx, facility, visit_id, BpjsService::Pharmacy.as_str())
            .await?
            .into_iter()
            .filter(|h| h.prescription_id == prescription_id)
            .collect(),
    )
}

async fn state_in(
    tx: &mut Tx,
    facility: Uuid,
    prescription_id: Uuid,
) -> AppResult<PrescriptionClaim> {
    let rx = repo::claimable(tx, facility, prescription_id)
        .await?
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    let in_use = bpjs::services(tx, facility)
        .await?
        .iter()
        .any(|s| s.enabled && s.service == BpjsService::Pharmacy.as_str());
    let sep = bpjs::active_sep(tx, facility, rx.visit_id).await?;
    let claim = repo::claim(tx, facility, prescription_id).await?;
    let items = repo::claim_items(tx, facility, prescription_id).await?;
    let medicines = handed(tx, facility, rx.visit_id, prescription_id)
        .await?
        .iter()
        .map(|h| {
            let daily = a_day(doses(h));
            ClaimableMedicine {
                id: h.id,
                name: h.drug_name.clone(),
                code: h.code.clone(),
                quantity: units(h),
                a_day: daily,
                chronic_quantity: DrugClaimKind::Chronic.claimed(units(h), daily),
            }
        })
        .collect();
    Ok(PrescriptionClaim {
        available: in_use && sep.is_some() && rx.dispensed_at.is_some(),
        claim: claim.and_then(|x| {
            Some(DrugClaim {
                kind: DrugClaimKind::parse(&x.kind)?,
                claim_number: x.claim_number,
                receipt_number: x.receipt_number,
                repeatable: x.repeatable,
                items: items
                    .into_iter()
                    .filter_map(|i| {
                        Some(DrugClaimItem {
                            state: SentState::parse(&i.state)?,
                            id: i.dispense_item_id,
                            name: i.name,
                            quantity: i.quantity,
                            days: i.days,
                            message: i.message,
                        })
                    })
                    .collect(),
            })
        }),
        medicines,
    })
}

pub async fn of_prescription(
    app: &App,
    p: &Principal,
    facility: Uuid,
    prescription_id: Uuid,
) -> AppResult<PrescriptionClaim> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    let mut tx = app.facility_tx(facility).await?;
    state_in(&mut tx, facility, prescription_id).await
}

/// A day and hour as Apotek Online writes them, in the facility's zone.
fn moment(day: Date) -> String {
    format!("{day} 00:00:00")
}

/// Claims the prescription, or sends again what BPJS does not have yet.
pub async fn send(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    prescription_id: Uuid,
    input: &DrugClaimInput,
) -> AppResult<PrescriptionClaim> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    let (medicines, rx, sep, had) = {
        let mut tx = app.facility_tx(facility).await?;
        let rx = repo::claimable(&mut tx, facility, prescription_id)
            .await?
            .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
        let sep = bpjs::active_sep(&mut tx, facility, rx.visit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.sep_not_found"))?;
        (
            handed(&mut tx, facility, rx.visit_id, prescription_id).await?,
            rx,
            sep,
            repo::claim(&mut tx, facility, prescription_id).await?,
        )
    };
    let Some(dispensed_at) = rx.dispensed_at else {
        return Err(AppError::Conflict("bpjs.claim_not_dispensed"));
    };
    let mut chosen = Vec::new();
    for i in &input.items {
        let h = medicines
            .iter()
            .find(|h| h.id == i.id)
            .ok_or(AppError::invalid("items", "pharmacy.items_mismatch"))?;
        if i.quantity < 1 || i.quantity > units(h) {
            return Err(AppError::invalid("items", "bpjs.claim_quantity_invalid"));
        }
        chosen.push((h, i.quantity));
    }
    if chosen.is_empty() {
        return Err(AppError::invalid("items", "common.required"));
    }

    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pharmacy).await?;
    let claim = match had {
        Some(c) => c,
        None => {
            let (receipt, today, prescribed_on, handed_on) = {
                let mut tx = app.facility_tx(facility).await?;
                (
                    repo::next_receipt(&mut tx, facility).await?,
                    core::facility_date(&mut tx, facility, OffsetDateTime::now_utc()).await?,
                    core::facility_date(&mut tx, facility, rx.prescribed_at).await?,
                    core::facility_date(&mut tx, facility, dispensed_at).await?,
                )
            };
            let body = json!({
                "TGLSJP": moment(today),
                "REFASALSJP": sep.number,
                "POLIRSP": sep.poli_code,
                "KDJNSOBAT": input.kind.pharmacy_code(),
                "NORESEP": receipt,
                "IDUSERSJP": p.username,
                "TGLRSP": moment(prescribed_on),
                "TGLPELRSP": moment(handed_on),
                "KdDokter": sep.dpjp_code,
                "iterasi": if input.repeatable { "1" } else { "0" },
            });
            let answer = client
                .post("sjpresep/v3/insert", &body)
                .await
                .map_err(upstream)?;
            let row = DrugClaimRow {
                prescription_id,
                visit_id: rx.visit_id,
                sep_number: sep.number,
                claim_number: text(&answer["noApotik"])
                    .ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
                receipt_number: receipt,
                kind: input.kind.as_str().into(),
                repeatable: input.repeatable,
                handed_on,
            };
            let mut tx = app.facility_tx(facility).await?;
            repo::insert_claim(&mut tx, facility, &row, p.user_id.0).await?;
            let mut r = audit_for(
                meta,
                p,
                facility,
                "bpjs.drug_claim.create",
                "prescription",
                prescription_id,
            );
            r.details = json!({ "number": row.claim_number, "kind": row.kind });
            rosela_db::repo::audit::append(&mut tx, &r).await?;
            tx.commit().await?;
            row
        }
    };

    let sent: Vec<Uuid> = {
        let mut tx = app.facility_tx(facility).await?;
        repo::claim_items(&mut tx, facility, prescription_id)
            .await?
            .into_iter()
            .filter(|i| i.state == SentState::Sent.as_str())
            .map(|i| i.dispense_item_id)
            .collect()
    };
    for (h, quantity) in chosen.into_iter().filter(|(h, _)| !sent.contains(&h.id)) {
        let days = supply_days(quantity, a_day(doses(h)));
        let (state, message) = match item_json(&claim, h, quantity, days) {
            None => (SentState::Unmapped, None),
            Some((path, body)) => match client.post(path, &body).await.map_err(upstream) {
                Ok(_) => (SentState::Sent, None),
                Err(AppError::Refused { message, .. }) => (SentState::Refused, Some(message)),
                // The gateway is gone: the rest waits for the next try.
                Err(e) => return Err(e),
            },
        };
        let row = DrugClaimItemRow {
            dispense_item_id: h.id,
            name: h.drug_name.clone(),
            quantity,
            days,
            state: state.as_str().into(),
            message,
        };
        let mut tx = app.facility_tx(facility).await?;
        repo::save_claim_item(&mut tx, facility, prescription_id, &row).await?;
        tx.commit().await?;
    }
    let mut tx = app.facility_tx(facility).await?;
    state_in(&mut tx, facility, prescription_id).await
}

/// Where a medicine goes and how; nothing without its code.
fn item_json(
    claim: &DrugClaimRow,
    h: &HandedRow,
    quantity: i32,
    days: i32,
) -> Option<(&'static str, Value)> {
    let (times, each) = doses(h);
    let mut body = json!({
        "NOSJP": claim.claim_number,
        "NORESEP": claim.receipt_number,
        "KDOBT": h.code.as_ref()?,
        "NMOBAT": h.code_name.as_ref().unwrap_or(&h.drug_name),
        "SIGNA1OBT": times.to_string(),
        "SIGNA2OBT": each.normalize().to_string(),
        "JMLOBT": quantity.to_string(),
        "JHO": days.to_string(),
        "CatKhsObt": h.instructions.clone().unwrap_or_else(|| "-".into()),
    });
    Some(match h.compound {
        Some(n) => {
            body["JNSROBT"] = json!(format!("R.{n:02}"));
            body["PERMINTAAN"] = json!(h.prescribed.normalize().to_string());
            ("obatracikan/v3/insert", body)
        }
        None => ("obatnonracikan/v3/insert", body),
    })
}

/// Deletes the claim at Apotek Online and here.
pub async fn delete(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    prescription_id: Uuid,
    input: &SepDeleteInput,
) -> AppResult<PrescriptionClaim> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let claim = {
        let mut tx = app.facility_tx(facility).await?;
        repo::claim(&mut tx, facility, prescription_id)
            .await?
            .ok_or(AppError::NotFound("bpjs.drug_claim_not_found"))?
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pharmacy).await?;
    client
        .delete(
            "hapusresep",
            &json!({
                "nosjp": claim.claim_number,
                "refasalsjp": claim.sep_number,
                "noresep": claim.receipt_number,
            }),
        )
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_claim(&mut tx, facility, prescription_id).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "bpjs.drug_claim.delete",
        "prescription",
        prescription_id,
    );
    r.details = json!({ "number": claim.claim_number });
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let state = state_in(&mut tx, facility, prescription_id).await?;
    tx.commit().await?;
    Ok(state)
}

/// Claims by the day of the handover.
pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: &PeriodQuery,
) -> AppResult<Vec<DrugClaimEntry>> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = lookup::period(
        &mut tx,
        facility,
        query.from,
        query.to,
        "stats.range_reversed",
    )
    .await?;
    Ok(repo::claims(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .filter_map(|r| {
            Some(DrugClaimEntry {
                kind: DrugClaimKind::parse(&r.kind)?,
                prescription_id: r.prescription_id,
                patient_name: r.patient_name,
                mrn: r.mrn,
                phone: r.phone,
                sep_number: r.sep_number,
                claim_number: r.claim_number,
                repeatable: r.repeatable,
                handed_on: r.handed_on,
                items: r.items,
                unsent: r.unsent,
                amount: r.amount,
                runs_out_on: r.runs_out_on,
                repeated: r.repeated,
            })
        })
        .collect())
}
