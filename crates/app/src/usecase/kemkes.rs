// SPDX-License-Identifier: AGPL-3.0-or-later
//! Services of the Ministry of Health beside SATUSEHAT.
//!
//! Sisrute carries a referral to the other facility before the patient
//! leaves: one recorded here is sent with the patient's condition, and
//! those of others are answered. SIRS Online shows how many beds are free;
//! a room is reported through the outbox whenever one of its beds changes,
//! with the counts as they are when the worker runs.

use super::{audit_for, lookup, secrets, validate};
use crate::dto::{
    CodedName, KemkesSettings, KemkesSettingsInput, SirsRoom, SirsRoomInput, SisruteAnswerInput,
    SisruteCriteria, SisruteDayQuery, SisruteDraft, SisruteIncoming, SisruteListQuery,
    SisruteOfficerInput, SisrutePeriod, SisruteReferralInput, SisruteSent, SisruteSentList,
};
use crate::state::Tx;
use crate::usecase::outbox::{self, Outcome};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::audit;
use rosela_db::repo::kemkes::{
    self as repo, ReferralContext, SentReferralRow, ServiceRow, SirsRoomRow,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::CareClass;
use rosela_domain::kemkes::{KemkesService, SirsRoomStatus, SisruteList};
use rosela_domain::permission::codes;
use rosela_integrations::kemkes::{self as client, Config, Counts, Reference, SirsOnline, Sisrute};
use serde_json::{Value, json};
use uuid::Uuid;

/// Outbox kind of a room whose beds changed.
pub const KIND: &str = "kemkes.sirs_room";

fn aad(facility: Uuid, service: KemkesService) -> Vec<u8> {
    format!("kemkes:{}:{facility}", service.as_str()).into_bytes()
}

fn upstream(e: client::Error) -> AppError {
    match e {
        client::Error::Refused(message) => AppError::Refused {
            code: "kemkes.refused",
            message,
        },
        client::Error::Unauthorized => AppError::Conflict("kemkes.unauthorized"),
        client::Error::Config(_) => AppError::Conflict("kemkes.not_configured"),
        client::Error::Decode(_) => AppError::Conflict("kemkes.answer_invalid"),
        client::Error::Network(_) | client::Error::Status { .. } => {
            AppError::Conflict("kemkes.unreachable")
        }
    }
}

// ----- connections ----------------------------------------------------------------

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<KemkesSettings>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::services(&mut tx, facility).await?;
    Ok(KemkesService::ALL
        .iter()
        .map(|&service| {
            let s = rows.iter().find(|r| r.service == service.as_str());
            KemkesSettings {
                service,
                configured: s.is_some(),
                enabled: s.is_some_and(|s| s.enabled),
                base_url: s.map(|s| s.base_url.clone()).unwrap_or_default(),
                user_code: s.map(|s| s.user_code.clone()).unwrap_or_default(),
                has_password: s.is_some(),
            }
        })
        .collect())
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    service: KemkesService,
    input: &KemkesSettingsInput,
) -> AppResult<Vec<KemkesSettings>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let base_url = validate::required("base_url", &input.base_url, 300)?;
    client::check_url(&base_url)
        .map_err(|_| AppError::invalid("base_url", "kemkes.url_invalid"))?;
    let user_code = validate::required("user_code", &input.user_code, 100)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::services(&mut tx, facility)
        .await?
        .into_iter()
        .find(|s| s.service == service.as_str());
    let password = secrets::seal_or_keep(
        app,
        &aad(facility, service),
        "password",
        input.password.as_deref(),
        secrets::MAX_LEN,
        old.as_ref().map(|o| &o.password),
    )?;
    let row = ServiceRow {
        service: service.as_str().into(),
        enabled: input.enabled,
        base_url,
        user_code,
        password,
    };
    repo::save_service(&mut tx, facility, &row, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.kemkes.service",
        "facility",
        facility,
    );
    r.details = json!({
        "service": service.as_str(),
        "enabled": input.enabled,
        "password_changed": secrets::given(input.password.as_deref()),
    });
    audit::append(&mut tx, &r).await?;
    // Turning it on reports every room.
    if service == KemkesService::SirsOnline && input.enabled && !old.is_some_and(|o| o.enabled) {
        queue_all(&mut tx, facility).await?;
    }
    tx.commit().await?;
    settings(app, p, facility).await
}

async fn connection(app: &App, facility: Uuid, service: KemkesService) -> AppResult<Config> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::services(&mut tx, facility)
        .await?
        .into_iter()
        .find(|s| s.service == service.as_str() && s.enabled)
        .ok_or(AppError::Conflict("kemkes.not_configured"))?;
    Ok(Config {
        base_url: s.base_url,
        user: s.user_code,
        password: secrets::open(
            app,
            &aad(facility, service),
            &s.password,
            "kemkes.secret_unreadable",
        )?,
    })
}

async fn sisrute(app: &App, facility: Uuid) -> AppResult<Sisrute> {
    Sisrute::new(connection(app, facility, KemkesService::Sisrute).await?).map_err(upstream)
}

async fn sirs(app: &App, facility: Uuid) -> AppResult<SirsOnline> {
    SirsOnline::new(connection(app, facility, KemkesService::SirsOnline).await?).map_err(upstream)
}

// ----- Sisrute --------------------------------------------------------------------

pub async fn sisrute_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &SisruteListQuery,
) -> AppResult<Vec<CodedName>> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let list = match q.list {
        SisruteList::Facility => Reference::Facility,
        SisruteList::Reason => Reference::Reason,
        SisruteList::Diagnosis => Reference::Diagnosis,
        SisruteList::Service => Reference::Service,
        SisruteList::Criterion => Reference::Criterion,
        SisruteList::SpecialCriterion => Reference::SpecialCriterion,
        SisruteList::Staff => Reference::Staff,
        SisruteList::ServiceCategory => Reference::ServiceCategory,
        SisruteList::CareClass => Reference::CareClass,
        SisruteList::CareKind => Reference::CareKind,
        SisruteList::Equipment => Reference::Equipment,
        SisruteList::Infrastructure => Reference::Infrastructure,
    };
    let words = q.q.trim();
    let asks = matches!(
        list,
        Reference::Facility | Reference::Diagnosis | Reference::Criterion
    );
    if words.chars().count() > 100 || (asks && words.chars().count() < 3) {
        return Err(AppError::invalid("q", "kemkes.words_invalid"));
    }
    let found = sisrute(app, facility)
        .await?
        .reference(list, words)
        .await
        .map_err(upstream)?;
    Ok(found
        .into_iter()
        .take(100)
        .map(|e| CodedName {
            code: e.code,
            name: e.name,
        })
        .collect())
}

fn sent_dto(r: SentReferralRow) -> SisruteSent {
    SisruteSent {
        referral_id: r.referral_id,
        number: r.number,
        sent_at: r.sent_at,
        cancelled_at: r.cancelled_at,
    }
}

pub async fn sisrute_sent(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &SisrutePeriod,
) -> AppResult<SisruteSentList> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let enabled = repo::is_enabled(&mut tx, facility, KemkesService::Sisrute.as_str()).await?;
    let items = repo::sent_referrals(&mut tx, facility, q.from, q.to).await?;
    Ok(SisruteSentList {
        enabled,
        items: items.into_iter().map(sent_dto).collect(),
    })
}

/// An outgoing referral with its patient.
async fn outgoing(tx: &mut Tx, facility: Uuid, referral_id: Uuid) -> AppResult<ReferralContext> {
    repo::referral_context(tx, facility, referral_id)
        .await?
        .filter(|c| c.direction == "out")
        .ok_or(AppError::NotFound("visit.referral_not_found"))
}

pub async fn sisrute_draft(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    referral_id: Uuid,
) -> AppResult<SisruteDraft> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let c = outgoing(&mut tx, facility, referral_id).await?;
    let (officer_name, officer_nik) = repo::officer(&mut tx, facility, p.user_id.0).await?;
    // It shows a doctor's note.
    let r = audit_for(
        meta,
        p,
        facility,
        "integration.sisrute.draft",
        "referral",
        referral_id,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let text = |v: Option<i16>| v.map(|n| n.to_string());
    Ok(SisruteDraft {
        referral_id: c.referral_id,
        mrn: c.mrn,
        patient_name: c.full_name,
        nik: c.nik,
        card_number: c.card_number,
        other_facility: c.other_facility,
        diagnosis: c.diagnosis,
        reason: c.reason,
        doctor_name: c.doctor_name,
        doctor_nik: c.doctor_nik,
        officer_name,
        officer_nik,
        findings: [c.subjective, c.objective]
            .into_iter()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
        blood_pressure: c.systolic.zip(c.diastolic).map(|(s, d)| format!("{s}/{d}")),
        pulse: text(c.pulse),
        temperature: c.temperature.map(|t| t.normalize().to_string()),
        respiration: text(c.respiratory_rate),
        allergy: c.allergies,
        treatment: c.plan,
    })
}

fn nik(field: &'static str, value: &str) -> AppResult<String> {
    let v = validate::required(field, value, 16)?;
    if v.len() == 16 && v.bytes().all(|b| b.is_ascii_digit()) {
        Ok(v)
    } else {
        Err(AppError::invalid(field, "kemkes.nik_invalid"))
    }
}

fn officer(name: &str, number: &str) -> AppResult<Value> {
    Ok(json!({
        "NIK": nik("officer_nik", number)?,
        "NAMA": validate::required("officer_name", name, 200)?,
    }))
}

fn picked(field: &'static str, v: &CodedName) -> AppResult<String> {
    validate::required(field, &v.code, 50)
}

fn criteria(c: &SisruteCriteria) -> AppResult<Value> {
    let code = |field: &'static str, v: &Option<String>| {
        Ok::<_, AppError>(validate::optional(field, v.as_deref(), 50)?.unwrap_or_default())
    };
    Ok(json!({
        "KRITERIA_RUJUKAN": code("criterion", &c.criterion)?,
        "KRITERIA_KHUSUS": code("special_criterion", &c.special_criterion)?,
        "SDM": code("staff", &c.staff)?,
        "PELAYANAN": code("service_category", &c.service_category)?,
        "KELAS_PERAWATAN": code("care_class", &c.care_class)?,
        "JENIS_PERAWATAN": code("care_kind", &c.care_kind)?,
        "ALAT": code("equipment", &c.equipment)?,
        "SARANA": code("infrastructure", &c.infrastructure)?,
    }))
}

/// The body Sisrute takes for a referral.
fn referral_body(c: &ReferralContext, i: &SisruteReferralInput, sent_at: &str) -> AppResult<Value> {
    if i.pain > 3 {
        return Err(AppError::invalid("pain", "sisrute.pain_invalid"));
    }
    let need = |field: &'static str, v: &str, max: usize| validate::required(field, v, max);
    let may = |field: &'static str, v: &Option<String>, max: usize| {
        Ok::<_, AppError>(validate::optional(field, v.as_deref(), max)?.unwrap_or_default())
    };
    Ok(json!({
        "PASIEN": {
            "NORM": c.mrn,
            "NIK": c.nik.clone().unwrap_or_default(),
            "NO_KARTU_JKN": c.card_number.clone().unwrap_or_default(),
            "NAMA": c.full_name,
            "JENIS_KELAMIN": if c.sex == "male" { "1" } else { "2" },
            "TANGGAL_LAHIR": c.birth_date.to_string(),
            "TEMPAT_LAHIR": c.birth_place.clone().unwrap_or_default(),
            "ALAMAT": c.address.clone().unwrap_or_default(),
            "KONTAK": c.phone.clone().unwrap_or_default(),
        },
        "RUJUKAN": {
            "JENIS_RUJUKAN": i.kind.code(),
            "PELAYANAN": may("service", &i.service, 50)?,
            "NOMOR_RUJUKAN_BPJS": may("bpjs_referral_number", &i.bpjs_referral_number, 50)?,
            "KRITERIA": criteria(&i.criteria)?,
            "TANGGAL": sent_at,
            "FASKES_TUJUAN": picked("facility", &i.facility)?,
            "ALASAN": picked("reason", &i.reason)?,
            "ALASAN_LAINNYA": may("other_reason", &i.other_reason, 500)?,
            "DIAGNOSA": picked("diagnosis", &i.diagnosis)?,
            "DOKTER": {
                "NIK": nik("doctor_nik", &i.doctor_nik)?,
                "NAMA": need("doctor_name", &i.doctor_name, 200)?,
            },
            "PETUGAS": officer(&i.officer_name, &i.officer_nik)?,
        },
        "KONDISI_UMUM": {
            "ANAMNESIS_DAN_PEMERIKSAAN_FISIK": need("findings", &i.findings, 5000)?,
            "KESADARAN": if i.conscious { "1" } else { "2" },
            "TEKANAN_DARAH": need("blood_pressure", &i.blood_pressure, 20)?,
            "FREKUENSI_NADI": need("pulse", &i.pulse, 20)?,
            "SUHU": need("temperature", &i.temperature, 20)?,
            "PERNAPASAN": need("respiration", &i.respiration, 20)?,
            "KEADAAN_UMUM": need("general_condition", &i.general_condition, 1000)?,
            "NYERI": i.pain,
            "ALERGI": may("allergy", &i.allergy, 500)?,
        },
        "PENUNJANG": {
            "LABORATORIUM": may("laboratory", &i.laboratory, 5000)?,
            "RADIOLOGI": may("radiology", &i.radiology, 5000)?,
            "TERAPI_ATAU_TINDAKAN": may("treatment", &i.treatment, 5000)?,
        }
    }))
}

pub async fn sisrute_send(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    referral_id: Uuid,
    input: &SisruteReferralInput,
) -> AppResult<SisruteSent> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let c = outgoing(&mut tx, facility, referral_id).await?;
    if c.sisrute_number.is_some() && !c.cancelled {
        return Err(AppError::Conflict("kemkes.referral_sent"));
    }
    let now = repo::local_now(&mut tx, facility).await?;
    drop(tx);
    let body = referral_body(&c, input, &now)?;
    let number = sisrute(app, facility)
        .await?
        .refer(&body)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    let row =
        repo::record_referral(&mut tx, facility, referral_id, &number, &body, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.sisrute.send",
        "referral",
        referral_id,
    );
    r.details = json!({ "visit_id": c.visit_id, "number": number });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(sent_dto(row))
}

/// Takes back a referral at Sisrute; the one here stays.
pub async fn sisrute_cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    referral_id: Uuid,
    input: &SisruteOfficerInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let by = officer(&input.officer_name, &input.officer_nik)?;
    let mut tx = app.facility_tx(facility).await?;
    let c = outgoing(&mut tx, facility, referral_id).await?;
    drop(tx);
    let number = c
        .sisrute_number
        .filter(|_| !c.cancelled)
        .ok_or(AppError::Conflict("kemkes.referral_not_sent"))?;
    sisrute(app, facility)
        .await?
        .cancel(&number, &by)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::cancel_referral(&mut tx, facility, referral_id, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.sisrute.cancel",
        "referral",
        referral_id,
    );
    r.details = json!({ "number": number });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        // Coded values come as an object with a name.
        Value::Object(o) => o.get("NAMA").map(text).unwrap_or_default(),
        _ => String::new(),
    }
}

fn incoming_dto(v: &Value) -> SisruteIncoming {
    let (who, what, how, more) = (
        &v["PASIEN"],
        &v["RUJUKAN"],
        &v["KONDISI_UMUM"],
        &v["PENUNJANG"],
    );
    let maybe = |s: String| (!s.is_empty()).then_some(s);
    let other = text(&what["ALASAN_LAINNYA"]);
    let reason = text(&what["ALASAN"]);
    SisruteIncoming {
        number: text(&what["NOMOR"]),
        sent_at: text(&what["TANGGAL"]),
        status: text(&what["STATUS"]),
        kind: text(&what["JENIS_RUJUKAN"]),
        from_facility: text(&what["FASKES_ASAL"]),
        diagnosis: text(&what["DIAGNOSA"]),
        reason: [reason, other]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(". "),
        patient_name: text(&who["NAMA"]),
        nik: maybe(text(&who["NIK"])),
        card_number: maybe(text(&who["NO_KARTU_JKN"])),
        sex: text(&who["JENIS_KELAMIN"]),
        birth_date: text(&who["TANGGAL_LAHIR"]),
        address: text(&who["ALAMAT"]),
        phone: text(&who["KONTAK"]),
        findings: text(&how["ANAMNESIS_DAN_PEMERIKSAAN_FISIK"]),
        consciousness: text(&how["KESADARAN"]),
        blood_pressure: text(&how["TEKANAN_DARAH"]),
        pulse: text(&how["FREKUENSI_NADI"]),
        temperature: text(&how["SUHU"]),
        respiration: text(&how["PERNAPASAN"]),
        pain: text(&how["NYERI"]),
        general_condition: text(&how["KEADAAN_UMUM"]),
        allergy: text(&how["ALERGI"]),
        laboratory: text(&more["LABORATORIUM"]),
        radiology: text(&more["RADIOLOGI"]),
        treatment: text(&more["TERAPI_ATAU_TINDAKAN"]),
        patient_id: None,
        mrn: None,
    }
}

pub async fn sisrute_incoming(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &SisruteDayQuery,
) -> AppResult<Vec<SisruteIncoming>> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, q.day).await?;
    drop(tx);
    let mut list: Vec<SisruteIncoming> = sisrute(app, facility)
        .await?
        .incoming(&day.to_string())
        .await
        .map_err(upstream)?
        .iter()
        .map(incoming_dto)
        .filter(|r| !r.number.is_empty())
        .collect();
    let mut tx = app.facility_tx(facility).await?;
    let niks: Vec<String> = list.iter().filter_map(|r| r.nik.clone()).collect();
    let known = repo::patients_by_nik(&mut tx, facility, &niks).await?;
    for r in &mut list {
        if let Some(k) = known.iter().find(|k| k.nik.is_some() && k.nik == r.nik) {
            r.patient_id = Some(k.id);
            r.mrn = Some(k.mrn.clone());
        }
    }
    // The list shows patients of other facilities with what is wrong.
    let mut a = super::audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.sisrute.incoming",
        "referral",
    );
    a.details = json!({ "day": day.to_string(), "rows": list.len() });
    audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    Ok(list)
}

pub async fn sisrute_answer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SisruteAnswerInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::REFERRAL_MANAGE)?;
    let number = validate::required("number", &input.number, 100)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    if !input.accepted && note.is_none() {
        return Err(AppError::invalid("note", "common.required"));
    }
    let by = officer(&input.officer_name, &input.officer_nik)?;
    sisrute(app, facility)
        .await?
        .respond(&number, input.accepted, note.as_deref().unwrap_or("-"), &by)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut r = super::audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.sisrute.answer",
        "referral",
    );
    r.details = json!({ "number": number, "accepted": input.accepted });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- SIRS Online ----------------------------------------------------------------

fn room_dto(r: SirsRoomRow) -> SirsRoom {
    SirsRoom {
        room_id: r.room_id,
        code: r.code,
        name: r.name,
        unit_name: r.unit_name,
        care_class: CareClass::parse(&r.care_class).unwrap_or(CareClass::Class3),
        is_active: r.is_active,
        beds: r.beds,
        occupied: r.occupied,
        bed_type: r
            .bed_type
            .zip(r.bed_type_name)
            .map(|(code, name)| CodedName { code, name }),
        status: r.status.as_deref().and_then(SirsRoomStatus::parse),
        sent_beds: r.sent_capacity,
        sent_occupied: r.sent_occupied,
        sent_at: r.sent_at,
        last_error: r.last_error,
    }
}

pub async fn sirs_rooms(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<SirsRoom>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::rooms(&mut tx, facility, None)
        .await?
        .into_iter()
        .map(room_dto)
        .collect())
}

/// The kinds of bed the ministry counts, to match rooms with.
pub async fn sirs_bed_types(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<CodedName>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let kinds = sirs(app, facility).await?.kinds().await.map_err(upstream)?;
    Ok(kinds
        .into_iter()
        .map(|e| CodedName {
            code: e.code,
            name: e.name,
        })
        .collect())
}

async fn queue(tx: &mut Tx, facility: Uuid, room_id: Uuid) -> AppResult<()> {
    if repo::mark_pending(tx, facility, room_id).await? {
        outbox::enqueue(tx, Some(facility), KIND, &json!({ "room_id": room_id })).await?;
    }
    Ok(())
}

async fn queue_all(tx: &mut Tx, facility: Uuid) -> AppResult<()> {
    for r in repo::rooms(tx, facility, None).await? {
        queue(tx, facility, r.room_id).await?;
    }
    Ok(())
}

/// A bed of the room changed.
pub(crate) async fn room_changed(tx: &mut Tx, facility: Uuid, room_id: Uuid) -> AppResult<()> {
    if repo::is_enabled(tx, facility, KemkesService::SirsOnline.as_str()).await? {
        queue(tx, facility, room_id).await?;
    }
    Ok(())
}

pub async fn save_sirs_room(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    room_id: Uuid,
    input: &SirsRoomInput,
) -> AppResult<Vec<SirsRoom>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let kind = match &input.bed_type {
        Some(t) => Some((
            validate::required("bed_type", &t.code, 20)?,
            validate::required("bed_type", &t.name, 200)?,
        )),
        None => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    if repo::rooms(&mut tx, facility, Some(room_id))
        .await?
        .is_empty()
    {
        return Err(AppError::NotFound("inpatient.room_not_found"));
    }
    let given = kind.as_ref().map(|(c, n)| (c.as_str(), n.as_str()));
    repo::set_bed_type(&mut tx, facility, room_id, given).await?;
    let mut r = audit_for(meta, p, facility, "integration.sirs.room", "room", room_id);
    r.details = json!({ "bed_type": kind.as_ref().map(|k| &k.0) });
    audit::append(&mut tx, &r).await?;
    room_changed(&mut tx, facility, room_id).await?;
    tx.commit().await?;
    sirs_rooms(app, p, facility).await
}

/// Reports every room again.
pub async fn sirs_send_all(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<SirsRoom>> {
    p.require(FacilityId(facility), codes::KEMKES_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::is_enabled(&mut tx, facility, KemkesService::SirsOnline.as_str()).await? {
        return Err(AppError::Conflict("kemkes.not_configured"));
    }
    queue_all(&mut tx, facility).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "integration.sirs.send_all",
        "facility",
        facility,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    sirs_rooms(app, p, facility).await
}

/// What a room is called there. Entries are found by this name, so it has
/// the code of the room, which no other room of the facility has.
fn label(r: &SirsRoomRow) -> String {
    format!("{} {} ({})", r.unit_name, r.name, r.code)
}

/// The part of a label that stays when a room or its unit gets another name.
fn tail(code: &str) -> String {
    format!("({code})")
}

/// Makes the entries of a room there what they should be.
async fn put_room(c: &SirsOnline, r: &SirsRoomRow) -> Result<bool, client::Error> {
    let wanted = r.bed_type.as_deref().filter(|_| r.is_active && r.beds > 0);
    let end = tail(&r.code);
    let mut kept = None;
    for b in c.beds().await? {
        if !b.room.ends_with(&end) {
            continue;
        }
        if kept.is_none() && wanted == Some(b.kind.as_str()) {
            kept = Some(b.id);
        } else {
            // Out of use, or of another kind before.
            c.remove(&b.id).await?;
        }
    }
    let Some(kind) = wanted else {
        return Ok(false);
    };
    let counts = Counts {
        beds: r.beds,
        occupied: r.occupied,
    };
    match kept {
        Some(id) => c.change(&id, &label(r), counts).await?,
        None => c.add(kind, &label(r), counts).await?,
    }
    Ok(true)
}

/// Reports one room as it is now. A refusal is kept on the room and not
/// tried again; network trouble is.
pub async fn send_room(app: &App, facility: Uuid, payload: &Value) -> AppResult<Outcome> {
    let Some(room_id) = payload["room_id"]
        .as_str()
        .and_then(|v| v.parse::<Uuid>().ok())
    else {
        return Ok(Outcome::Done);
    };
    let mut tx = app.facility_tx(facility).await?;
    if !repo::is_enabled(&mut tx, facility, KemkesService::SirsOnline.as_str()).await? {
        return Ok(Outcome::Done);
    }
    let Some(r) = repo::rooms(&mut tx, facility, Some(room_id)).await?.pop() else {
        return Ok(Outcome::Done);
    };
    drop(tx);
    let c = sirs(app, facility).await?;
    let counts = i32::try_from(r.beds)
        .ok()
        .zip(i32::try_from(r.occupied).ok());
    let message;
    let (status, counts, error) = match put_room(&c, &r).await {
        Ok(true) => ("sent", counts, None),
        Ok(false) => ("deleted", None, None),
        Err(e) if e.is_retryable() => return Ok(Outcome::Retry(e.to_string())),
        Err(e) => {
            message = match e {
                client::Error::Refused(m) => m,
                other => other.to_string(),
            };
            ("failed", None, Some(message.as_str()))
        }
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::record_room(&mut tx, facility, room_id, status, counts, error).await?;
    tx.commit().await?;
    Ok(Outcome::Done)
}
