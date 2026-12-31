// SPDX-License-Identifier: AGPL-3.0-or-later
//! Maps a finished outpatient visit to one FHIR R4 transaction bundle for
//! SATUSEHAT: Encounter, Condition (ICD-10), vital sign Observation (LOINC,
//! UCUM), Procedure (ICD-9-CM) and, for drugs with a KFA code, Medication
//! and MedicationRequest.
//!
//! The shapes follow the SATUSEHAT outpatient guide. Check every change
//! against the SATUSEHAT development environment before production.

use rust_decimal::Decimal;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

pub const ICD10: &str = "http://hl7.org/fhir/sid/icd-10";
pub const ICD9CM: &str = "http://hl7.org/fhir/sid/icd-9-cm";
pub const LOINC: &str = "http://loinc.org";
pub const UCUM: &str = "http://unitsofmeasure.org";
pub const KFA: &str = "http://sys-ids.kemkes.go.id/kfa";

#[derive(Debug, Clone)]
pub struct Diagnosis {
    pub code: String,
    pub display: String,
    pub primary: bool,
}

#[derive(Debug, Clone)]
pub struct Procedure {
    pub code: String,
    pub display: String,
}

#[derive(Debug, Clone, Default)]
pub struct Vitals {
    pub recorded_at: Option<OffsetDateTime>,
    pub systolic: Option<i16>,
    pub diastolic: Option<i16>,
    pub pulse: Option<i16>,
    pub respiratory_rate: Option<i16>,
    pub temperature: Option<Decimal>,
    pub oxygen_saturation: Option<i16>,
    pub weight: Option<Decimal>,
    pub height: Option<Decimal>,
}

#[derive(Debug, Clone)]
pub struct Medication {
    pub kfa_code: String,
    pub name: String,
    pub dose: String,
    pub frequency: String,
    pub quantity: Decimal,
    pub unit: String,
}

/// Everything one bundle needs, already resolved to SATUSEHAT ids.
#[derive(Debug, Clone)]
pub struct Visit {
    pub visit_id: Uuid,
    pub organization_id: String,
    pub patient_ihs: String,
    pub patient_name: String,
    pub practitioner_ihs: String,
    pub practitioner_name: String,
    pub location_id: String,
    pub unit_name: String,
    pub arrived_at: OffsetDateTime,
    pub started_at: OffsetDateTime,
    pub finished_at: OffsetDateTime,
    pub diagnoses: Vec<Diagnosis>,
    pub procedures: Vec<Procedure>,
    pub vitals: Option<Vitals>,
    pub medications: Vec<Medication>,
    /// The Encounter class: ambulatory, emergency or inpatient.
    pub class: EncounterClass,
    /// For an emergency visit or an inpatient stay: the HL7 discharge
    /// disposition code and display.
    pub discharge_disposition: Option<(&'static str, &'static str)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncounterClass {
    Ambulatory,
    Emergency,
    Inpatient,
}

impl EncounterClass {
    fn code(self) -> (&'static str, &'static str) {
        match self {
            EncounterClass::Ambulatory => ("AMB", "ambulatory"),
            EncounterClass::Emergency => ("EMER", "emergency"),
            EncounterClass::Inpatient => ("IMP", "inpatient encounter"),
        }
    }
}

pub(crate) fn at(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

pub(crate) fn num(d: Decimal) -> Value {
    d.normalize()
        .to_string()
        .parse::<f64>()
        .map(Value::from)
        .unwrap_or(Value::Null)
}

pub(crate) fn entry(full_url: &str, resource: Value) -> Value {
    let kind = resource["resourceType"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    json!({
        "fullUrl": full_url,
        "resource": resource,
        "request": { "method": "POST", "url": kind }
    })
}

pub(crate) fn urn() -> String {
    format!("urn:uuid:{}", Uuid::new_v4())
}

/// One vital sign: LOINC code and display, value and UCUM unit.
fn observation(
    v: &Visit,
    encounter: &str,
    when: OffsetDateTime,
    (code, display): (&str, &str),
    value: Value,
    unit: &str,
) -> Value {
    json!({
        "resourceType": "Observation",
        "status": "final",
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/observation-category",
            "code": "vital-signs", "display": "Vital Signs"
        }] }],
        "code": { "coding": [{ "system": LOINC, "code": code, "display": display }] },
        "subject": { "reference": format!("Patient/{}", v.patient_ihs) },
        "performer": [{ "reference": format!("Practitioner/{}", v.practitioner_ihs) }],
        "encounter": { "reference": encounter },
        "effectiveDateTime": at(when),
        "issued": at(when),
        "valueQuantity": { "value": value, "unit": unit, "system": UCUM, "code": unit }
    })
}

fn encounter(v: &Visit, conditions: &[(String, &Diagnosis)]) -> Value {
    let diagnosis: Vec<Value> = conditions
        .iter()
        .enumerate()
        .map(|(rank, (r, d))| {
            json!({
                "condition": { "reference": r, "display": d.display },
                "use": { "coding": [{
                    "system": "http://terminology.hl7.org/CodeSystem/diagnosis-role",
                    "code": "DD", "display": "Discharge diagnosis"
                }] },
                "rank": rank + 1
            })
        })
        .collect();
    let class = v.class.code();
    let mut encounter = json!({
        "resourceType": "Encounter",
        "identifier": [{
            "system": format!("http://sys-ids.kemkes.go.id/encounter/{}", v.organization_id),
            "value": v.visit_id.to_string()
        }],
        "status": "finished",
        "class": {
            "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
            "code": class.0, "display": class.1
        },
        "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
        "participant": [{
            "type": [{ "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/v3-ParticipationType",
                "code": "ATND", "display": "attender"
            }] }],
            "individual": {
                "reference": format!("Practitioner/{}", v.practitioner_ihs),
                "display": v.practitioner_name
            }
        }],
        "period": { "start": at(v.arrived_at), "end": at(v.finished_at) },
        "location": [{ "location": {
            "reference": format!("Location/{}", v.location_id), "display": v.unit_name
        } }],
        "diagnosis": diagnosis,
        "statusHistory": [
            { "status": "arrived", "period": { "start": at(v.arrived_at), "end": at(v.started_at) } },
            { "status": "in-progress", "period": { "start": at(v.started_at), "end": at(v.finished_at) } },
            { "status": "finished", "period": { "start": at(v.finished_at), "end": at(v.finished_at) } }
        ],
        "serviceProvider": { "reference": format!("Organization/{}", v.organization_id) }
    });
    if let Some((code, display)) = v.discharge_disposition {
        encounter["hospitalization"] = json!({ "dischargeDisposition": { "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/discharge-disposition",
            "code": code, "display": display
        }] } });
    }
    encounter
}

fn condition(v: &Visit, encounter: &str, d: &Diagnosis) -> Value {
    json!({
        "resourceType": "Condition",
        "clinicalStatus": { "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/condition-clinical",
            "code": "active", "display": "Active"
        }] },
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/condition-category",
            "code": "encounter-diagnosis", "display": "Encounter Diagnosis"
        }] }],
        "code": { "coding": [{ "system": ICD10, "code": d.code, "display": d.display }] },
        "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
        "encounter": { "reference": encounter }
    })
}

/// One Observation per vital sign that was measured.
fn vital_signs(v: &Visit, encounter: &str, x: &Vitals) -> Vec<Value> {
    let mut entries = Vec::new();
    let when = x.recorded_at.unwrap_or(v.started_at);
    let mut add = |code: (&str, &str), value: Option<Value>, unit: &str| {
        if let Some(value) = value {
            entries.push(entry(
                &urn(),
                observation(v, encounter, when, code, value, unit),
            ));
        }
    };
    add(
        ("8480-6", "Systolic blood pressure"),
        x.systolic.map(Value::from),
        "mm[Hg]",
    );
    add(
        ("8462-4", "Diastolic blood pressure"),
        x.diastolic.map(Value::from),
        "mm[Hg]",
    );
    add(("8867-4", "Heart rate"), x.pulse.map(Value::from), "/min");
    add(
        ("9279-1", "Respiratory rate"),
        x.respiratory_rate.map(Value::from),
        "/min",
    );
    add(
        ("8310-5", "Body temperature"),
        x.temperature.map(num),
        "Cel",
    );
    add(
        (
            "59408-5",
            "Oxygen saturation in Arterial blood by Pulse oximetry",
        ),
        x.oxygen_saturation.map(Value::from),
        "%",
    );
    add(("29463-7", "Body weight"), x.weight.map(num), "kg");
    add(("8302-2", "Body height"), x.height.map(num), "cm");
    entries
}

fn procedure(v: &Visit, encounter: &str, p: &Procedure) -> Value {
    json!({
        "resourceType": "Procedure",
        "status": "completed",
        "code": { "coding": [{ "system": ICD9CM, "code": p.code, "display": p.display }] },
        "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
        "encounter": { "reference": encounter },
        "performedPeriod": { "start": at(v.started_at), "end": at(v.finished_at) },
        "performer": [{ "actor": {
            "reference": format!("Practitioner/{}", v.practitioner_ihs),
            "display": v.practitioner_name
        } }]
    })
}

pub(crate) fn medication(m: &Medication) -> Value {
    json!({
        "resourceType": "Medication",
        "meta": { "profile": ["https://fhir.kemkes.go.id/r4/StructureDefinition/Medication"] },
        "code": { "coding": [{ "system": KFA, "code": m.kfa_code, "display": m.name }] },
        "status": "active",
        "extension": [{
            "url": "https://fhir.kemkes.go.id/r4/StructureDefinition/MedicationType",
            "valueCodeableConcept": { "coding": [{
                "system": "http://terminology.kemkes.go.id/CodeSystem/medication-type",
                "code": "NC", "display": "Non-compound"
            }] }
        }]
    })
}

fn medication_request(v: &Visit, encounter: &str, medication: &str, m: &Medication) -> Value {
    json!({
        "resourceType": "MedicationRequest",
        "status": "completed",
        "intent": "order",
        "medicationReference": { "reference": medication, "display": m.name },
        "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
        "encounter": { "reference": encounter },
        "authoredOn": at(v.finished_at),
        "requester": {
            "reference": format!("Practitioner/{}", v.practitioner_ihs),
            "display": v.practitioner_name
        },
        "dosageInstruction": [{ "text": format!("{}, {}", m.dose, m.frequency) }],
        "dispenseRequest": { "quantity": { "value": num(m.quantity), "unit": m.unit } }
    })
}

/// The transaction bundle of one visit. Entries refer to each other by
/// `urn:uuid` until SATUSEHAT gives them ids.
pub fn bundle(v: &Visit) -> Value {
    let encounter_ref = urn();
    let conditions: Vec<(String, &Diagnosis)> = v.diagnoses.iter().map(|d| (urn(), d)).collect();
    let mut entries = vec![entry(&encounter_ref, encounter(v, &conditions))];
    for (r, d) in &conditions {
        entries.push(entry(r, condition(v, &encounter_ref, d)));
    }
    if let Some(x) = &v.vitals {
        entries.extend(vital_signs(v, &encounter_ref, x));
    }
    for p in &v.procedures {
        entries.push(entry(&urn(), procedure(v, &encounter_ref, p)));
    }
    for m in &v.medications {
        let med = urn();
        entries.push(entry(&med, medication(m)));
        entries.push(entry(
            &urn(),
            medication_request(v, &encounter_ref, &med, m),
        ));
    }
    json!({ "resourceType": "Bundle", "type": "transaction", "entry": entries })
}

// ----- diagnostic reports ------------------------------------------------------------

/// One examination of a report: a laboratory test or a radiology study.
#[derive(Debug, Clone)]
pub struct ReportItem {
    /// LOINC code, when the facility filled it in.
    pub loinc: Option<String>,
    pub name: String,
    /// A number with its UCUM unit, or text.
    pub value: ReportValue,
    /// HL7 v2 interpretation code and display, for laboratory results.
    pub interpretation: Option<(&'static str, &'static str)>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ReportValue {
    Quantity(Decimal, Option<String>),
    Text(String),
}

/// A validated laboratory order or a reported radiology study, for a visit
/// whose Encounter is already in SATUSEHAT.
#[derive(Debug, Clone)]
pub struct Report {
    /// `LAB`, `MB`, `SP` or `RAD` (HL7 v2 diagnostic service section).
    pub category: &'static str,
    pub order_number: String,
    pub encounter_id: String,
    pub organization_id: String,
    pub patient_ihs: String,
    pub practitioner_ihs: String,
    pub ordered_at: OffsetDateTime,
    pub collected_at: Option<OffsetDateTime>,
    pub issued_at: OffsetDateTime,
    /// The specimen's SNOMED CT code and display, for laboratory orders.
    pub specimen: Option<(&'static str, &'static str)>,
    pub items: Vec<ReportItem>,
    pub conclusion: Option<String>,
    /// A corrected report replaces one sent earlier.
    pub corrected: bool,
}

fn code_of(item: &ReportItem) -> Value {
    match &item.loinc {
        Some(code) => json!({ "coding": [{ "system": LOINC, "code": code, "display": item.name }],
                               "text": item.name }),
        None => json!({ "text": item.name }),
    }
}

impl Report {
    fn is_lab(&self) -> bool {
        self.category != "RAD"
    }

    fn subject(&self) -> Value {
        json!({ "reference": format!("Patient/{}", self.patient_ihs) })
    }

    fn encounter(&self) -> Value {
        json!({ "reference": format!("Encounter/{}", self.encounter_id) })
    }

    fn practitioner(&self) -> Value {
        json!({ "reference": format!("Practitioner/{}", self.practitioner_ihs) })
    }

    fn organization(&self) -> Value {
        json!({ "reference": format!("Organization/{}", self.organization_id) })
    }

    fn status(&self) -> &'static str {
        if self.corrected { "corrected" } else { "final" }
    }

    fn collected_at(&self) -> OffsetDateTime {
        self.collected_at.unwrap_or(self.issued_at)
    }

    /// The names of the examinations, for display.
    fn names(&self) -> String {
        let names: Vec<&str> = self.items.iter().map(|i| i.name.as_str()).collect();
        names.join(", ")
    }
}

fn service_request(x: &Report) -> Value {
    json!({
        "resourceType": "ServiceRequest",
        "identifier": [{
            "system": format!("http://sys-ids.kemkes.go.id/servicerequest/{}", x.organization_id),
            "value": x.order_number
        }],
        "status": "completed",
        "intent": "order",
        "category": [{ "coding": [{ "system": "http://snomed.info/sct",
            "code": if x.is_lab() { "108252007" } else { "363679005" },
            "display": if x.is_lab() { "Laboratory procedure" } else { "Imaging" } }] }],
        "code": { "coding": x.items.iter().filter_map(|i| i.loinc.as_ref().map(|c| json!({
            "system": LOINC, "code": c, "display": i.name }))).collect::<Vec<_>>(),
            "text": x.names() },
        "subject": x.subject(),
        "encounter": x.encounter(),
        "occurrenceDateTime": at(x.ordered_at),
        "authoredOn": at(x.ordered_at),
        "requester": x.practitioner(),
        "performer": [x.organization()]
    })
}

fn specimen(x: &Report, request_ref: &str, (code, display): (&str, &str)) -> Value {
    json!({
        "resourceType": "Specimen",
        "identifier": [{
            "system": format!("http://sys-ids.kemkes.go.id/specimen/{}", x.organization_id),
            "value": x.order_number
        }],
        "status": "available",
        "type": { "coding": [{ "system": "http://snomed.info/sct", "code": code, "display": display }] },
        "subject": x.subject(),
        "request": [{ "reference": request_ref }],
        "collection": { "collectedDateTime": at(x.collected_at()) },
        "receivedTime": at(x.collected_at())
    })
}

/// The result of one examination.
fn report_observation(
    x: &Report,
    item: &ReportItem,
    request_ref: &str,
    specimen_ref: &str,
) -> Value {
    let mut obs = json!({
        "resourceType": "Observation",
        "status": x.status(),
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/observation-category",
            "code": if x.is_lab() { "laboratory" } else { "imaging" },
            "display": if x.is_lab() { "Laboratory" } else { "Imaging" }
        }] }],
        "code": code_of(item),
        "subject": x.subject(),
        "encounter": x.encounter(),
        "performer": [x.practitioner(), x.organization()],
        "basedOn": [{ "reference": request_ref }],
        "effectiveDateTime": at(x.collected_at()),
        "issued": at(x.issued_at)
    });
    if x.specimen.is_some() {
        obs["specimen"] = json!({ "reference": specimen_ref });
    }
    match &item.value {
        ReportValue::Quantity(v, unit) => {
            obs["valueQuantity"] = match unit {
                Some(u) => json!({ "value": num(*v), "unit": u, "system": UCUM, "code": u }),
                None => json!({ "value": num(*v) }),
            };
        }
        ReportValue::Text(t) => obs["valueString"] = json!(t),
    }
    if let Some((code, display)) = item.interpretation {
        obs["interpretation"] = json!([{ "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation",
                "code": code, "display": display }] }]);
    }
    if let Some(reference) = &item.reference {
        obs["referenceRange"] = json!([{ "text": reference }]);
    }
    obs
}

fn diagnostic_report(
    x: &Report,
    results: &[Value],
    request_ref: &str,
    specimen_ref: &str,
) -> Value {
    let mut report = json!({
        "resourceType": "DiagnosticReport",
        "identifier": [{
            "system": format!(
                "http://sys-ids.kemkes.go.id/diagnostic/{}/{}",
                x.organization_id,
                if x.is_lab() { "lab" } else { "rad" }
            ),
            "value": x.order_number
        }],
        "status": x.status(),
        "category": [{ "coding": [{
            "system": "http://terminology.hl7.org/CodeSystem/v2-0074",
            "code": x.category,
            "display": match x.category {
                "MB" => "Microbiology",
                "SP" => "Surgical Pathology",
                "RAD" => "Radiology",
                _ => "Laboratory",
            }
        }] }],
        "code": { "text": x.names() },
        "subject": x.subject(),
        "encounter": x.encounter(),
        "effectiveDateTime": at(x.collected_at()),
        "issued": at(x.issued_at),
        "performer": [x.practitioner(), x.organization()],
        "basedOn": [{ "reference": request_ref }],
        "result": results
    });
    if x.specimen.is_some() {
        report["specimen"] = json!([{ "reference": specimen_ref }]);
    }
    if let Some(c) = &x.conclusion {
        report["conclusion"] = json!(c);
    }
    report
}

/// ServiceRequest, Specimen (laboratory), one Observation per item and the
/// DiagnosticReport, as one transaction bundle.
pub fn report_bundle(r: &Report) -> Value {
    let request_ref = urn();
    let specimen_ref = urn();
    let mut entries = vec![entry(&request_ref, service_request(r))];
    if let Some(kind) = r.specimen {
        entries.push(entry(&specimen_ref, specimen(r, &request_ref, kind)));
    }
    let mut results = Vec::new();
    for item in &r.items {
        let full = urn();
        results.push(json!({ "reference": full }));
        entries.push(entry(
            &full,
            report_observation(r, item, &request_ref, &specimen_ref),
        ));
    }
    let report = diagnostic_report(r, &results, &request_ref, &specimen_ref);
    entries.push(entry(&urn(), report));
    json!({ "resourceType": "Bundle", "type": "transaction", "entry": entries })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn visit() -> Visit {
        let t = OffsetDateTime::from_unix_timestamp(1_798_000_000).unwrap();
        Visit {
            visit_id: Uuid::nil(),
            organization_id: "ORG1".into(),
            patient_ihs: "P1".into(),
            patient_name: "Contoh".into(),
            practitioner_ihs: "N1".into(),
            practitioner_name: "dr. Contoh".into(),
            location_id: "L1".into(),
            unit_name: "Poli Umum".into(),
            arrived_at: t,
            started_at: t + time::Duration::minutes(20),
            finished_at: t + time::Duration::minutes(35),
            diagnoses: vec![Diagnosis {
                code: "J06.9".into(),
                display: "Acute upper respiratory infection, unspecified".into(),
                primary: true,
            }],
            procedures: vec![Procedure {
                code: "96.04".into(),
                display: "Insertion of endotracheal tube".into(),
            }],
            vitals: Some(Vitals {
                systolic: Some(120),
                diastolic: Some(80),
                temperature: Some(Decimal::from_str("36.80").unwrap()),
                ..Vitals::default()
            }),
            medications: vec![Medication {
                kfa_code: "93001019".into(),
                name: "Paracetamol 500 mg".into(),
                dose: "1 tablet".into(),
                frequency: "3 x 1".into(),
                quantity: Decimal::from(10),
                unit: "tablet".into(),
            }],
            class: EncounterClass::Ambulatory,
            discharge_disposition: None,
        }
    }

    #[test]
    fn report_bundle_links_results_to_the_request() {
        let r = Report {
            category: "LAB",
            order_number: "LAB-2026-000001".into(),
            encounter_id: "enc-1".into(),
            organization_id: "100".into(),
            patient_ihs: "P1".into(),
            practitioner_ihs: "N1".into(),
            ordered_at: OffsetDateTime::UNIX_EPOCH,
            collected_at: None,
            issued_at: OffsetDateTime::UNIX_EPOCH,
            specimen: Some(("119297000", "Blood specimen")),
            items: vec![ReportItem {
                loinc: Some("718-7".into()),
                name: "Hemoglobin".into(),
                value: ReportValue::Quantity(Decimal::new(132, 1), Some("g/dL".into())),
                interpretation: Some(("N", "Normal")),
                reference: Some("12 - 16".into()),
            }],
            conclusion: None,
            corrected: false,
        };
        let b = report_bundle(&r);
        let entries = b["entry"].as_array().unwrap_or(&Vec::new()).clone();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["resource"]["resourceType"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(
            kinds,
            [
                "ServiceRequest",
                "Specimen",
                "Observation",
                "DiagnosticReport"
            ]
        );
        let request = entries[0]["fullUrl"].clone();
        assert_eq!(entries[2]["resource"]["basedOn"][0]["reference"], request);
        assert_eq!(entries[2]["resource"]["valueQuantity"]["value"], 13.2);
        assert_eq!(
            entries[3]["resource"]["result"][0]["reference"],
            entries[2]["fullUrl"]
        );
        assert_eq!(
            entries[3]["resource"]["encounter"]["reference"],
            "Encounter/enc-1"
        );
    }

    #[test]
    fn emergency_encounter_has_class_and_disposition() {
        let mut v = visit();
        v.class = EncounterClass::Emergency;
        v.discharge_disposition = Some(("other-hcf", "Other healthcare facility"));
        let b = bundle(&v);
        let enc = &b["entry"][0]["resource"];
        assert_eq!(enc["class"]["code"], "EMER");
        assert_eq!(
            enc["hospitalization"]["dischargeDisposition"]["coding"][0]["code"],
            "other-hcf"
        );
        let plain = bundle(&visit());
        assert!(
            plain["entry"][0]["resource"]
                .get("hospitalization")
                .is_none()
        );
    }

    #[test]
    fn bundle_links_entries_to_the_encounter() {
        let b = bundle(&visit());
        let entries = b["entry"].as_array().unwrap();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["resource"]["resourceType"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "Encounter",
                "Condition",
                "Observation",
                "Observation",
                "Observation",
                "Procedure",
                "Medication",
                "MedicationRequest"
            ]
        );
        let enc = entries[0]["fullUrl"].as_str().unwrap();
        assert!(enc.starts_with("urn:uuid:"));
        for e in &entries[1..] {
            let r = &e["resource"];
            if r["resourceType"] != "Medication" {
                assert_eq!(r["encounter"]["reference"], enc);
            }
            assert_eq!(e["request"]["method"], "POST");
        }
        assert_eq!(
            entries[0]["resource"]["diagnosis"][0]["condition"]["reference"],
            entries[1]["fullUrl"]
        );
        assert_eq!(entries[4]["resource"]["valueQuantity"]["value"], 36.8);
        assert_eq!(
            entries[7]["resource"]["medicationReference"]["reference"],
            entries[6]["fullUrl"]
        );
        assert_eq!(entries[0]["resource"]["class"]["code"], "AMB");
    }
}
