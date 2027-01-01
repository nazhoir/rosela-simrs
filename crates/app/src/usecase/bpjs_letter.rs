// SPDX-License-Identifier: AGPL-3.0-or-later
//! Letters BPJS issues for a visit besides the SEP and the control letter:
//! the order letter for admission (SPRI), an outgoing referral, a special
//! referral and the back-referral programme (PRB).
//!
//! Each is made at BPJS first and kept here with the number it got. Field
//! names follow the VClaim 2.0 catalogue; check them against the version
//! the facility receives.

use super::bpjs::{connect, text, upstream};
use super::{audit_for, validate};
use crate::dto::{
    AdmissionOrderInput, BackReferralInput, BpjsLetter, BpjsReferralInput, SepDeleteInput,
    SpecialReferralInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::bpjs::{self as repo, LetterRow, NewLetter, SepRow};
use rosela_db::repo::{core, patient, terminology, visit as visits};
use rosela_domain::bpjs::{LetterContent, LetterKind, SepService, check_card, check_poli_code};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use serde_json::{Value, json};
use time::Date;
use uuid::Uuid;

/// How long an order letter for admission stays on offer after its day.
const ORDER_DAYS: i64 = 7;

fn letter_dto(l: LetterRow) -> AppResult<BpjsLetter> {
    Ok(BpjsLetter {
        id: l.id,
        kind: LetterKind::parse(&l.kind).ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
        number: l.number,
        card_number: l.card_number,
        planned_date: l.planned_date,
        content: serde_json::from_value(l.content)
            .map_err(|e| AppError::Internal(anyhow::Error::new(e).context("a BPJS letter")))?,
        created_by_name: l.created_by_name,
        created_at: l.created_at,
    })
}

pub(crate) async fn letters_in(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<BpjsLetter>> {
    repo::letters(tx, facility, Some(visit_id), None)
        .await?
        .into_iter()
        .map(letter_dto)
        .collect()
}

/// Order letters for admission of the patient that can still be used: those
/// planned for the last few days or later.
pub(crate) async fn open_admission_orders(
    tx: &mut Tx,
    facility: Uuid,
    patient_id: Uuid,
    day: Date,
) -> AppResult<Vec<BpjsLetter>> {
    let from = day.saturating_sub(time::Duration::days(ORDER_DAYS));
    repo::admission_orders_of_patient(tx, facility, patient_id, from)
        .await?
        .into_iter()
        .map(letter_dto)
        .collect()
}

async fn sep_of(app: &App, facility: Uuid, visit_id: Uuid) -> AppResult<SepRow> {
    let mut tx = app.facility_tx(facility).await?;
    repo::active_sep(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))
}

struct Issued<'a> {
    visit_id: Uuid,
    kind: LetterKind,
    number: String,
    card_number: &'a str,
    planned_date: Option<Date>,
    content: LetterContent,
}

/// Keeps a letter that BPJS just issued.
async fn keep(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    i: Issued<'_>,
) -> AppResult<BpjsLetter> {
    let content = serde_json::to_value(&i.content)
        .map_err(|e| AppError::Internal(anyhow::Error::new(e).context("a BPJS letter")))?;
    let id = Uuid::now_v7();
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_letter(
        &mut tx,
        facility,
        &NewLetter {
            id,
            visit_id: i.visit_id,
            kind: i.kind.as_str(),
            number: &i.number,
            card_number: i.card_number,
            planned_date: i.planned_date,
            content: &content,
        },
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "bpjs.letter.create", "visit", i.visit_id);
    r.details = json!({ "kind": i.kind.as_str(), "number": i.number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::letters(&mut tx, facility, None, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("bpjs.letter_not_found"))?;
    tx.commit().await?;
    letter_dto(saved)
}

/// An order letter for admission (SPRI) on a later day or today.
pub async fn admission_order(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &AdmissionOrderInput,
) -> AppResult<BpjsLetter> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    let (card, poli, dpjp, doctor_name) = {
        let mut tx = app.facility_tx(facility).await?;
        let v = visits::get(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        if input.planned_date < v.visit_date {
            return Err(AppError::invalid(
                "planned_date",
                "bpjs.control_date_invalid",
            ));
        }
        let card = match repo::active_sep(&mut tx, facility, visit_id).await? {
            Some(sep) => sep.card_number,
            None => check_card(input.card_number.as_deref().unwrap_or_default())?,
        };
        let poli = repo::poli_code(&mut tx, facility, input.unit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.poli_unmapped"))?;
        let dpjp = repo::dpjp_code(&mut tx, facility, input.practitioner_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
        let doctor = core::get_employee(&mut tx, facility, input.practitioner_id)
            .await?
            .ok_or(AppError::NotFound("core.employee_not_found"))?;
        (card, poli, dpjp, doctor.full_name)
    };
    let c = connect(app, facility).await?;
    let body = json!({ "request": {
        "noKartu": card,
        "kodeDokter": dpjp,
        "poliKontrol": poli,
        "tglRencanaKontrol": input.planned_date.to_string(),
        "user": p.username
    } });
    let answer = c
        .client
        .post("RencanaKontrol/InsertSPRI", &body)
        .await
        .map_err(upstream)?;
    let issued = Issued {
        visit_id,
        kind: LetterKind::AdmissionOrder,
        number: text(&answer["noSPRI"]).ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
        card_number: &card,
        planned_date: Some(input.planned_date),
        content: LetterContent::AdmissionOrder {
            poli_code: poli,
            doctor_name,
        },
    };
    keep(app, meta, p, facility, issued).await
}

/// A referral to another facility on the visit's SEP.
pub async fn referral(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &BpjsReferralInput,
) -> AppResult<BpjsLetter> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    let to_code = validate::required("to_code", &input.to_code, 20)?;
    let to_name = validate::required("to_name", &input.to_name, 200)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let poli = match validate::optional("poli_code", input.poli_code.as_deref(), 10)? {
        Some(c) => Some(check_poli_code(&c)?),
        None => None,
    };
    let sep = sep_of(app, facility, visit_id).await?;
    if input.planned_date < sep.sep_date {
        return Err(AppError::invalid(
            "planned_date",
            "bpjs.control_date_invalid",
        ));
    }
    let diagnosis = icd10(app, facility, "diagnosis_code", &input.diagnosis_code).await?;
    let service = SepService::parse(&sep.service).unwrap_or(SepService::Outpatient);
    let today = {
        let mut tx = app.facility_tx(facility).await?;
        core::facility_today(&mut tx, facility).await?.0
    };
    let c = connect(app, facility).await?;
    let body = json!({ "request": { "t_rujukan": {
        "noSep": sep.number,
        "tglRujukan": today.to_string(),
        "tglRencanaKunjungan": input.planned_date.to_string(),
        "ppkDirujuk": to_code,
        "jnsPelayanan": service.vclaim_code(),
        "catatan": note.clone().unwrap_or_default(),
        "diagRujukan": diagnosis,
        "tipeRujukan": input.extent.vclaim_code(),
        "poliRujukan": poli.clone().unwrap_or_default(),
        "user": p.username
    } } });
    let answer = c
        .client
        .post("Rujukan/2.0/insert", &body)
        .await
        .map_err(upstream)?;
    let issued = Issued {
        visit_id,
        kind: LetterKind::Referral,
        number: text(&answer["rujukan"]["noRujukan"])
            .ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
        card_number: &sep.card_number,
        planned_date: Some(input.planned_date),
        content: LetterContent::Referral {
            to_code,
            to_name,
            extent: input.extent,
            diagnosis_code: diagnosis,
            poli_code: poli,
            note,
        },
    };
    keep(app, meta, p, facility, issued).await
}

/// An ICD-10 code of the active version.
async fn icd10(app: &App, facility: Uuid, field: &'static str, value: &str) -> AppResult<String> {
    let code = value.trim().replace(' ', "").to_ascii_uppercase();
    let mut tx = app.facility_tx(facility).await?;
    terminology::find_icd10(&mut tx, &code)
        .await?
        .ok_or(AppError::invalid(field, "emr.code_unknown"))?;
    Ok(code)
}

/// A special referral, which extends the primary care referral of the SEP.
pub async fn special_referral(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &SpecialReferralInput,
) -> AppResult<BpjsLetter> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    if input.diagnoses.is_empty() || input.diagnoses.len() > 10 {
        return Err(AppError::invalid("diagnoses", "common.required"));
    }
    let sep = sep_of(app, facility, visit_id).await?;
    let referral_number = sep
        .referral_number
        .clone()
        .ok_or(AppError::Conflict("bpjs.referral_required"))?;
    let mut diagnoses = Vec::new();
    for d in &input.diagnoses {
        diagnoses.push(icd10(app, facility, "diagnoses", d).await?);
    }
    let procedures = input
        .procedures
        .iter()
        .take(10)
        .map(|x| validate::required("procedures", x, 10))
        .collect::<AppResult<Vec<String>>>()?;
    let coded: Vec<Value> = diagnoses
        .iter()
        .enumerate()
        .map(|(n, d)| {
            // P the primary diagnosis, S the others.
            json!({ "kode": format!("{};{d}", if n == 0 { "P" } else { "S" }) })
        })
        .collect();
    let c = connect(app, facility).await?;
    let body = json!({
        "noRujukan": referral_number,
        "diagnosa": coded,
        "procedure": procedures.iter().map(|x| json!({ "kode": x })).collect::<Vec<_>>(),
        "user": p.username
    });
    let answer = c
        .client
        .post("Rujukan/Khusus/insert", &body)
        .await
        .map_err(upstream)?;
    let made = &answer["rujukan"];
    let issued = Issued {
        visit_id,
        kind: LetterKind::SpecialReferral,
        number: text(&made["norujukan"])
            .or_else(|| text(&made["noRujukan"]))
            .ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
        card_number: &sep.card_number,
        planned_date: None,
        content: LetterContent::SpecialReferral {
            referral_number,
            diagnoses,
            procedures,
            reference: text(&made["idrujukan"]).or_else(|| text(&made["idRujukan"])),
        },
    };
    keep(app, meta, p, facility, issued).await
}

/// Enrols the patient in the back-referral programme with their medicines.
pub async fn back_referral(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &BackReferralInput,
) -> AppResult<BpjsLetter> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    let programme_code = validate::required("programme_code", &input.programme_code, 10)?;
    let programme_name = validate::required("programme_name", &input.programme_name, 200)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let advice = validate::optional("advice", input.advice.as_deref(), 500)?;
    let email = validate::optional("email", input.email.as_deref(), 200)?;
    if input.drugs.is_empty() || input.drugs.len() > 20 {
        return Err(AppError::invalid("drugs", "common.required"));
    }
    for d in &input.drugs {
        validate::required("drugs", &d.code, 30)?;
        validate::required("drugs", &d.name, 300)?;
        if !(1..=24).contains(&d.times)
            || !(1..=100).contains(&d.each)
            || !(1..=1000).contains(&d.quantity)
        {
            return Err(AppError::invalid("drugs", "bpjs.dose_invalid"));
        }
    }
    let sep = sep_of(app, facility, visit_id).await?;
    let address = {
        let mut tx = app.facility_tx(facility).await?;
        let v = visits::get(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        patient::get(&mut tx, facility, v.patient_id)
            .await?
            .and_then(|x| x.address)
            .unwrap_or_default()
    };
    let drugs: Vec<Value> = input
        .drugs
        .iter()
        .map(|d| {
            json!({ "kdObat": d.code, "signa1": d.times.to_string(),
                    "signa2": d.each.to_string(), "jmlObat": d.quantity.to_string() })
        })
        .collect();
    let c = connect(app, facility).await?;
    let body = json!({ "request": { "t_prb": {
        "noSep": sep.number,
        "noKartu": sep.card_number,
        "alamat": address,
        "email": email.unwrap_or_default(),
        "programPRB": programme_code,
        "kodeDPJP": sep.dpjp_code,
        "keterangan": note.clone().unwrap_or_default(),
        "saran": advice.clone().unwrap_or_default(),
        "user": p.username,
        "obat": drugs
    } } });
    let answer = c.client.post("PRB/insert", &body).await.map_err(upstream)?;
    let issued = Issued {
        visit_id,
        kind: LetterKind::BackReferral,
        number: text(&answer["noSRB"])
            .or_else(|| text(&answer["noSrb"]))
            .ok_or(AppError::Conflict("bpjs.answer_invalid"))?,
        card_number: &sep.card_number,
        planned_date: None,
        content: LetterContent::BackReferral {
            programme_code,
            programme_name,
            drugs: input.drugs.clone(),
            note,
            advice,
        },
    };
    keep(app, meta, p, facility, issued).await
}

/// Deletes a letter at BPJS and here, with a reason.
pub async fn delete(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &SepDeleteInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let (visit_id, letter, sep) = {
        let mut tx = app.facility_tx(facility).await?;
        let row = repo::letters(&mut tx, facility, None, Some(id))
            .await?
            .pop()
            .ok_or(AppError::NotFound("bpjs.letter_not_found"))?;
        let sep = repo::active_sep(&mut tx, facility, row.visit_id).await?;
        (row.visit_id, letter_dto(row)?, sep)
    };
    let user = &p.username;
    let number = &letter.number;
    let (path, body) = match &letter.content {
        LetterContent::AdmissionOrder { .. } => (
            "RencanaKontrol/Delete",
            json!({ "request": { "t_suratkontrol": { "noSuratKontrol": number, "user": user } } }),
        ),
        LetterContent::Referral { .. } => (
            "Rujukan/delete",
            json!({ "request": { "t_rujukan": { "noRujukan": number, "user": user } } }),
        ),
        LetterContent::SpecialReferral { reference, .. } => (
            "Rujukan/Khusus/delete",
            json!({ "request": { "t_rujukan": { "idRujukan": reference, "noRujukan": number,
                                                "user": user } } }),
        ),
        LetterContent::BackReferral { .. } => (
            "PRB/Delete",
            json!({ "request": { "t_prb": { "noSrb": number,
                                            "noSep": sep.map(|s| s.number), "user": user } } }),
        ),
    };
    let c = connect(app, facility).await?;
    c.client.delete(path, &body).await.map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_letter(&mut tx, facility, id, p.user_id.0, &reason).await?;
    let mut r = audit_for(meta, p, facility, "bpjs.letter.delete", "visit", visit_id);
    r.details = json!({ "kind": letter.kind.as_str(), "number": letter.number });
    r.reason = Some(reason);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
