// SPDX-License-Identifier: AGPL-3.0-or-later
//! The medical record that goes to BPJS with the claim of a visit (e-RM of
//! Smart Klaim), and the SNOMED CT terms it carries.
//!
//! The record is put together from what is signed and final each time it is
//! looked at or sent. Nothing is typed again and no copy is kept; what BPJS
//! answered is.

use super::bpjs::upstream;
use super::bpjs_service::connect;
use super::{audit_for, lookup, validate};
use crate::bpjs_record::{
    Coded, Doctor, Facility, Finding, Medicine, Patient, Record, Report, Section, Term,
};
use crate::dto::{
    BpjsRecord, BpjsRecordPart, BpjsRecordPreview, BpjsRecordSection, PeriodQuery, SnomedQuery,
    SnomedTerm, SnomedTermInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::bpjs_record::{self as repo, RecordRow};
use rosela_db::repo::emr::NoteRow;
use rosela_db::repo::{audit, bpjs, core, emr, fhir, inpatient, pharmacy};
use rosela_domain::bpjs::{BpjsService, SentState, SepService, SnomedKind};
use rosela_domain::emr::PrescriptionStatus;
use rosela_domain::facility::FacilityTimeZone;
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::signa;
use rosela_domain::permission::codes;
use rosela_integrations::bpjs::Error as BpjsError;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

/// The most results and reports of one visit that are sent.
const MOST: i64 = 500;

fn dto(r: RecordRow) -> BpjsRecord {
    BpjsRecord {
        sep_id: r.sep_id,
        sep_number: r.sep_number,
        sep_date: r.sep_date,
        service: SepService::parse(&r.service).unwrap_or(SepService::Outpatient),
        visit_id: r.visit_id,
        patient_name: r.patient_name,
        mrn: r.mrn,
        finished: r.finished,
        state: r.state.as_deref().and_then(SentState::parse),
        message: r.message,
        sent_at: r.sent_at,
        sent_by_name: r.sent_by_name,
    }
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PeriodQuery,
) -> AppResult<Vec<BpjsRecord>> {
    p.require(FacilityId(facility), codes::CLAIM_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let days = lookup::period(&mut tx, facility, q.from, q.to, "finance.period_invalid").await?;
    let rows = repo::records(&mut tx, facility, None, Some(days)).await?;
    Ok(rows.into_iter().map(dto).collect())
}

async fn row(tx: &mut Tx, facility: Uuid, sep_id: Uuid) -> AppResult<RecordRow> {
    repo::records(tx, facility, Some(sep_id), None)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))
}

async fn terms(tx: &mut Tx, facility: Uuid, kind: SnomedKind) -> AppResult<HashMap<String, Term>> {
    Ok(repo::terms(tx, facility, kind.as_str())
        .await?
        .into_iter()
        .map(|(code, snomed, name)| (code, Term { code: snomed, name }))
        .collect())
}

/// The first text among signed notes, looking from the first or the last.
fn told<'a>(
    notes: impl Iterator<Item = &'a NoteRow>,
    part: impl Fn(&'a NoteRow) -> Option<&'a String>,
) -> Option<String> {
    notes
        .filter_map(part)
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .map(str::to_owned)
}

struct Loaded {
    row: RecordRow,
    record: Record,
    missing: Vec<&'static str>,
}

/// Puts the record of a visit together.
async fn load(tx: &mut Tx, facility: Uuid, sep_id: Uuid, viewer: Uuid) -> AppResult<Loaded> {
    let row = row(tx, facility, sep_id).await?;
    let visit = row.visit_id;
    let sep = bpjs::active_sep(tx, facility, visit)
        .await?
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))?;
    let ppk_code = match bpjs::services(tx, facility)
        .await?
        .into_iter()
        .find(|s| s.service == BpjsService::MedicalRecord.as_str())
        .and_then(|s| s.ppk_code)
    {
        Some(code) => code,
        None => bpjs::get_setting(tx, facility)
            .await?
            .map(|s| s.ppk_code)
            .unwrap_or_default(),
    };
    let site = core::get_facility(tx, facility)
        .await?
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))?;
    let person = fhir::patient(tx, facility, row.patient_id)
        .await?
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))?;
    let encounter = fhir::encounters(tx, facility, None, Some(visit), None, 1, 0)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("bpjs.sep_not_found"))?;
    let stay = inpatient::get_admission(tx, facility, visit).await?;
    let mut missing = Vec::new();

    let doctor_id = stay
        .as_ref()
        .map(|a| a.attending_id)
        .or(encounter.practitioner_id);
    let doctor = match doctor_id {
        Some(id) => core::get_employee(tx, facility, id).await?,
        None => None,
    };
    if doctor.as_ref().is_none_or(|d| d.nik.is_none()) {
        missing.push("bpjs.record_missing.doctor_nik");
    }
    if person.nik.is_none() {
        missing.push("bpjs.record_missing.patient_nik");
    }

    let known = terms(tx, facility, SnomedKind::Diagnosis).await?;
    let mut diagnoses: Vec<(bool, Coded)> = emr::diagnoses_of_visit(tx, facility, visit)
        .await?
        .into_iter()
        .filter(|d| d.removed_at.is_none())
        .map(|d| {
            let coded = Coded {
                id: d.id,
                term: known.get(&d.code).cloned(),
                code: d.code,
                name: d.display,
                at: d.recorded_at,
            };
            (d.kind == "primary", coded)
        })
        .collect();
    diagnoses.sort_by_key(|(main, _)| !main);
    let diagnoses: Vec<Coded> = diagnoses.into_iter().map(|(_, d)| d).collect();
    let known = terms(tx, facility, SnomedKind::Procedure).await?;
    let procedures: Vec<Coded> = emr::procedures_of_visit(tx, facility, visit)
        .await?
        .into_iter()
        .filter(|x| x.removed_at.is_none())
        .map(|x| Coded {
            id: x.id,
            term: known.get(&x.code).cloned(),
            code: x.code,
            name: x.display,
            at: x.recorded_at,
        })
        .collect();
    if diagnoses.is_empty() {
        missing.push("bpjs.record_missing.diagnosis");
    } else if diagnoses
        .iter()
        .chain(&procedures)
        .any(|c| c.term.is_none())
    {
        missing.push("bpjs.record_missing.snomed");
    }

    let mut medicines = Vec::new();
    for rx in emr::prescriptions_of_visit(tx, facility, visit).await? {
        if rx.status == PrescriptionStatus::Draft.as_str()
            || rx.status == PrescriptionStatus::Cancelled.as_str()
        {
            continue;
        }
        for item in emr::items_of(tx, facility, rx.id).await? {
            let drug = pharmacy::get_drug(tx, facility, item.drug_id).await?;
            let (times_a_day, each) = signa(&item.dose, &item.frequency);
            let instructions = [
                Some(item.dose.as_str()),
                Some(item.frequency.as_str()),
                item.instructions.as_deref(),
            ];
            medicines.push(Medicine {
                id: item.id,
                name: item.drug_name.clone(),
                kfa_code: drug.as_ref().and_then(|d| d.kfa_code.clone()),
                unit: drug.map(|d| d.unit).unwrap_or_default(),
                times_a_day,
                dose: each.normalize().to_string(),
                instructions: instructions
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", "),
                at: rx.submitted_at.unwrap_or(rx.created_at),
            });
        }
    }

    let reports = reports_of(tx, facility, visit).await?;

    // Another doctor's unsigned note is never shown; the viewer's own is.
    let notes: Vec<NoteRow> = emr::notes_of_visit(tx, facility, visit, viewer)
        .await?
        .into_iter()
        .filter(|n| n.signed_at.is_some() && n.replaced_by.is_none())
        .collect();
    if notes.is_empty() {
        missing.push("bpjs.record_missing.note");
    }
    let allergies = emr::allergies_of(tx, facility, row.patient_id).await?;
    let facts = Facts {
        notes: &notes,
        stay: stay.as_ref(),
        diagnoses: &diagnoses,
        procedures: &procedures,
        medicines: &medicines,
        reports: &reports,
        allergies: allergies.iter().map(|a| a.substance.clone()).collect(),
    };
    let sections = facts.sections();

    let zone = FacilityTimeZone::from_db(&site.time_zone);
    let hours = match zone {
        FacilityTimeZone::Wib => 7,
        FacilityTimeZone::Wita => 8,
        FacilityTimeZone::Wit => 9,
    };
    let now = OffsetDateTime::now_utc();
    let started_at = stay
        .as_ref()
        .map_or(encounter.registered_at, |a| a.admitted_at);
    let finished_at = stay
        .as_ref()
        .map_or(encounter.finished_at, |a| a.discharged_at)
        .unwrap_or(now);
    let record = Record {
        ppk_code,
        facility_code: site.code,
        sep_id,
        sep_number: row.sep_number.clone(),
        inpatient: row.service == SepService::Inpatient.as_str(),
        visit_id: visit,
        unit_name: encounter.unit_name,
        referral_number: sep.referral_number,
        died: encounter.discharge_kind.as_deref() == Some("died"),
        started_at,
        finished_at,
        offset: UtcOffset::from_hms(hours, 0, 0).unwrap_or(UtcOffset::UTC),
        facility: Facility {
            id: facility,
            name: site.name,
            address: site.address,
            regency: site.regency,
            province: site.province,
            phone: site.phone,
        },
        patient: Patient {
            id: person.id,
            mrn: person.mrn,
            nik: person.nik,
            card_number: sep.card_number,
            name: person.full_name,
            sex: person.sex,
            birth_date: person.birth_date,
            married: person.marital_status.map(|m| m == "married"),
            phone: person.phone,
            address: person.address,
            district: person.district,
            regency: person.regency,
            province: person.province,
        },
        doctor: doctor.map_or_else(
            || Doctor {
                id: Uuid::nil(),
                name: String::new(),
                nik: None,
            },
            |d| Doctor {
                id: d.id,
                name: d.full_name,
                nik: d.nik,
            },
        ),
        diagnoses,
        procedures,
        medicines,
        reports,
        sections,
        made_at: now,
    };
    Ok(Loaded {
        row,
        record,
        missing,
    })
}

/// Validated laboratory orders and reported radiology examinations.
async fn reports_of(tx: &mut Tx, facility: Uuid, visit: Uuid) -> AppResult<Vec<Report>> {
    let mut results: HashMap<Uuid, Vec<Finding>> = HashMap::new();
    for r in fhir::lab_results(tx, facility, None, Some(visit), None, MOST, 0).await? {
        let value = r
            .value_numeric
            .map(|n| n.normalize().to_string())
            .or(r.value_text)
            .unwrap_or_default();
        let text = format!("{value} {}", r.unit.unwrap_or_default());
        results.entry(r.order_id).or_default().push(Finding {
            id: r.id,
            name: r.test_name,
            loinc_code: r.loinc_code,
            text: text.trim().to_owned(),
            conclusion: (r.flag != "normal").then_some(r.flag),
        });
    }
    Ok(
        fhir::reports(tx, facility, None, Some(visit), None, None, MOST, 0)
            .await?
            .into_iter()
            .map(|r| {
                let radiology = r.kind == "radiology";
                Report {
                    findings: if radiology {
                        vec![Finding {
                            id: r.id,
                            name: r.name,
                            loinc_code: r.loinc_code,
                            text: r.findings.unwrap_or_default(),
                            conclusion: r.conclusion,
                        }]
                    } else {
                        results.remove(&r.id).unwrap_or_default()
                    },
                    id: r.id,
                    radiology,
                    at: r.issued_at,
                }
            })
            .collect(),
    )
}

/// What the summary is written from.
struct Facts<'a> {
    notes: &'a [NoteRow],
    stay: Option<&'a inpatient::AdmissionRow>,
    diagnoses: &'a [Coded],
    procedures: &'a [Coded],
    medicines: &'a [Medicine],
    reports: &'a [Report],
    allergies: Vec<String>,
}

impl Facts<'_> {
    fn sections(&self) -> Vec<Section> {
        let first = |part: fn(&NoteRow) -> Option<&String>| told(self.notes.iter(), part);
        let last = |part: fn(&NoteRow) -> Option<&String>| told(self.notes.iter().rev(), part);
        let names = |list: &[Coded]| {
            let all: Vec<String> = list
                .iter()
                .map(|c| format!("{} ({})", c.name, c.code))
                .collect();
            (!all.is_empty()).then(|| all.join("; "))
        };
        let medicines: Vec<String> = self
            .medicines
            .iter()
            .map(|m| format!("{}: {}", m.name, m.instructions))
            .collect();
        let findings: Vec<String> = self
            .reports
            .iter()
            .flat_map(|r| &r.findings)
            .map(|f| match &f.conclusion {
                Some(c) => format!("{}: {} ({c})", f.name, f.text),
                None => format!("{}: {}", f.name, f.text),
            })
            .collect();
        let list = |v: Vec<String>| (!v.is_empty()).then(|| v.join("; "));
        let stay = self.stay;
        [
            (
                (
                    "Reason for admission",
                    "29299-5",
                    "Reason for visit Narrative",
                ),
                stay.and_then(|s| s.admission_note.clone()),
            ),
            (
                (
                    "Admission diagnosis",
                    "42347-5",
                    "Admission diagnosis Narrative",
                ),
                stay.map(|s| s.admission_diagnosis.clone()),
            ),
            (
                ("Chief complaint", "10154-3", "Chief complaint Narrative"),
                first(|n| n.subjective.as_ref()),
            ),
            (
                ("Physical findings", "29545-1", "Physical findings"),
                first(|n| n.objective.as_ref()),
            ),
            (
                (
                    "Clinical course",
                    "8648-8",
                    "Hospital course in medical records narrative",
                ),
                stay.and_then(|s| s.hospital_course.clone())
                    .or_else(|| last(|n| n.assessment.as_ref())),
            ),
            (
                (
                    "Relevant diagnostic tests",
                    "30954-2",
                    "Relevant diagnostic tests/lab data",
                ),
                list(findings),
            ),
            (
                (
                    "Discharge diagnosis",
                    "11535-2",
                    "Hospital discharge Dx Narrative",
                ),
                names(self.diagnoses),
            ),
            (
                ("History of procedures", "47519-4", "History of Procedures"),
                names(self.procedures),
            ),
            (
                ("Medications", "10160-0", "History of medication use"),
                list(medicines),
            ),
            (
                (
                    "Known allergies",
                    "48765-2",
                    "Allergies and adverse reactions",
                ),
                list(self.allergies.clone()),
            ),
            (
                (
                    "Educations & Instructions",
                    "69730-0",
                    "Instructions at discharge",
                ),
                stay.and_then(|s| s.discharge_instructions.clone()),
            ),
            (
                ("Discharge condition", "89243-0", "Discharge condition"),
                stay.and_then(|s| s.discharge_condition.clone())
                    .map(|c| c.replace('_', " ")),
            ),
            (
                ("Plan of care", "18776-5", "Plan of care"),
                stay.and_then(|s| s.follow_up.clone())
                    .or_else(|| last(|n| n.plan.as_ref())),
            ),
        ]
        .into_iter()
        .filter_map(|((title, loinc, loinc_name), text)| {
            let text = text?.trim().to_owned();
            (!text.is_empty()).then_some(Section {
                title,
                loinc,
                loinc_name,
                text,
            })
        })
        .collect()
    }
}

pub async fn preview(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    sep_id: Uuid,
) -> AppResult<BpjsRecordPreview> {
    p.require(FacilityId(facility), codes::CLAIM_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let l = load(&mut tx, facility, sep_id, p.user_id.0).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        "claim.record.read",
        "visit",
        l.row.visit_id,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    let document = l.record.document();
    let mut parts: BTreeMap<String, u32> = BTreeMap::new();
    for e in document["entry"].as_array().into_iter().flatten() {
        if let Some(kind) = e["resource"]["resourceType"].as_str() {
            *parts.entry(kind.to_owned()).or_default() += 1;
        }
    }
    Ok(BpjsRecordPreview {
        record: dto(l.row),
        sections: l
            .record
            .sections
            .iter()
            .map(|s| BpjsRecordSection {
                title: s.title.to_owned(),
                text: s.text.clone(),
            })
            .collect(),
        parts: parts
            .into_iter()
            .map(|(resource, count)| BpjsRecordPart { resource, count })
            .collect(),
        missing: l.missing.into_iter().map(str::to_owned).collect(),
        document,
    })
}

/// Sends the record of a finished visit, or sends it again after it was
/// corrected; BPJS keeps the last one.
pub async fn send(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    sep_id: Uuid,
) -> AppResult<BpjsRecord> {
    p.require(FacilityId(facility), codes::CLAIM_SUBMIT)?;
    let mut tx = app.facility_tx(facility).await?;
    let l = load(&mut tx, facility, sep_id, p.user_id.0).await?;
    drop(tx);
    if !l.row.finished {
        return Err(AppError::Conflict("bpjs.record_visit_open"));
    }
    let stops = ["bpjs.record_missing.note", "bpjs.record_missing.diagnosis"];
    if l.missing.iter().any(|m| stops.contains(m)) {
        return Err(AppError::Conflict("bpjs.record_incomplete"));
    }
    let (client, ppk) = connect(app, facility, BpjsService::MedicalRecord).await?;
    let local = l.record.started_at.to_offset(l.record.offset);
    let body = json!({ "request": {
        "noSep": l.row.sep_number,
        "jnsPelayanan": if l.record.inpatient { "1" } else { "2" },
        "bulan": u8::from(local.month()).to_string(),
        "tahun": local.year().to_string(),
        "dataMR": client.pack_record(&ppk, &l.record.document().to_string()).map_err(upstream)?,
    } });
    let (state, message) = match client.post("eclaim/rekammedis/insert", &body).await {
        Ok(_) => (SentState::Sent, None),
        Err(BpjsError::Refused { message, .. }) => (
            SentState::Refused,
            Some(message.chars().take(500).collect::<String>()),
        ),
        Err(e) => return Err(upstream(e)),
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::save_state(
        &mut tx,
        facility,
        sep_id,
        state.as_str(),
        message.as_deref(),
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "claim.record.send",
        "visit",
        l.row.visit_id,
    );
    r.details = json!({ "sep": l.row.sep_number, "state": state.as_str() });
    audit::append(&mut tx, &r).await?;
    let out = row(&mut tx, facility, sep_id).await?;
    tx.commit().await?;
    Ok(dto(out))
}

// ----- SNOMED CT terms ------------------------------------------------------------------

pub async fn snomed_terms(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &SnomedQuery,
) -> AppResult<Vec<SnomedTerm>> {
    p.require(FacilityId(facility), codes::CLAIM_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(
        repo::codes_in_use(&mut tx, facility, q.kind.as_str(), q.without_term)
            .await?
            .into_iter()
            .map(|r| SnomedTerm {
                code: r.code,
                display: r.display,
                used: r.used,
                snomed_code: r.snomed_code,
                snomed_name: r.snomed_name,
            })
            .collect(),
    )
}

pub async fn set_snomed_term(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SnomedTermInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::CLAIM_CODE)?;
    let code = validate::required("code", &input.code, 20)?;
    let snomed = validate::optional("snomed_code", input.snomed_code.as_deref(), 18)?;
    let term = match &snomed {
        Some(c) => {
            if c.len() < 6 || !c.bytes().all(|b| b.is_ascii_digit()) {
                return Err(AppError::invalid("snomed_code", "bpjs.snomed_invalid"));
            }
            let name = input.snomed_name.as_deref().unwrap_or_default();
            Some((c.as_str(), validate::required("snomed_name", name, 300)?))
        }
        None => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::set_term(
        &mut tx,
        facility,
        input.kind.as_str(),
        &code,
        term.as_ref().map(|(c, n)| (*c, n.as_str())),
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "claim.snomed.set", "facility", facility);
    r.details = json!({ "kind": input.kind.as_str(), "code": code, "snomed": snomed });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
