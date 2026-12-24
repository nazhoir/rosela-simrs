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
}

fn at(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap_or_default()
}

fn num(d: Decimal) -> Value {
    d.normalize()
        .to_string()
        .parse::<f64>()
        .map(Value::from)
        .unwrap_or(Value::Null)
}

fn entry(full_url: &str, resource: Value) -> Value {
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

fn urn() -> String {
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

/// The transaction bundle of one visit. Entries refer to each other by
/// `urn:uuid` until SATUSEHAT gives them ids.
pub fn bundle(v: &Visit) -> Value {
    let encounter_ref = urn();
    let conditions: Vec<(String, &Diagnosis)> = v.diagnoses.iter().map(|d| (urn(), d)).collect();
    let mut entries = Vec::new();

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
    entries.push(entry(
        &encounter_ref,
        json!({
            "resourceType": "Encounter",
            "identifier": [{
                "system": format!("http://sys-ids.kemkes.go.id/encounter/{}", v.organization_id),
                "value": v.visit_id.to_string()
            }],
            "status": "finished",
            "class": {
                "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
                "code": "AMB", "display": "ambulatory"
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
        }),
    ));

    for (r, d) in &conditions {
        entries.push(entry(
            r,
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
                "encounter": { "reference": encounter_ref }
            }),
        ));
    }

    if let Some(x) = &v.vitals {
        let when = x.recorded_at.unwrap_or(v.started_at);
        let mut add = |code: (&str, &str), value: Option<Value>, unit: &str| {
            if let Some(value) = value {
                entries.push(entry(
                    &urn(),
                    observation(v, &encounter_ref, when, code, value, unit),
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
    }

    for p in &v.procedures {
        entries.push(entry(
            &urn(),
            json!({
                "resourceType": "Procedure",
                "status": "completed",
                "code": { "coding": [{ "system": ICD9CM, "code": p.code, "display": p.display }] },
                "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
                "encounter": { "reference": encounter_ref },
                "performedPeriod": { "start": at(v.started_at), "end": at(v.finished_at) },
                "performer": [{ "actor": {
                    "reference": format!("Practitioner/{}", v.practitioner_ihs),
                    "display": v.practitioner_name
                } }]
            }),
        ));
    }

    for m in &v.medications {
        let med = urn();
        entries.push(entry(
            &med,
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
            }),
        ));
        entries.push(entry(
            &urn(),
            json!({
                "resourceType": "MedicationRequest",
                "status": "completed",
                "intent": "order",
                "medicationReference": { "reference": med, "display": m.name },
                "subject": { "reference": format!("Patient/{}", v.patient_ihs), "display": v.patient_name },
                "encounter": { "reference": encounter_ref },
                "authoredOn": at(v.finished_at),
                "requester": {
                    "reference": format!("Practitioner/{}", v.practitioner_ihs),
                    "display": v.practitioner_name
                },
                "dosageInstruction": [{ "text": format!("{}, {}", m.dose, m.frequency) }],
                "dispenseRequest": { "quantity": { "value": num(m.quantity), "unit": m.unit } }
            }),
        ));
    }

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
        }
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
