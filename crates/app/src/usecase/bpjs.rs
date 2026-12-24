// SPDX-License-Identifier: AGPL-3.0-or-later
//! BPJS VClaim: the facility's credentials and code mappings, checking a
//! participant and their referrals, issuing and deleting the SEP of a
//! visit, and control letters (surat kontrol) for the next visit.
//!
//! VClaim is called directly, not through the outbox: the desk needs the
//! SEP number while the patient waits. No database transaction is held
//! open during a call. Field names of the VClaim 2.0 payloads follow its
//! catalogue; check them against the version the facility receives.

use super::{audit, validate};
use crate::dto::{
    BpjsCodeInput, BpjsMapping, BpjsMappings, BpjsSettings, BpjsSettingsInput, ControlLetter,
    ControlLetterInput, Participant, ParticipantQuery, Referral, Sep, SepDeleteInput, SepInput,
    VisitBpjs,
};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::bpjs::{self as repo, ControlRow, NewControl, SepRow, SettingRow};
use rosela_db::repo::{core, emergency, inpatient, terminology, visit as visits};
use rosela_domain::bpjs::{SepBasis, SepService, check_card, check_dpjp_code, check_poli_code};
use rosela_domain::facility::UnitKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::integration::BpjsEnvironment;
use rosela_domain::nik::Nik;
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitStatus};
use rosela_integrations::bpjs::{self as client, BpjsConfig, Client, Service};
use serde_json::{Value, json};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

fn aad(facility: Uuid, what: &str) -> Vec<u8> {
    format!("bpjs:{what}:{facility}").into_bytes()
}

// ----- settings and mappings ---------------------------------------------------

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<BpjsSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(match repo::get_setting(&mut tx, facility).await? {
        Some(s) => BpjsSettings {
            configured: true,
            enabled: s.enabled,
            environment: BpjsEnvironment::parse(&s.environment),
            vclaim_url: s.vclaim_url,
            cons_id: s.cons_id,
            ppk_code: s.ppk_code,
            has_secret: !s.secret.is_empty(),
            has_user_key: !s.user_key.is_empty(),
            updated_at: Some(s.updated_at),
        },
        None => BpjsSettings {
            configured: false,
            enabled: false,
            environment: None,
            vclaim_url: String::new(),
            cons_id: String::new(),
            ppk_code: String::new(),
            has_secret: false,
            has_user_key: false,
            updated_at: None,
        },
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &BpjsSettingsInput,
) -> AppResult<BpjsSettings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let url = validate::required("vclaim_url", &input.vclaim_url, 300)?;
    client::check_url(&url).map_err(|_| AppError::invalid("vclaim_url", "bpjs.url_invalid"))?;
    let cons_id = validate::required("cons_id", &input.cons_id, 50)?;
    let ppk_code = validate::required("ppk_code", &input.ppk_code, 20)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_setting(&mut tx, facility).await?;
    let seal = |field: &'static str, value: Option<&str>, keep: Option<&Vec<u8>>| {
        match validate::optional(field, value, 500)? {
            Some(v) => Ok(app.cipher.encrypt(v.as_bytes(), &aad(facility, field))),
            None => keep
                .cloned()
                .ok_or(AppError::invalid(field, "common.required")),
        }
    };
    let secret = seal(
        "secret",
        input.secret.as_deref(),
        old.as_ref().map(|o| &o.secret),
    )?;
    let user_key = seal(
        "user_key",
        input.user_key.as_deref(),
        old.as_ref().map(|o| &o.user_key),
    )?;
    let row = SettingRow {
        facility_id: facility,
        enabled: input.enabled,
        environment: input.environment.as_str().to_owned(),
        vclaim_url: url,
        cons_id,
        secret,
        user_key,
        ppk_code,
        updated_at: OffsetDateTime::now_utc(),
    };
    repo::save_setting(&mut tx, &row, p.user_id.0).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.bpjs.settings",
        "facility",
    );
    r.resource_id = Some(facility.to_string());
    r.details = json!({
        "enabled": input.enabled,
        "environment": input.environment.as_str(),
        "secret_changed": input.secret.as_deref().is_some_and(|s| !s.trim().is_empty()),
        "user_key_changed": input.user_key.as_deref().is_some_and(|s| !s.trim().is_empty()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    settings(app, p, facility).await
}

pub async fn mappings(app: &App, p: &Principal, facility: Uuid) -> AppResult<BpjsMappings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let m = |r: repo::MappingRow| BpjsMapping {
        id: r.id,
        name: r.name,
        code: r.code,
    };
    Ok(BpjsMappings {
        units: repo::list_poli(&mut tx, facility)
            .await?
            .into_iter()
            .map(m)
            .collect(),
        doctors: repo::list_doctors(&mut tx, facility)
            .await?
            .into_iter()
            .map(m)
            .collect(),
    })
}

pub async fn set_unit_code(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    input: &BpjsCodeInput,
) -> AppResult<BpjsMappings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let code = match input
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(c) => Some(check_poli_code(c)?),
        None => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    core::get_unit(&mut tx, facility, unit_id)
        .await?
        .filter(|u| {
            u.kind == UnitKind::Outpatient.as_str() || u.kind == UnitKind::Emergency.as_str()
        })
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    repo::set_poli(&mut tx, facility, unit_id, code.as_deref()).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.bpjs.poli",
        "unit",
    );
    r.resource_id = Some(unit_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    mappings(app, p, facility).await
}

pub async fn set_doctor_code(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee_id: Uuid,
    input: &BpjsCodeInput,
) -> AppResult<BpjsMappings> {
    p.require(FacilityId(facility), codes::BPJS_MANAGE)?;
    let code = match input
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(c) => Some(check_dpjp_code(c)?),
        None => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    core::get_employee(&mut tx, facility, employee_id)
        .await?
        .filter(|e| e.practitioner_kind.is_some())
        .ok_or(AppError::NotFound("core.employee_not_found"))?;
    repo::set_doctor(&mut tx, facility, employee_id, code.as_deref()).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.bpjs.doctor",
        "employee",
    );
    r.resource_id = Some(employee_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    mappings(app, p, facility).await
}

// ----- calling VClaim ------------------------------------------------------------

struct Connection {
    client: Client,
    ppk_code: String,
}

async fn connect(app: &App, facility: Uuid) -> AppResult<Connection> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility)
        .await?
        .filter(|s| s.enabled)
        .ok_or(AppError::Conflict("bpjs.not_configured"))?;
    drop(tx);
    let open = |data: &[u8], what: &str| {
        app.cipher
            .decrypt(data, &aad(facility, what))
            .ok()
            .and_then(|v| String::from_utf8(v).ok())
            .ok_or(AppError::Conflict("bpjs.secret_unreadable"))
    };
    let config = BpjsConfig {
        base_url: s.vclaim_url.clone(),
        cons_id: s.cons_id.clone(),
        secret: open(&s.secret, "secret")?,
        user_key: open(&s.user_key, "user_key")?,
    };
    let client = Client::new(Service::VClaim, &config)
        .map_err(|_| AppError::Conflict("bpjs.not_configured"))?;
    Ok(Connection {
        client,
        ppk_code: s.ppk_code,
    })
}

fn upstream(e: client::Error) -> AppError {
    match e {
        client::Error::Refused { message, .. } => AppError::Refused {
            code: "bpjs.refused",
            message,
        },
        client::Error::Unauthorized => AppError::Conflict("bpjs.unauthorized"),
        client::Error::Config(_) => AppError::Conflict("bpjs.not_configured"),
        client::Error::Decode(_) => AppError::Conflict("bpjs.answer_invalid"),
        client::Error::Network(_) | client::Error::Status { .. } => {
            AppError::Conflict("bpjs.unreachable")
        }
    }
}

/// "Not found" answers of VClaim lists (code 201) are empty lists.
fn not_found(e: &client::Error) -> bool {
    matches!(e, client::Error::Refused { code, .. } if code == "201")
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn participant_of(v: &Value) -> AppResult<Participant> {
    let p = &v["peserta"];
    let card = text(&p["noKartu"]).ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    Ok(Participant {
        card_number: card,
        nik: text(&p["nik"]),
        name: text(&p["nama"]).unwrap_or_default(),
        sex: text(&p["sex"]),
        birth_date: text(&p["tglLahir"]),
        // Status code 0 is AKTIF.
        active: text(&p["statusPeserta"]["kode"]).as_deref() == Some("0"),
        status: text(&p["statusPeserta"]["keterangan"]).unwrap_or_default(),
        kind: text(&p["jenisPeserta"]["keterangan"]),
        class_code: text(&p["hakKelas"]["kode"]),
        class_name: text(&p["hakKelas"]["keterangan"]),
        primary_care_code: text(&p["provUmum"]["kdProvider"]),
        primary_care_name: text(&p["provUmum"]["nmProvider"]),
        phone: text(&p["mr"]["noTelepon"]),
    })
}

fn iso(d: Date) -> String {
    d.to_string()
}

async fn lookup(
    c: &Connection,
    card: Option<&str>,
    nik: Option<&str>,
    day: Date,
) -> AppResult<Participant> {
    let path = match (card, nik) {
        (Some(card), _) => format!("Peserta/nokartu/{}/tglSEP/{}", check_card(card)?, iso(day)),
        (None, Some(nik)) => format!(
            "Peserta/nik/{}/tglSEP/{}",
            Nik::parse(nik.trim())?.as_str(),
            iso(day)
        ),
        (None, None) => return Err(AppError::invalid("card", "bpjs.card_or_nik_required")),
    };
    let v = c.client.get(&path).await.map_err(upstream)?;
    participant_of(&v)
}

async fn today(app: &App, facility: Uuid) -> AppResult<Date> {
    let mut tx = app.facility_tx(facility).await?;
    Ok(core::facility_today(&mut tx, facility).await?.0)
}

/// Checks a participant by card number or NIK for today.
pub async fn participant(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ParticipantQuery,
) -> AppResult<Participant> {
    p.require(FacilityId(facility), codes::BPJS_PARTICIPANT_READ)?;
    let card = q.card.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let nik = q.nik.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let day = today(app, facility).await?;
    let c = connect(app, facility).await?;
    lookup(&c, card, nik, day).await
}

fn referrals_of(v: &Value, basis: SepBasis, day: Date) -> Vec<Referral> {
    let fmt = time::macros::format_description!("[year]-[month]-[day]");
    v["rujukan"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|r| {
                    let number = text(&r["noKunjungan"])?;
                    let date = Date::parse(&text(&r["tglKunjungan"])?, &fmt).ok()?;
                    let valid_until = date + Duration::days(89);
                    Some(Referral {
                        number,
                        basis,
                        date,
                        valid_until,
                        expired: day > valid_until,
                        from_code: text(&r["provPerujuk"]["kode"]).unwrap_or_default(),
                        from_name: text(&r["provPerujuk"]["nama"]).unwrap_or_default(),
                        poli_code: text(&r["poliRujukan"]["kode"]),
                        poli_name: text(&r["poliRujukan"]["nama"]),
                        diagnosis_code: text(&r["diagnosa"]["kode"]),
                        diagnosis_name: text(&r["diagnosa"]["nama"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Referrals of a participant from primary care and from other hospitals,
/// newest first. A referral is valid for 90 days from its date.
pub async fn referrals(
    app: &App,
    p: &Principal,
    facility: Uuid,
    card: &str,
) -> AppResult<Vec<Referral>> {
    p.require(FacilityId(facility), codes::BPJS_PARTICIPANT_READ)?;
    let card = check_card(card)?;
    let day = today(app, facility).await?;
    let c = connect(app, facility).await?;
    let mut out = Vec::new();
    for (path, basis) in [
        (
            format!("Rujukan/List/Peserta/{card}"),
            SepBasis::PrimaryReferral,
        ),
        (
            format!("Rujukan/RS/List/Peserta/{card}"),
            SepBasis::HospitalReferral,
        ),
    ] {
        match c.client.get(&path).await {
            Ok(v) => out.extend(referrals_of(&v, basis, day)),
            Err(e) if not_found(&e) => {}
            Err(e) => return Err(upstream(e)),
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.date));
    Ok(out)
}

// ----- SEP and control letters ---------------------------------------------------

fn sep_dto(s: SepRow) -> Sep {
    Sep {
        id: s.id,
        visit_id: s.visit_id,
        number: s.number,
        card_number: s.card_number,
        sep_date: s.sep_date,
        service: SepService::parse(&s.service).unwrap_or(SepService::Outpatient),
        basis: SepBasis::parse(&s.basis).unwrap_or(SepBasis::PrimaryReferral),
        referral_number: s.referral_number,
        control_number: s.control_number,
        poli_code: s.poli_code,
        dpjp_code: s.dpjp_code,
        diagnosis_code: s.diagnosis_code,
        class_entitled: s.class_entitled,
        participant_name: s.participant_name,
        participant_kind: s.participant_kind,
        created_at: s.created_at,
    }
}

fn control_dto(c: ControlRow) -> ControlLetter {
    ControlLetter {
        id: c.id,
        visit_id: c.visit_id,
        number: c.number,
        sep_number: c.sep_number,
        planned_date: c.planned_date,
        unit_id: c.unit_id,
        unit_name: c.unit_name,
        doctor_name: c.doctor_name,
        created_at: c.created_at,
    }
}

/// The SEP and control letters of a visit.
pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<VisitBpjs> {
    p.require(FacilityId(facility), codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let sep = repo::active_sep(&mut tx, facility, visit_id).await?;
    let letters = repo::controls_of_visit(&mut tx, facility, visit_id).await?;
    let open = repo::controls_of_patient(&mut tx, facility, v.patient_id, v.visit_date)
        .await?
        .into_iter()
        .filter(|c| c.visit_id != visit_id)
        .map(control_dto)
        .collect();
    Ok(VisitBpjs {
        sep: sep.map(sep_dto),
        control_letters: letters.into_iter().map(control_dto).collect(),
        open_control_letters: open,
    })
}

struct SepPlan {
    visit: visits::VisitView,
    service: SepService,
    poli_code: String,
    dpjp_code: String,
    referral_number: Option<String>,
    referral_date: Option<Date>,
    referral_ppk: Option<String>,
    control_number: Option<String>,
    /// `asalRujukan` of the referral the visit rests on.
    referral_level: &'static str,
}

async fn plan_sep(
    app: &App,
    facility: Uuid,
    visit_id: Uuid,
    input: &SepInput,
) -> AppResult<SepPlan> {
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    if Payer::parse(&v.payer) != Some(Payer::Bpjs) {
        return Err(AppError::Conflict("bpjs.visit_not_bpjs"));
    }
    if VisitStatus::parse(&v.status) == Some(VisitStatus::Cancelled) {
        return Err(AppError::Conflict("visit.closed"));
    }
    if repo::active_sep(&mut tx, facility, visit_id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict("bpjs.sep_exists"));
    }
    let admission = inpatient::get_admission(&mut tx, facility, visit_id).await?;
    let service = if admission.is_some() {
        SepService::Inpatient
    } else if emergency::is_arrival(&mut tx, facility, visit_id).await? {
        SepService::Emergency
    } else {
        SepService::Outpatient
    };
    let basis_fits = match service {
        SepService::Inpatient => matches!(
            input.basis,
            SepBasis::Admission | SepBasis::PrimaryReferral | SepBasis::HospitalReferral
        ),
        SepService::Emergency => input.basis == SepBasis::Emergency,
        SepService::Outpatient => matches!(
            input.basis,
            SepBasis::PrimaryReferral | SepBasis::HospitalReferral | SepBasis::Control
        ),
    };
    if !basis_fits {
        return Err(AppError::invalid("basis", "bpjs.basis_invalid"));
    }
    // An inpatient SEP has no destination polyclinic; its DPJP is the
    // attending doctor of the admission.
    let (poli_code, practitioner) = match &admission {
        Some(a) => (String::new(), Some(a.attending_id)),
        None => (
            repo::poli_code(&mut tx, facility, v.unit_id)
                .await?
                .ok_or(AppError::Conflict("bpjs.poli_unmapped"))?,
            v.practitioner_id,
        ),
    };
    let practitioner = practitioner.ok_or(AppError::Conflict("bpjs.doctor_missing"))?;
    let dpjp_code = repo::dpjp_code(&mut tx, facility, practitioner)
        .await?
        .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
    let (mut referral_number, mut referral_date, mut referral_ppk, mut control_number) =
        (None, None, None, None);
    let mut referral_level = input.basis.referral_level();
    match input.basis {
        SepBasis::PrimaryReferral | SepBasis::HospitalReferral => {
            referral_number = Some(
                validate::optional("referral_number", input.referral_number.as_deref(), 40)?
                    .ok_or(AppError::invalid(
                        "referral_number",
                        "bpjs.referral_required",
                    ))?,
            );
            referral_date = Some(
                input
                    .referral_date
                    .ok_or(AppError::invalid("referral_date", "bpjs.referral_required"))?,
            );
            referral_ppk = Some(
                validate::optional("referral_ppk", input.referral_ppk.as_deref(), 20)?
                    .ok_or(AppError::invalid("referral_ppk", "bpjs.referral_required"))?,
            );
            if referral_date.is_some_and(|d| v.visit_date > d + Duration::days(89)) {
                return Err(AppError::invalid("referral_date", "bpjs.referral_expired"));
            }
        }
        SepBasis::Control => {
            let number = validate::optional("control_number", input.control_number.as_deref(), 40)?
                .ok_or(AppError::invalid("control_number", "bpjs.control_required"))?;
            // A control visit keeps the referral of the visit that issued
            // the letter.
            let letter = repo::controls_of_patient(&mut tx, facility, v.patient_id, v.visit_date)
                .await?
                .into_iter()
                .find(|c| c.number == number)
                .ok_or(AppError::invalid(
                    "control_number",
                    "bpjs.control_not_found",
                ))?;
            let earlier = rosela_db::repo::bpjs::active_sep(&mut tx, facility, letter.visit_id)
                .await?
                .ok_or(AppError::invalid(
                    "control_number",
                    "bpjs.control_not_found",
                ))?;
            referral_number = earlier.referral_number;
            referral_date = earlier.referral_date;
            referral_ppk = earlier.referral_ppk;
            referral_level = SepBasis::parse(&earlier.basis)
                .unwrap_or(SepBasis::PrimaryReferral)
                .referral_level();
            control_number = Some(number);
        }
        SepBasis::Admission => {
            // The admission is referred from the SEP of the emergency or
            // outpatient visit the patient came from.
            let origin = admission
                .as_ref()
                .and_then(|a| a.origin_visit_id)
                .ok_or(AppError::invalid("basis", "bpjs.admission_origin_missing"))?;
            let earlier = repo::active_sep(&mut tx, facility, origin)
                .await?
                .ok_or(AppError::invalid("basis", "bpjs.admission_origin_missing"))?;
            let spri = validate::optional("control_number", input.control_number.as_deref(), 40)?
                .ok_or(AppError::invalid("control_number", "bpjs.spri_required"))?;
            referral_number = Some(earlier.number);
            referral_date = Some(earlier.sep_date);
            control_number = Some(spri);
            referral_level = "2";
        }
        SepBasis::Emergency => {}
    }
    Ok(SepPlan {
        visit: v,
        service,
        poli_code,
        dpjp_code,
        referral_number,
        referral_date,
        referral_ppk,
        control_number,
        referral_level,
    })
}

/// Issues the SEP of a BPJS visit: checks the participant is active for
/// the visit date, then asks VClaim for the SEP.
pub async fn create_sep(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &SepInput,
) -> AppResult<Sep> {
    p.require(FacilityId(facility), codes::BPJS_SEP_MANAGE)?;
    let card = check_card(&input.card_number)?;
    let phone = validate::required("phone", &input.phone, 20)?;
    let note = validate::optional("note", input.note.as_deref(), 200)?;
    let diagnosis =
        validate::required("diagnosis_code", &input.diagnosis_code, 10)?.to_ascii_uppercase();
    {
        let mut tx = app.facility_tx(facility).await?;
        terminology::find_icd10(&mut tx, &diagnosis)
            .await?
            .ok_or(AppError::invalid(
                "diagnosis_code",
                "bpjs.diagnosis_invalid",
            ))?;
    }
    let mut plan = plan_sep(app, facility, visit_id, input).await?;
    let c = connect(app, facility).await?;
    if input.basis == SepBasis::Admission {
        // The facility refers its own patient to the ward.
        plan.referral_ppk = Some(c.ppk_code.clone());
    }
    let day = plan.visit.visit_date;
    let person = lookup(&c, Some(&card), None, day).await?;
    if !person.active {
        return Err(AppError::Refused {
            code: "bpjs.participant_inactive",
            message: person.status,
        });
    }
    let (level, referral_date, referral_number, referral_ppk) = match input.basis {
        // An emergency has no referral; the facility refers itself.
        SepBasis::Emergency => ("2", iso(day), String::new(), c.ppk_code.clone()),
        _ => {
            let level = plan.referral_level;
            (
                level,
                plan.referral_date.map(iso).unwrap_or_default(),
                plan.referral_number.clone().unwrap_or_default(),
                plan.referral_ppk.clone().unwrap_or_default(),
            )
        }
    };
    let body = json!({ "request": { "t_sep": {
        "noKartu": card,
        "tglSep": iso(day),
        "ppkPelayanan": c.ppk_code,
        "jnsPelayanan": plan.service.vclaim_code(),
        "klsRawat": {
            "klsRawatHak": person.class_code.clone().unwrap_or_default(),
            "klsRawatNaik": "", "pembiayaan": "", "penanggungJawab": ""
        },
        "noMR": plan.visit.mrn,
        "rujukan": {
            "asalRujukan": level,
            "tglRujukan": referral_date,
            "noRujukan": referral_number,
            "ppkRujukan": referral_ppk
        },
        "catatan": note.clone().unwrap_or_default(),
        "diagAwal": diagnosis,
        "poli": { "tujuan": plan.poli_code, "eksekutif": "0" },
        "cob": { "cob": "0" },
        "katarak": { "katarak": "0" },
        "jaminan": {
            "lakaLantas": "0", "noLP": "",
            "penjamin": {
                "tglKejadian": "", "keterangan": "",
                "suplesi": {
                    "suplesi": "0", "noSepSuplesi": "",
                    "lokasiLaka": { "kdPropinsi": "", "kdKabupaten": "", "kdKecamatan": "" }
                }
            }
        },
        "tujuanKunj": "0",
        "flagProcedure": "",
        "kdPenunjang": "",
        "assesmentPel": "",
        "skdp": {
            "noSurat": plan.control_number.clone().unwrap_or_default(),
            "kodeDPJP": if plan.control_number.is_some() { plan.dpjp_code.clone() } else { String::new() }
        },
        "dpjpLayan": plan.dpjp_code,
        "noTelp": phone,
        "user": p.username
    } } });
    let answer = c
        .client
        .post("SEP/2.0/insert", &body)
        .await
        .map_err(upstream)?;
    let number = text(&answer["sep"]["noSep"]).ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let row = SepRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        number,
        card_number: card,
        sep_date: day,
        service: plan.service.as_str().to_owned(),
        basis: input.basis.as_str().to_owned(),
        referral_number: plan.referral_number,
        referral_date: plan.referral_date,
        referral_ppk: plan.referral_ppk,
        control_number: plan.control_number,
        poli_code: plan.poli_code,
        dpjp_code: plan.dpjp_code,
        diagnosis_code: diagnosis,
        class_entitled: person.class_name.or(person.class_code),
        participant_name: person.name,
        participant_kind: person.kind,
        created_by: p.user_id.0,
        created_at: OffsetDateTime::now_utc(),
        deleted_at: None,
        delete_reason: None,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_sep(&mut tx, &row).await?;
    crate::usecase::jkn::on_sep(&mut tx, facility, &plan.visit, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "bpjs.sep.create",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    r.details = json!({ "sep": row.number, "basis": row.basis });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(sep_dto(row))
}

/// Deletes the SEP of a visit at BPJS and here, with a reason, for
/// example when it was issued for the wrong polyclinic.
pub async fn delete_sep(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &SepDeleteInput,
) -> AppResult<VisitBpjs> {
    p.require(FacilityId(facility), codes::BPJS_SEP_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let sep = {
        let mut tx = app.facility_tx(facility).await?;
        repo::active_sep(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("bpjs.sep_not_found"))?
    };
    let c = connect(app, facility).await?;
    let body = json!({ "request": { "t_sep": { "noSep": sep.number, "user": p.username } } });
    c.client
        .delete("SEP/2.0/delete", &body)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_sep(&mut tx, facility, sep.id, p.user_id.0, &reason).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "bpjs.sep.delete",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    r.details = json!({ "sep": sep.number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    of_visit(app, p, facility, visit_id).await
}

/// Issues a control letter (rencana kontrol) on the visit's SEP for a
/// later outpatient visit.
pub async fn create_control(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &ControlLetterInput,
) -> AppResult<ControlLetter> {
    p.require(FacilityId(facility), codes::BPJS_CONTROL_CREATE)?;
    let (sep, poli_code, dpjp_code) = {
        let mut tx = app.facility_tx(facility).await?;
        let v = visits::get(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        if input.planned_date <= v.visit_date {
            return Err(AppError::invalid(
                "planned_date",
                "bpjs.control_date_invalid",
            ));
        }
        let sep = repo::active_sep(&mut tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("bpjs.sep_not_found"))?;
        core::get_unit(&mut tx, facility, input.unit_id)
            .await?
            .filter(|u| u.is_active && u.kind == UnitKind::Outpatient.as_str())
            .ok_or(AppError::NotFound("core.unit_not_found"))?;
        let poli = repo::poli_code(&mut tx, facility, input.unit_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.poli_unmapped"))?;
        let dpjp = repo::dpjp_code(&mut tx, facility, input.practitioner_id)
            .await?
            .ok_or(AppError::Conflict("bpjs.doctor_unmapped"))?;
        (sep, poli, dpjp)
    };
    let c = connect(app, facility).await?;
    let body = json!({ "request": {
        "noSEP": sep.number,
        "kodeDokter": dpjp_code,
        "poliKontrol": poli_code,
        "tglRencanaKontrol": iso(input.planned_date),
        "user": p.username
    } });
    let answer = c
        .client
        .post("RencanaKontrol/insert", &body)
        .await
        .map_err(upstream)?;
    let number =
        text(&answer["noSuratKontrol"]).ok_or(AppError::Conflict("bpjs.answer_invalid"))?;
    let mut tx = app.facility_tx(facility).await?;
    let id = repo::insert_control(
        &mut tx,
        &NewControl {
            facility_id: facility,
            visit_id,
            sep_number: &sep.number,
            number: &number,
            planned_date: input.planned_date,
            unit_id: input.unit_id,
            employee_id: input.practitioner_id,
            poli_code: &poli_code,
            dpjp_code: &dpjp_code,
            created_by: p.user_id.0,
        },
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "bpjs.control.create",
        "visit",
    );
    r.resource_id = Some(visit_id.to_string());
    r.details = json!({ "control": number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let saved = repo::controls_of_visit(&mut tx, facility, visit_id)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(AppError::NotFound("bpjs.control_not_found"))?;
    tx.commit().await?;
    Ok(control_dto(saved))
}
