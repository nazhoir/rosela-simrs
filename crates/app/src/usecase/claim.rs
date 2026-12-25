// SPDX-License-Identifier: AGPL-3.0-or-later
//! INA-CBG claims of BPJS visits, grouped with the hospital's own E-Klaim.
//!
//! The coder prepares a claim from the record of a finished visit or a
//! discharged admission: the SEP, the diagnoses and procedures, and the
//! charges grouped into E-Klaim's tariff categories. Grouping registers
//! the claim in E-Klaim, sends its data and runs the grouper; a final
//! claim is confirmed in E-Klaim and then sent to BPJS Kesehatan through
//! E-Klaim. A final claim can be opened again until it is sent.

use super::{audit, validate};
use crate::dto::{
    Claim, ClaimCandidate, ClaimOverview, ClaimPrepareInput, ClaimQuery, ClaimTariff, ClaimTotal,
    EklaimSettings, EklaimSettingsInput,
};
use crate::state::Tx;
use crate::usecase::billing;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::claim::{self as repo, ClaimData, ClaimRow, SettingRow};
use rosela_db::repo::{bpjs, core, emr, inpatient, visit as visits};
use rosela_domain::billing::LineKind;
use rosela_domain::bpjs::SepService;
use rosela_domain::claim::{self as domain, CareKind, ClaimStatus, TariffCategory};
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::{DischargeKind, EntitledClass};
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitStatus};
use rosela_integrations::eklaim::{self, EklaimConfig};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::str::FromStr;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

fn aad(facility: Uuid) -> Vec<u8> {
    format!("claim:eklaim_key:{facility}").into_bytes()
}

fn upstream(e: eklaim::Error) -> AppError {
    match e {
        eklaim::Error::Refused { message, .. } => AppError::Refused {
            code: "claim.eklaim_refused",
            message,
        },
        eklaim::Error::Config(_) => AppError::Conflict("claim.eklaim_not_configured"),
        eklaim::Error::Decode(_) => AppError::Conflict("claim.eklaim_answer_invalid"),
        eklaim::Error::Network(_) | eklaim::Error::Status { .. } => {
            AppError::Conflict("claim.eklaim_unreachable")
        }
    }
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<EklaimSettings> {
    p.require(FacilityId(facility), codes::EKLAIM_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(settings_dto(repo::get_setting(&mut tx, facility).await?))
}

fn settings_dto(s: Option<SettingRow>) -> EklaimSettings {
    match s {
        Some(s) => EklaimSettings {
            configured: true,
            enabled: s.enabled,
            url: s.url,
            coder_nik: s.coder_nik,
            tariff_code: s.tariff_code,
            has_key: !s.encryption_key.is_empty(),
            updated_at: Some(s.updated_at),
        },
        None => EklaimSettings {
            configured: false,
            enabled: false,
            url: String::new(),
            coder_nik: String::new(),
            tariff_code: String::new(),
            has_key: false,
            updated_at: None,
        },
    }
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &EklaimSettingsInput,
) -> AppResult<EklaimSettings> {
    p.require(FacilityId(facility), codes::EKLAIM_MANAGE)?;
    let url = validate::required("url", &input.url, 300)?;
    eklaim::check_url(&url).map_err(|_| AppError::invalid("url", "claim.url_invalid"))?;
    let coder_nik = validate::required("coder_nik", &input.coder_nik, 16)?;
    if coder_nik.len() != 16 || !coder_nik.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::invalid("coder_nik", "claim.coder_nik_invalid"));
    }
    let tariff_code =
        validate::required("tariff_code", &input.tariff_code, 2)?.to_ascii_uppercase();
    if tariff_code.len() != 2 || !tariff_code.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(AppError::invalid(
            "tariff_code",
            "claim.tariff_code_invalid",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_setting(&mut tx, facility).await?;
    let key = match input
        .encryption_key
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        Some(hex_key) => {
            eklaim::parse_key(hex_key)
                .map_err(|_| AppError::invalid("encryption_key", "claim.key_invalid"))?;
            app.cipher
                .encrypt(hex_key.to_ascii_lowercase().as_bytes(), &aad(facility))
        }
        None => old
            .map(|o| o.encryption_key)
            .ok_or(AppError::invalid("encryption_key", "common.required"))?,
    };
    let row = SettingRow {
        facility_id: facility,
        enabled: input.enabled,
        url,
        encryption_key: key,
        coder_nik,
        tariff_code,
        updated_at: OffsetDateTime::now_utc(),
    };
    repo::save_setting(&mut tx, &row, p.user_id.0).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "claim.setting.update",
        "facility",
    );
    r.resource_id = Some(facility.to_string());
    r.details = json!({ "enabled": row.enabled, "url": row.url });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(settings_dto(repo::get_setting(&mut tx, facility).await?))
}

struct Connection {
    client: eklaim::Client,
    coder_nik: String,
    tariff_code: String,
}

async fn connect(app: &App, facility: Uuid) -> AppResult<Connection> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::get_setting(&mut tx, facility)
        .await?
        .filter(|s| s.enabled)
        .ok_or(AppError::Conflict("claim.eklaim_not_configured"))?;
    drop(tx);
    let key_hex = app
        .cipher
        .decrypt(&s.encryption_key, &aad(facility))
        .ok()
        .and_then(|v| String::from_utf8(v).ok())
        .ok_or(AppError::Conflict("claim.key_unreadable"))?;
    let client = eklaim::Client::new(&EklaimConfig {
        url: s.url,
        key_hex,
    })
    .map_err(upstream)?;
    Ok(Connection {
        client,
        coder_nik: s.coder_nik,
        tariff_code: s.tariff_code,
    })
}

fn split(codes: &str) -> Vec<String> {
    codes
        .split('#')
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .collect()
}

fn claim_dto(r: ClaimRow) -> Claim {
    let tariffs = TariffCategory::ALL
        .iter()
        .filter_map(|c| {
            let amount = r.tariffs.get(c.as_str())?.as_str()?;
            Some(ClaimTariff {
                category: *c,
                amount: Decimal::from_str(amount).ok()?,
            })
        })
        .collect();
    Claim {
        id: r.id,
        visit_id: r.visit_id,
        patient_id: r.patient_id,
        patient_name: r.patient_name,
        mrn: r.mrn,
        sep_number: r.sep_number,
        card_number: r.card_number,
        care_kind: CareKind::parse(&r.care_kind).unwrap_or(CareKind::Outpatient),
        status: ClaimStatus::parse(&r.status).unwrap_or(ClaimStatus::Draft),
        admitted_on: r.admitted_on,
        discharged_on: r.discharged_on,
        care_class: r.care_class,
        discharge_status: r.discharge_status,
        dpjp_name: r.dpjp_name,
        diagnoses: split(&r.diagnoses),
        procedures: split(&r.procedures),
        tariffs,
        total: r.total,
        cbg_code: r.cbg_code,
        cbg_description: r.cbg_description,
        cbg_tariff: r.cbg_tariff,
        grouped_at: r.grouped_at,
        final_at: r.final_at,
        sent_at: r.sent_at,
    }
}

async fn period(tx: &mut Tx, facility: Uuid, q: &ClaimQuery) -> AppResult<(Date, Date)> {
    let today = core::facility_today(tx, facility).await?.0;
    let to = q.to.unwrap_or(today);
    let from = q.from.unwrap_or(to.replace_day(1).unwrap_or(to));
    if from > to {
        return Err(AppError::invalid("from", "claim.period_invalid"));
    }
    Ok((from, to))
}

/// Claims of a period, their totals by status, and the visits ready to
/// be claimed.
pub async fn overview(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ClaimQuery,
) -> AppResult<ClaimOverview> {
    p.require(FacilityId(facility), codes::CLAIM_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q).await?;
    let status = q.status.map(|s| s.as_str());
    let claims = repo::list(&mut tx, facility, status, from, to).await?;
    let totals = repo::totals(&mut tx, facility, from, to).await?;
    let candidates = repo::candidates(&mut tx, facility, from, to).await?;
    Ok(ClaimOverview {
        from,
        to,
        totals: ClaimStatus::ALL
            .iter()
            .map(|s| {
                let t = totals.iter().find(|t| t.0 == s.as_str());
                ClaimTotal {
                    status: *s,
                    count: t.map_or(0, |t| t.1),
                    total: t.map_or(Decimal::ZERO, |t| t.2),
                    cbg_tariff: t.map_or(Decimal::ZERO, |t| t.3),
                }
            })
            .collect(),
        claims: claims.into_iter().map(claim_dto).collect(),
        candidates: candidates
            .into_iter()
            .map(|c| ClaimCandidate {
                visit_id: c.visit_id,
                patient_name: c.patient_name,
                mrn: c.mrn,
                sep_number: c.sep_number,
                service: SepService::parse(&c.service).unwrap_or(SepService::Outpatient),
                day: c.day,
            })
            .collect(),
    })
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::get(&mut tx, facility, id)
        .await?
        .map(claim_dto)
        .ok_or(AppError::NotFound("claim.not_found"))
}

/// Prepares the claim of a visit from its record, or prepares it again
/// after the record changed. A final or sent claim is left as it is.
pub async fn prepare(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ClaimPrepareInput,
) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_CODE)?;
    let visit_id = input.visit_id;
    let mut tx = app.facility_tx(facility).await?;
    let v = visits::get(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    if Payer::parse(&v.payer) != Some(Payer::Bpjs) {
        return Err(AppError::Conflict("bpjs.visit_not_bpjs"));
    }
    if inpatient::origin_taken(&mut tx, facility, visit_id).await? {
        return Err(AppError::Conflict("claim.part_of_admission"));
    }
    let sep = bpjs::active_sep(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::Conflict("bpjs.sep_not_found"))?;
    let admission = inpatient::get_admission(&mut tx, facility, visit_id).await?;
    let (kind, admitted_on, discharged_on, entitled, discharge, dpjp_name) = match &admission {
        Some(a) => {
            let out = a
                .discharged_day
                .ok_or(AppError::Conflict("claim.not_discharged"))?;
            (
                CareKind::Inpatient,
                a.admitted_day,
                out,
                a.entitled_class.as_deref().and_then(EntitledClass::parse),
                a.discharge_kind.as_deref().and_then(DischargeKind::parse),
                a.attending_name.clone(),
            )
        }
        None => {
            if VisitStatus::parse(&v.status) != Some(VisitStatus::Finished) {
                return Err(AppError::Conflict("claim.visit_not_finished"));
            }
            (
                CareKind::Outpatient,
                v.visit_date,
                v.visit_date,
                None,
                None,
                v.practitioner_name.clone().unwrap_or_default(),
            )
        }
    };
    let diagnoses: Vec<String> = emr::diagnoses_of_visit(&mut tx, facility, visit_id)
        .await?
        .into_iter()
        .filter(|d| d.removed_at.is_none())
        .map(|d| d.code)
        .collect();
    if diagnoses.is_empty() {
        return Err(AppError::Conflict("claim.diagnosis_missing"));
    }
    let procedures: Vec<String> = emr::procedures_of_visit(&mut tx, facility, visit_id)
        .await?
        .into_iter()
        .filter(|d| d.removed_at.is_none())
        .flat_map(|d| std::iter::repeat_n(d.code, d.quantity.max(1) as usize))
        .collect();
    // Charges of the visit, and of the visit the patient was admitted
    // from, which is claimed with the admission.
    let mut sums: BTreeMap<&'static str, Decimal> = BTreeMap::new();
    let mut visits_charged = vec![v];
    if let Some(origin) = admission.as_ref().and_then(|a| a.origin_visit_id)
        && let Some(o) = visits::get(&mut tx, facility, origin).await?
    {
        visits_charged.push(o);
    }
    for charged in &visits_charged {
        let (lines, _) = billing::charges(&mut tx, facility, charged).await?;
        for l in lines {
            let kind = LineKind::parse(&l.kind).unwrap_or(LineKind::Procedure);
            *sums
                .entry(TariffCategory::of_line(kind).as_str())
                .or_default() += l.amount;
        }
    }
    let total: Decimal = sums.values().copied().sum();
    let tariffs: Map<String, Value> = sums
        .iter()
        .map(|(c, a)| ((*c).to_owned(), Value::String(a.round_dp(2).to_string())))
        .collect();
    let v = &visits_charged[0];
    let data = ClaimData {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        patient_id: v.patient_id,
        sep_number: sep.number.clone(),
        card_number: sep.card_number.clone(),
        care_kind: kind.as_str().to_owned(),
        admitted_on,
        discharged_on,
        care_class: domain::care_class(kind, entitled).into(),
        discharge_status: domain::discharge_status(discharge).into(),
        dpjp_name,
        diagnoses: diagnoses.join("#"),
        procedures: procedures.join("#"),
        tariffs: Value::Object(tariffs),
        total,
        created_by: p.user_id.0,
    };
    let id = repo::save_data(&mut tx, &data)
        .await?
        .ok_or(AppError::Conflict("claim.claim_final"))?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "claim.claim.prepare",
        "claim",
    );
    r.resource_id = Some(id.to_string());
    r.details = json!({ "visit": visit_id, "sep": sep.number });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    get(app, p, facility, id).await
}

async fn load(app: &App, facility: Uuid, id: Uuid) -> AppResult<ClaimRow> {
    let mut tx = app.facility_tx(facility).await?;
    repo::get(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("claim.not_found"))
}

fn eklaim_tariffs(r: &ClaimRow) -> Value {
    let map: Map<String, Value> = TariffCategory::ALL
        .iter()
        .map(|c| {
            let amount = r
                .tariffs
                .get(c.as_str())
                .and_then(Value::as_str)
                .unwrap_or("0");
            (c.eklaim_key().to_owned(), Value::String(amount.to_owned()))
        })
        .collect();
    Value::Object(map)
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Registers the claim in E-Klaim when it is not there yet, sends its data
/// and runs the grouper.
pub async fn group(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_CODE)?;
    let r = load(app, facility, id).await?;
    match ClaimStatus::parse(&r.status) {
        Some(ClaimStatus::Draft | ClaimStatus::Grouped) => {}
        _ => return Err(AppError::Conflict("claim.claim_final")),
    }
    let c = connect(app, facility).await?;
    if !r.registered {
        let gender =
            domain::gender(&r.sex).ok_or(AppError::Conflict("claim.patient_sex_unknown"))?;
        c.client
            .call(
                "new_claim",
                json!({
                    "nomor_kartu": r.card_number,
                    "nomor_sep": r.sep_number,
                    "nomor_rm": r.mrn,
                    "nama_pasien": r.patient_name,
                    "tgl_lahir": format!("{} 00:00:00", r.birth_date),
                    "gender": gender.to_string(),
                }),
            )
            .await
            .map_err(upstream)?;
        let mut tx = app.facility_tx(facility).await?;
        repo::set_registered(&mut tx, facility, id).await?;
        tx.commit().await?;
    }
    let kind = CareKind::parse(&r.care_kind).unwrap_or(CareKind::Outpatient);
    c.client
        .call(
            "set_claim_data",
            json!({
                "nomor_sep": r.sep_number,
                "nomor_kartu": r.card_number,
                "tgl_masuk": format!("{} 00:00:00", r.admitted_on),
                "tgl_pulang": format!("{} 00:00:00", r.discharged_on),
                "jenis_rawat": kind.eklaim_code().to_string(),
                "kelas_rawat": r.care_class.to_string(),
                "discharge_status": r.discharge_status.to_string(),
                "diagnosa": domain::join_codes(r.diagnoses.split('#').filter(|c| !c.is_empty())),
                "procedure": domain::join_codes(r.procedures.split('#').filter(|c| !c.is_empty())),
                "tarif_rs": eklaim_tariffs(&r),
                "tarif_poli_eks": "0",
                "nama_dokter": r.dpjp_name,
                "kode_tarif": c.tariff_code,
                "payor_id": "3",
                "payor_cd": "JKN",
                "cob_cd": "#",
                "coder_nik": c.coder_nik,
            }),
        )
        .await
        .map_err(upstream)?;
    let answer = c
        .client
        .call(
            "grouper",
            json!({ "nomor_sep": r.sep_number, "stage": "1" }),
        )
        .await
        .map_err(upstream)?;
    let cbg = &answer["cbg"];
    let code = text(&cbg["code"]).ok_or(AppError::Conflict("claim.eklaim_answer_invalid"))?;
    let description = text(&cbg["description"]).unwrap_or_default();
    let tariff = text(&cbg["tariff"])
        .or_else(|| text(&answer["tarif_alt"]))
        .and_then(|t| Decimal::from_str(&t).ok())
        .ok_or(AppError::Conflict("claim.eklaim_answer_invalid"))?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::set_grouped(
        &mut tx,
        facility,
        id,
        r.updated_at,
        &code,
        &description,
        tariff,
    )
    .await?
    {
        // Prepared again while E-Klaim was grouping: the new data has to be
        // grouped instead.
        return Err(AppError::Conflict("claim.changed"));
    }
    let mut a = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "claim.claim.group",
        "claim",
    );
    a.resource_id = Some(id.to_string());
    a.details = json!({ "sep": r.sep_number, "cbg": code, "tariff": tariff.to_string() });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    get(app, p, facility, id).await
}

pub async fn finalise(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_SUBMIT)?;
    let r = load(app, facility, id).await?;
    if ClaimStatus::parse(&r.status) != Some(ClaimStatus::Grouped) {
        return Err(AppError::Conflict("claim.not_grouped"));
    }
    let c = connect(app, facility).await?;
    c.client
        .call(
            "claim_final",
            json!({ "nomor_sep": r.sep_number, "coder_nik": c.coder_nik }),
        )
        .await
        .map_err(upstream)?;
    step(app, meta, p, facility, &r, Step::Finalise).await
}

/// Opens a final claim for changes again, in E-Klaim and here.
pub async fn reopen(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_SUBMIT)?;
    let r = load(app, facility, id).await?;
    if ClaimStatus::parse(&r.status) != Some(ClaimStatus::Final) {
        return Err(AppError::Conflict("claim.not_final"));
    }
    let c = connect(app, facility).await?;
    c.client
        .call("reedit_claim", json!({ "nomor_sep": r.sep_number }))
        .await
        .map_err(upstream)?;
    step(app, meta, p, facility, &r, Step::Reopen).await
}

/// Sends a final claim to BPJS Kesehatan through E-Klaim.
pub async fn send(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Claim> {
    p.require(FacilityId(facility), codes::CLAIM_SUBMIT)?;
    let r = load(app, facility, id).await?;
    if ClaimStatus::parse(&r.status) != Some(ClaimStatus::Final) {
        return Err(AppError::Conflict("claim.not_final"));
    }
    let c = connect(app, facility).await?;
    c.client
        .call(
            "send_claim_individual",
            json!({ "nomor_sep": r.sep_number }),
        )
        .await
        .map_err(upstream)?;
    step(app, meta, p, facility, &r, Step::Send).await
}

#[derive(Clone, Copy)]
enum Step {
    Finalise,
    Reopen,
    Send,
}

/// Records a status change E-Klaim accepted, with its audit entry.
async fn step(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    r: &ClaimRow,
    step: Step,
) -> AppResult<Claim> {
    let mut tx = app.facility_tx(facility).await?;
    let by = p.user_id.0;
    let (done, action) = match step {
        Step::Finalise => (
            repo::set_final(&mut tx, facility, r.id, by).await?,
            "claim.claim.finalise",
        ),
        Step::Reopen => (
            repo::set_reopened(&mut tx, facility, r.id).await?,
            "claim.claim.reopen",
        ),
        Step::Send => (
            repo::set_sent(&mut tx, facility, r.id, by).await?,
            "claim.claim.send",
        ),
    };
    if !done {
        return Err(AppError::Conflict("claim.changed"));
    }
    let mut a = audit(meta, Some(by), Some(facility), action, "claim");
    a.resource_id = Some(r.id.to_string());
    a.details = json!({ "sep": r.sep_number });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    tx.commit().await?;
    get(app, p, facility, r.id).await
}
