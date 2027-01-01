// SPDX-License-Identifier: AGPL-3.0-or-later
//! Visits of JKN patients at a primary care facility, sent to PCare.
//!
//! The desk registers the visit there and gets a queue number. After the
//! examination the doctor's record is sent: complaint, vital signs,
//! diagnoses, plan, and a referral if there is one; then every medicine
//! handed over and every procedure. Sending again corrects what is there.
//! Field names follow the PCare catalogue; check them against the version
//! the facility receives.

use super::bpjs::{text, upstream};
use super::{audit_for, bpjs_service, validate};
use crate::dto::{
    PcareItem, PcareRegistration, PcareRegistrationInput, PcareVisit, SepDeleteInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::emr::{self, NoteRow, VitalSignRow};
use rosela_db::repo::pcare::{self as repo, PcareItemRow, PcareVisitRow};
use rosela_db::repo::{bpjs as settings, core, visit as visits};
use rosela_domain::bpjs::{BpjsService, check_card};
use rosela_domain::emr::Prognosis;
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::{
    Examination, MappedKind, PcareItemState, PcareReferral, PrimaryCare, pcare_day, prognosis_code,
    signa,
};
use rosela_domain::permission::codes;
use rosela_domain::visit::VisitStatus;
use rosela_integrations::bpjs::Client;
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};
use std::collections::HashSet;
use time::OffsetDateTime;
use uuid::Uuid;

/// What PCare answers when it created something: `field` and `message`,
/// sometimes in a list.
pub(crate) fn created(answer: &Value, field: &str) -> Option<String> {
    match answer {
        Value::Array(a) => a.iter().find_map(|x| created(x, field)),
        Value::Object(o) if o.get("field").and_then(Value::as_str) == Some(field) => {
            text(&answer["message"])
        }
        _ => None,
    }
}

async fn in_use(tx: &mut Tx, facility: Uuid) -> AppResult<bool> {
    Ok(settings::services(tx, facility)
        .await?
        .iter()
        .any(|s| s.enabled && s.service == BpjsService::Pcare.as_str()))
}

/// The last signed note of the visit that says something about the patient.
async fn last_note(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    viewer: Uuid,
) -> AppResult<Option<NoteRow>> {
    Ok(emr::notes_of_visit(tx, facility, visit_id, viewer)
        .await?
        .into_iter()
        .rfind(|n| n.status == "signed" && n.replaced_by.is_none()))
}

async fn state_in(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    viewer: Uuid,
) -> AppResult<PcareVisit> {
    let row = repo::visit(tx, facility, visit_id).await?;
    let items = repo::items(tx, facility, visit_id)
        .await?
        .into_iter()
        .filter_map(|i| {
            Some(PcareItem {
                kind: MappedKind::parse(&i.kind)?,
                name: i.name,
                state: PcareItemState::parse(&i.state)?,
                message: i.message,
            })
        })
        .collect();
    let suggested_prognosis = last_note(tx, facility, visit_id, viewer)
        .await?
        .and_then(|n| n.prognosis)
        .and_then(|p| Prognosis::parse(&p))
        .map(|p| prognosis_code(p).to_owned());
    let examination = row
        .as_ref()
        .and_then(|r| r.content.clone())
        .map(serde_json::from_value)
        .transpose()
        .map_err(|e| AppError::Internal(anyhow::Error::new(e).context("a visit at PCare")))?;
    Ok(PcareVisit {
        available: in_use(tx, facility).await?,
        visit_number: row.as_ref().and_then(|r| r.visit_number.clone()),
        sent_at: row.as_ref().and_then(|r| r.sent_at),
        registration: row.map(|r| PcareRegistration {
            card_number: r.card_number,
            registered_on: r.registered_on,
            poli_code: r.poli_code,
            care: PrimaryCare::parse(&r.care).unwrap_or(PrimaryCare::Outpatient),
            sick: r.sick,
            queue_number: r.queue_number,
        }),
        examination,
        items,
        suggested_prognosis,
    })
}

pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<PcareVisit> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    state_in(&mut tx, facility, visit_id, p.user_id.0).await
}

fn whole(n: Option<i16>) -> i16 {
    n.unwrap_or_default()
}

/// The vital signs PCare asks for with a registration and an examination.
fn vitals_json(v: Option<&VitalSignRow>, waist_cm: Option<i16>) -> Value {
    json!({
        "sistole": whole(v.and_then(|v| v.systolic)),
        "diastole": whole(v.and_then(|v| v.diastolic)),
        "beratBadan": v.and_then(|v| v.weight).and_then(|x| x.to_f64()).unwrap_or_default(),
        "tinggiBadan": v.and_then(|v| v.height).and_then(|x| x.to_f64()).unwrap_or_default(),
        "respRate": whole(v.and_then(|v| v.respiratory_rate)),
        "heartRate": whole(v.and_then(|v| v.pulse)),
        "lingkarPerut": whole(waist_cm),
    })
}

fn merged(mut base: Value, more: Value) -> Value {
    if let (Value::Object(b), Value::Object(m)) = (&mut base, more) {
        b.extend(m);
    }
    base
}

/// The newest entry; it replaces those before it.
async fn vitals_of(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Option<VitalSignRow>> {
    Ok(emr::vitals_of_visit(tx, facility, visit_id)
        .await?
        .into_iter()
        .next())
}

/// Registers the visit at PCare.
pub async fn register(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &PcareRegistrationInput,
) -> AppResult<PcareVisit> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let card = check_card(&input.card_number)?;
    let complaint = validate::optional("complaint", input.complaint.as_deref(), 1000)?;
    if input.waist_cm.is_some_and(|w| !(10..=300).contains(&w)) {
        return Err(AppError::invalid("waist_cm", "emr.vital_out_of_range"));
    }
    let (visit, poli, vitals) = {
        let mut tx = app.facility_tx(facility).await?;
        let v = visits::get(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        if VisitStatus::parse(&v.status) == Some(VisitStatus::Cancelled) {
            return Err(AppError::Conflict("visit.closed"));
        }
        if repo::visit(&mut tx, facility, visit_id).await?.is_some() {
            return Err(AppError::Conflict("bpjs.pcare_registered"));
        }
        let poli = repo::code_of(&mut tx, facility, "pcare", "polyclinic", v.unit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.poli_unmapped"))?;
        let vitals = vitals_of(&mut tx, facility, visit_id).await?;
        (v, poli, vitals)
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    let participant = client
        .get(&format!("peserta/{card}"))
        .await
        .map_err(upstream)?;
    if participant["aktif"].as_bool() == Some(false) {
        return Err(AppError::Refused {
            code: "bpjs.participant_inactive",
            message: text(&participant["ketAktif"]).unwrap_or_default(),
        });
    }
    let provider = text(&participant["kdProviderPst"]["kdProvider"])
        .ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let body = merged(
        vitals_json(vitals.as_ref(), input.waist_cm),
        json!({
            "kdProviderPeserta": provider,
            "tglDaftar": pcare_day(visit.visit_date),
            "noKartu": card,
            "kdPoli": poli,
            "keluhan": complaint,
            "kunjSakit": input.sick,
            "rujukBalik": 0,
            "kdTkp": input.care.pcare_code(),
        }),
    );
    let answer = client.post("pendaftaran", &body).await.map_err(upstream)?;
    let queue_number =
        created(&answer, "noUrut").ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let row = PcareVisitRow {
        visit_id,
        card_number: card,
        registered_on: visit.visit_date,
        poli_code: poli,
        care: input.care.as_str().into(),
        sick: input.sick,
        complaint,
        waist_cm: input.waist_cm,
        queue_number,
        visit_number: None,
        content: None,
        sent_at: None,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_visit(&mut tx, facility, &row, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "bpjs.pcare.register", "visit", visit_id);
    r.details = json!({ "queue_number": row.queue_number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let state = state_in(&mut tx, facility, visit_id, p.user_id.0).await?;
    tx.commit().await?;
    Ok(state)
}

fn checked_referral(r: &PcareReferral) -> AppResult<PcareReferral> {
    let code = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 20);
    let out = PcareReferral {
        planned_date: r.planned_date,
        provider_code: validate::required("provider_code", &r.provider_code, 20)?,
        provider_name: validate::required("provider_name", &r.provider_name, 200)?,
        subspecialty_code: code("subspecialty_code", &r.subspecialty_code)?,
        facility_type_code: code("facility_type_code", &r.facility_type_code)?,
        special_code: code("special_code", &r.special_code)?,
        note: validate::optional("note", r.note.as_deref(), 500)?,
        reason: r.reason,
        reason_note: validate::optional("reason_note", r.reason_note.as_deref(), 500)?,
    };
    if out.special_code.is_none() && out.subspecialty_code.is_none() {
        return Err(AppError::invalid("subspecialty_code", "common.required"));
    }
    Ok(out)
}

fn checked(e: &Examination) -> AppResult<Examination> {
    let code = |field, v: &str| validate::required(field, v, 10);
    Ok(Examination {
        consciousness_code: code("consciousness_code", &e.consciousness_code)?,
        discharge_code: code("discharge_code", &e.discharge_code)?,
        prognosis_code: code("prognosis_code", &e.prognosis_code)?,
        food_allergy_code: code("food_allergy_code", &e.food_allergy_code)?,
        air_allergy_code: code("air_allergy_code", &e.air_allergy_code)?,
        drug_allergy_code: code("drug_allergy_code", &e.drug_allergy_code)?,
        other_therapy: validate::optional("other_therapy", e.other_therapy.as_deref(), 1000)?,
        supplies: validate::optional("supplies", e.supplies.as_deref(), 1000)?,
        internal_poli_code: validate::optional(
            "internal_poli_code",
            e.internal_poli_code.as_deref(),
            10,
        )?,
        referral: e.referral.as_ref().map(checked_referral).transpose()?,
    })
}

fn referral_json(r: &PcareReferral) -> Value {
    json!({
        "tglEstRujuk": pcare_day(r.planned_date),
        "kdppk": r.provider_code,
        "subSpesialis": r.special_code.is_none().then(|| json!({
            "kdSubSpesialis1": r.subspecialty_code,
            "kdSarana": r.facility_type_code,
        })),
        "khusus": r.special_code.as_ref().map(|k| json!({
            "kdKhusus": k,
            "kdSubSpesialis": r.subspecialty_code,
            "catatan": r.note,
        })),
    })
}

/// Sends the examination, or corrects the one sent before; then its
/// medicines and procedures.
pub async fn send(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &Examination,
) -> AppResult<PcareVisit> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let e = checked(input)?;
    let (row, body) = {
        let mut tx = app.facility_tx(facility).await?;
        let v = visits::get(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        let row = repo::visit(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.pcare_not_registered"))?;
        let doctor = v
            .practitioner_id
            .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
        let doctor = repo::code_of(&mut tx, facility, "pcare", "doctor", doctor)
            .await?
            .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
        let diagnoses: Vec<String> = emr::diagnoses_of_visit(&mut tx, facility, visit_id)
            .await?
            .into_iter()
            .filter(|d| d.removed_at.is_none())
            .map(|d| d.code)
            .collect();
        if diagnoses.is_empty() {
            return Err(AppError::Conflict("emr.primary_diagnosis_required"));
        }
        let vitals = vitals_of(&mut tx, facility, visit_id).await?;
        let note = last_note(&mut tx, facility, visit_id, p.user_id.0).await?;
        let medicines: Vec<String> = repo::handed_over(&mut tx, facility, visit_id, "pcare")
            .await?
            .into_iter()
            .map(|h| format!("{} {}", h.drug_name, h.frequency))
            .collect();
        let left = core::facility_date(
            &mut tx,
            facility,
            v.finished_at.unwrap_or_else(OffsetDateTime::now_utc),
        )
        .await?;
        let complaint = row
            .complaint
            .clone()
            .or_else(|| note.as_ref().and_then(|n| n.subjective.clone()));
        let reason = e.referral.as_ref().map(|r| r.reason);
        let body = merged(
            vitals_json(vitals.as_ref(), row.waist_cm),
            json!({
                "noKunjungan": row.visit_number,
                "noKartu": row.card_number,
                "tglDaftar": pcare_day(row.registered_on),
                "kdPoli": row.poli_code,
                "keluhan": complaint.unwrap_or_else(|| "-".into()),
                "kdSadar": e.consciousness_code,
                "kdStatusPulang": e.discharge_code,
                "tglPulang": pcare_day(left.max(row.registered_on)),
                "kdDokter": doctor,
                "kdDiag1": diagnoses.first(),
                "kdDiag2": diagnoses.get(1),
                "kdDiag3": diagnoses.get(2),
                "kdPoliRujukInternal": e.internal_poli_code,
                "rujukLanjut": e.referral.as_ref().map(referral_json),
                "kdTacc": reason.map_or(-1, |r| r.pcare_code()),
                "alasanTacc": e.referral.as_ref().and_then(|r| r.reason_note.clone()),
                "anamnesa": note.as_ref().and_then(|n| n.subjective.clone())
                    .unwrap_or_else(|| "-".into()),
                "alergiMakan": e.food_allergy_code,
                "alergiUdara": e.air_allergy_code,
                "alergiObat": e.drug_allergy_code,
                "kdPrognosa": e.prognosis_code,
                "terapiObat": if medicines.is_empty() { "-".into() } else { medicines.join(", ") },
                "terapiNonObat": e.other_therapy.clone()
                    .or_else(|| note.and_then(|n| n.plan)).unwrap_or_else(|| "-".into()),
                "bmhp": e.supplies.clone().unwrap_or_else(|| "-".into()),
                "suhu": vitals.and_then(|v| v.temperature).map(|t| t.to_string())
                    .unwrap_or_else(|| "0".into()),
            }),
        );
        (row, body)
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    let number = match &row.visit_number {
        Some(n) => {
            client.put("kunjungan/V1", &body).await.map_err(upstream)?;
            n.clone()
        }
        None => {
            let answer = client.post("kunjungan/V1", &body).await.map_err(upstream)?;
            created(&answer, "noKunjungan").ok_or(AppError::Conflict("bpjs.answer_invalid"))?
        }
    };
    let content = serde_json::to_value(&e)
        .map_err(|e| AppError::Internal(anyhow::Error::new(e).context("a visit at PCare")))?;
    let mut tx = app.facility_tx(facility).await?;
    repo::set_examination(&mut tx, facility, visit_id, &number, &content, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "bpjs.pcare.send", "visit", visit_id);
    r.details = json!({ "number": number, "again": row.visit_number.is_some() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;

    send_items(app, facility, visit_id, &client, &number).await?;
    let mut tx = app.facility_tx(facility).await?;
    state_in(&mut tx, facility, visit_id, p.user_id.0).await
}

struct Wanted {
    kind: MappedKind,
    source_id: Uuid,
    name: String,
    /// `None` when there is no code to send it with.
    body: Option<Value>,
}

/// The medicines handed over and the procedures done, as PCare wants them.
async fn wanted(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    number: &str,
) -> AppResult<Vec<Wanted>> {
    let mut out = Vec::new();
    for h in repo::handed_over(tx, facility, visit_id, "pcare").await? {
        let (times, each) = signa(
            h.compound_dose.as_deref().unwrap_or(&h.dose),
            h.compound_frequency.as_deref().unwrap_or(&h.frequency),
        );
        out.push(Wanted {
            kind: MappedKind::Drug,
            source_id: h.id,
            body: Some(json!({
                "kdObatSK": 0,
                "noKunjungan": number,
                "racikan": h.compound.is_some(),
                "kdRacikan": h.compound.map(|n| format!("R.{n:02}")),
                // A medicine without a code is sent by its name.
                "obatDPHO": h.code.is_some(),
                "kdObat": h.code,
                "signa1": times,
                "signa2": each.to_f64(),
                "jmlObat": h.quantity.to_f64(),
                "jmlPermintaan": h.prescribed.to_f64(),
                "nmObatNonDPHO": h.code.is_none().then(|| h.drug_name.clone()),
            })),
            name: h.drug_name,
        });
    }
    for d in repo::procedures_done(tx, facility, visit_id).await? {
        out.push(Wanted {
            kind: MappedKind::Procedure,
            source_id: d.id,
            body: d.code.map(|code| {
                json!({
                    "kdTindakanSK": 0,
                    "noKunjungan": number,
                    "kdTindakan": code,
                    "biaya": d.amount.to_f64(),
                    "keterangan": d.note,
                    "hasil": 0,
                })
            }),
            name: d.name,
        });
    }
    Ok(out)
}

async fn remove_item(client: &Client, i: &PcareItemRow, number: &str) -> AppResult<()> {
    let Some(item) = &i.number else {
        return Ok(());
    };
    let what = if i.kind == MappedKind::Drug.as_str() {
        "obat"
    } else {
        "tindakan"
    };
    client
        .remove(&format!("{what}/{item}/kunjungan/{number}"))
        .await
        .map_err(upstream)?;
    Ok(())
}

/// Sends what PCare does not have yet, and deletes there what is no longer
/// here. One that is refused is kept with the reason and does not stop the
/// others; sending again tries it again.
async fn send_items(
    app: &App,
    facility: Uuid,
    visit_id: Uuid,
    client: &Client,
    number: &str,
) -> AppResult<()> {
    let (wanted, had) = {
        let mut tx = app.facility_tx(facility).await?;
        (
            wanted(&mut tx, facility, visit_id, number).await?,
            repo::items(&mut tx, facility, visit_id).await?,
        )
    };
    let sent: HashSet<Uuid> = had
        .iter()
        .filter(|i| i.number.is_some())
        .map(|i| i.source_id)
        .collect();
    let current: HashSet<Uuid> = wanted.iter().map(|w| w.source_id).collect();
    for i in had.iter().filter(|i| !current.contains(&i.source_id)) {
        remove_item(client, i, number).await?;
        let mut tx = app.facility_tx(facility).await?;
        repo::delete_item(&mut tx, facility, visit_id, &i.kind, i.source_id).await?;
        tx.commit().await?;
    }
    for w in wanted.iter().filter(|w| !sent.contains(&w.source_id)) {
        let (path, field) = match w.kind {
            MappedKind::Procedure => ("tindakan", "kdTindakanSK"),
            _ => ("obat/kunjungan", "kdObatSK"),
        };
        let (state, number, message) = match &w.body {
            None => (PcareItemState::Unmapped, None, None),
            Some(body) => match client.post(path, body).await.map_err(upstream) {
                Ok(answer) => match created(&answer, field) {
                    Some(n) => (PcareItemState::Sent, Some(n), None),
                    None => (PcareItemState::Refused, None, None),
                },
                Err(AppError::Refused { message, .. }) => {
                    (PcareItemState::Refused, None, Some(message))
                }
                // The gateway is gone: the rest waits for the next try.
                Err(e) => return Err(e),
            },
        };
        let row = PcareItemRow {
            kind: w.kind.as_str().into(),
            source_id: w.source_id,
            name: w.name.clone(),
            state: state.as_str().into(),
            number,
            message,
        };
        let mut tx = app.facility_tx(facility).await?;
        repo::save_item(&mut tx, facility, visit_id, &row).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Cancels the visit at PCare: the examination first, then the registration.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &SepDeleteInput,
) -> AppResult<PcareVisit> {
    p.require(FacilityId(facility), codes::PCARE_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let row = {
        let mut tx = app.facility_tx(facility).await?;
        repo::visit(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.pcare_not_registered"))?
    };
    let (client, _) = bpjs_service::connect(app, facility, BpjsService::Pcare).await?;
    if let Some(n) = &row.visit_number {
        client
            .remove(&format!("kunjungan/{n}"))
            .await
            .map_err(upstream)?;
        let mut tx = app.facility_tx(facility).await?;
        repo::clear_examination(&mut tx, facility, visit_id).await?;
        tx.commit().await?;
    }
    client
        .remove(&format!(
            "pendaftaran/peserta/{}/tglDaftar/{}/noUrut/{}/kdPoli/{}",
            row.card_number,
            pcare_day(row.registered_on),
            row.queue_number,
            row.poli_code
        ))
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_visit(&mut tx, facility, visit_id).await?;
    let mut r = audit_for(meta, p, facility, "bpjs.pcare.cancel", "visit", visit_id);
    r.reason = Some(reason);
    r.details = json!({ "queue_number": row.queue_number, "number": row.visit_number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let state = state_in(&mut tx, facility, visit_id, p.user_id.0).await?;
    tx.commit().await?;
    Ok(state)
}
