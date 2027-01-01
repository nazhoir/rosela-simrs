// SPDX-License-Identifier: AGPL-3.0-or-later
//! The medical record of one visit as BPJS takes it with a claim: a FHIR
//! document with the patient, the facility, the doctor, the visit, its
//! diagnoses, the discharge summary, procedures, medicines and results.
//!
//! BPJS follows an early version of FHIR and departs from it in places: the
//! sections of the summary are numbered fields rather than a list, and the
//! observations of a report sit inside it. Check the shape against the
//! development service of BPJS before production.

use serde_json::{Map, Value, json};
use time::{Date, OffsetDateTime, UtcOffset};
use uuid::Uuid;

const SNOMED: &str = "http://snomed.info/sct";
const LOINC: &str = "http://loinc.org";
const ICD10: &str = "http://hl7.org/fhir/sid/icd-10";
const ICD9: &str = "http://hl7.org/fhir/sid/icd-9-cm";
const KFA: &str = "http://sys-ids.kemkes.go.id/kfa";
const ID_KIND: &str = "http://hl7.org/fhir/v2/0203";

#[derive(Debug, Clone)]
pub struct Facility {
    pub id: Uuid,
    pub name: String,
    pub address: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Patient {
    pub id: Uuid,
    pub mrn: String,
    pub nik: Option<String>,
    pub card_number: String,
    pub name: String,
    pub sex: String,
    pub birth_date: Date,
    pub married: Option<bool>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub district: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Doctor {
    pub id: Uuid,
    pub name: String,
    pub nik: Option<String>,
}

/// A term of SNOMED CT.
#[derive(Debug, Clone)]
pub struct Term {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Coded {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub term: Option<Term>,
    pub at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct Medicine {
    pub id: Uuid,
    pub name: String,
    pub kfa_code: Option<String>,
    pub unit: String,
    pub times_a_day: i32,
    pub dose: String,
    pub instructions: String,
    pub at: OffsetDateTime,
}

/// One finding of a report.
#[derive(Debug, Clone)]
pub struct Finding {
    pub id: Uuid,
    pub name: String,
    pub loinc_code: Option<String>,
    pub text: String,
    pub conclusion: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub id: Uuid,
    pub radiology: bool,
    pub at: OffsetDateTime,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: &'static str,
    pub loinc: &'static str,
    pub loinc_name: &'static str,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub ppk_code: String,
    /// The code of the Ministry of Health.
    pub facility_code: String,
    pub sep_id: Uuid,
    pub sep_number: String,
    pub inpatient: bool,
    pub visit_id: Uuid,
    pub unit_name: String,
    pub referral_number: Option<String>,
    pub died: bool,
    pub started_at: OffsetDateTime,
    pub finished_at: OffsetDateTime,
    pub offset: UtcOffset,
    pub facility: Facility,
    pub patient: Patient,
    pub doctor: Doctor,
    /// The main one first.
    pub diagnoses: Vec<Coded>,
    pub procedures: Vec<Coded>,
    pub medicines: Vec<Medicine>,
    pub reports: Vec<Report>,
    pub sections: Vec<Section>,
    pub made_at: OffsetDateTime,
}

impl Record {
    fn id(&self, id: Uuid) -> String {
        let care = if self.inpatient { 1 } else { 2 };
        format!("{}-{}-{care}-{id}", self.ppk_code, self.facility_code)
    }

    fn at(&self, t: OffsetDateTime) -> String {
        let t = t.to_offset(self.offset);
        format!(
            "{} {:02}:{:02}:{:02}",
            t.date(),
            t.hour(),
            t.minute(),
            t.second()
        )
    }

    fn period(&self) -> Value {
        json!({ "start": self.at(self.started_at), "end": self.at(self.finished_at) })
    }

    fn patient(&self) -> Value {
        json!({ "reference": format!("Patient/{}", self.id(self.patient.id)),
                "display": self.patient.name })
    }

    fn doctor(&self) -> Value {
        json!({ "reference": format!("Practitioner/{}", self.id(self.doctor.id)),
                "display": self.doctor.name })
    }

    fn encounter(&self) -> Value {
        json!({ "reference": format!("Encounter/{}", self.id(self.visit_id)),
                "display": format!("{} {}", self.unit_name, self.facility.name) })
    }

    fn organization(&self) -> Value {
        json!({ "reference": format!("Organization/{}", self.id(self.facility.id)),
                "display": self.facility.name })
    }

    /// The code itself, and its SNOMED CT term where there is one.
    fn coding(system: &str, c: &Coded) -> Value {
        let mut coding = Vec::new();
        if let Some(t) = &c.term {
            coding.push(json!({ "system": SNOMED, "code": t.code, "display": t.name }));
        }
        coding.push(json!({ "system": system, "code": c.code, "display": c.name }));
        Value::Array(coding)
    }

    /// Why the patient was here: the main diagnosis.
    fn reason(&self) -> Value {
        match self.diagnoses.first() {
            Some(d) => json!([{ "coding": Self::coding(ICD10, d), "text": d.name }]),
            None => json!([]),
        }
    }

    fn patient_resource(&self) -> Value {
        let p = &self.patient;
        let mut identifier = vec![
            json!({ "use": "usual", "type": { "coding": [{ "system": ID_KIND, "code": "MR" }] },
                    "value": p.mrn, "assigner": { "display": self.facility.name } }),
            json!({ "use": "official", "type": { "coding": [{ "system": ID_KIND, "code": "MB" }] },
                    "value": p.card_number, "assigner": { "display": "BPJS KESEHATAN" } }),
        ];
        if let Some(nik) = &p.nik {
            identifier.push(
                json!({ "use": "official", "type": { "coding": [{ "system": ID_KIND, "code": "NNIDN" }] },
                        "value": nik, "assigner": { "display": "KEMENDAGRI" } }),
            );
        }
        let married = match p.married {
            Some(true) => "M",
            Some(false) => "S",
            None => "UNK",
        };
        let mut r = json!({
            "resourceType": "Patient",
            "id": self.id(p.id),
            "identifier": identifier,
            "active": true,
            "name": [{ "use": "official", "text": p.name }],
            "maritalStatus": { "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/v3-MaritalStatus", "code": married
            }] },
            "gender": p.sex,
            "birthDate": p.birth_date.to_string(),
            "deceasedBoolean": self.died,
            "address": [{ "use": "home", "type": "both", "line": [p.address],
                          "text": p.address, "district": p.district, "city": p.regency,
                          "state": p.province, "country": "IDN" }],
            "managingOrganization": self.organization()
        });
        if let Some(phone) = &p.phone {
            r["telecom"] = json!([{ "system": "phone", "value": phone, "use": "mobile" }]);
        }
        r
    }

    fn organization_resource(&self) -> Value {
        let f = &self.facility;
        json!({
            "resourceType": "Organization",
            "id": self.id(f.id),
            "identifier": [
                { "use": "official", "system": "urn:oid:bpjs", "value": self.ppk_code },
                { "use": "official", "system": "urn:oid:kemkes", "value": self.facility_code }
            ],
            "type": [{ "coding": [{ "system": "http://hl7.org/fhir/organization-type",
                                    "code": "prov", "display": "Healthcare Provider" }],
                       "text": f.name }],
            "name": f.name,
            "telecom": [{ "system": "phone", "value": f.phone, "use": "work" }],
            "address": [{ "use": "work", "type": "physical", "line": [f.address], "text": f.address,
                          "city": f.regency, "state": f.province, "country": "IDN" }]
        })
    }

    fn practitioner_resource(&self) -> Value {
        let d = &self.doctor;
        let identifier: Vec<Value> = d
            .nik
            .iter()
            .map(|nik| {
                json!({ "use": "official",
                        "type": { "coding": [{ "system": ID_KIND, "code": "NNIDN" }] },
                        "value": nik, "assigner": { "display": "KEMENDAGRI" } })
            })
            .collect();
        json!({
            "resourceType": "Practitioner",
            "id": self.id(d.id),
            "identifier": identifier,
            "name": [{ "use": "official", "text": d.name }]
        })
    }

    fn encounter_resource(&self) -> Value {
        let (code, display) = if self.inpatient {
            ("IMP", "inpatient encounter")
        } else {
            ("AMB", "ambulatory")
        };
        let (out, out_name) = if self.died {
            ("exp", "Expired")
        } else {
            ("home", "Home")
        };
        let mut subject = self.patient();
        subject["noSep"] = json!(self.sep_number);
        let mut r = json!({
            "resourceType": "Encounter",
            "id": self.id(self.visit_id),
            "identifier": [{ "system": "http://api.bpjs-kesehatan.go.id:8080/Vclaim-rest/SEP/",
                             "value": self.sep_number }],
            "status": "finished",
            "class": { "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
                       "code": code, "display": display },
            "subject": subject,
            "reason": self.reason(),
            "diagnosis": self.diagnoses.iter().enumerate().map(|(n, d)| json!({ "condition": {
                "reference": format!("Condition/{}", self.id(d.id)),
                "role": { "coding": [{
                    "system": "http://terminology.hl7.org/CodeSystem/diagnosis-role",
                    "code": "DD", "display": "Discharge diagnosis" }] },
                "rank": n + 1 } })).collect::<Vec<_>>(),
            "hospitalization": { "dischargeDisposition": [{ "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/discharge-disposition",
                "code": out, "display": out_name }] }] },
            "period": self.period(),
            "text": { "status": "generated", "div": format!("{} {}, {} to {}", self.unit_name,
                self.facility.name, self.at(self.started_at), self.at(self.finished_at)) }
        });
        if let Some(n) = &self.referral_number {
            r["incomingReferral"] = json!([{ "identifier": [{
                "system": "http://sys-ids.kemkes.go.id/no-rujukan-bpjs", "value": n }] }]);
        }
        r
    }

    fn condition(&self, d: &Coded) -> Value {
        json!({
            "resourceType": "Condition",
            "id": self.id(d.id),
            "clinicalStatus": "active",
            "verificationStatus": "confirmed",
            "category": [{ "coding": [{ "system": "http://hl7.org/fhir/condition-category",
                "code": "encounter-diagnosis", "display": "Encounter Diagnosis" }] }],
            "code": { "coding": Self::coding(ICD10, d), "text": d.name },
            "subject": self.patient(),
            "onsetDateTime": self.at(d.at)
        })
    }

    fn composition(&self) -> Value {
        let mut section = Map::new();
        for (n, s) in self.sections.iter().enumerate() {
            section.insert(
                n.to_string(),
                json!({
                    "title": s.title,
                    "code": { "coding": [{ "system": LOINC, "code": s.loinc,
                                           "display": s.loinc_name }] },
                    "text": { "status": "additional", "div": s.text },
                    "mode": "working",
                    "entry": [self.encounter()]
                }),
            );
        }
        json!({
            "resourceType": "Composition",
            "id": self.id(self.sep_id),
            "status": "final",
            "type": { "coding": [{ "system": LOINC, "code": "81218-0" }],
                      "text": "Discharge Summary" },
            "subject": self.patient(),
            "encounter": self.encounter(),
            "date": self.at(self.finished_at),
            "author": [self.doctor()],
            "title": "Discharge Summary",
            "confidentiality": "N",
            "section": section
        })
    }

    fn procedure(&self, p: &Coded) -> Value {
        json!({
            "resourceType": "Procedure",
            "id": self.id(p.id),
            "status": "completed",
            "text": { "status": "generated", "div": p.name },
            "code": { "coding": Self::coding(ICD9, p), "text": p.name },
            "subject": self.patient(),
            "context": self.encounter(),
            "performedPeriod": { "start": self.at(p.at), "end": self.at(p.at) },
            "performer": [{
                "role": { "coding": [{ "system": SNOMED, "code": "309343006",
                                       "display": "Physician" }] },
                "actor": self.doctor()
            }],
            "reasonCode": self.reason()
        })
    }

    fn medication(&self, m: &Medicine) -> Value {
        let coding: Vec<Value> = m
            .kfa_code
            .iter()
            .map(|k| json!({ "system": KFA, "code": k, "display": m.name }))
            .collect();
        json!({
            "resourceType": "MedicationRequest",
            "text": { "div": m.name },
            "identifier": { "system": "id_resep_pulang", "value": self.id(m.id) },
            "subject": self.patient(),
            "intent": "final",
            "medicationCodeableConcept": { "coding": coding, "text": m.name },
            "dosageInstruction": [{
                "doseQuantity": { "unit": m.unit, "value": m.dose },
                "timing": { "repeat": { "frequency": m.times_a_day, "period": 1,
                                        "periodUnit": "d" } },
                "additionalInstruction": [{ "text": m.instructions }]
            }],
            "reasonCode": self.reason(),
            "requester": { "agent": self.doctor(), "onBehalfOf": self.organization() },
            "meta": { "lastUpdated": self.at(m.at) }
        })
    }

    fn report(&self, r: &Report) -> Value {
        let (code, display) = if r.radiology {
            ("RAD", "Radiology")
        } else {
            ("LAB", "Laboratory")
        };
        let mut subject = self.patient();
        subject["noSep"] = json!(self.sep_number);
        json!({
            "resourceType": "DiagnosticReport",
            "id": self.id(r.id),
            "status": "final",
            "subject": subject,
            "category": { "coding": { "system": "http://hl7.org/fhir/v2/0074", "code": code,
                                      "display": display } },
            "performer": [self.organization()],
            "result": r.findings.iter().map(|f| {
                let mut o = json!({
                    "resourceType": "Observation",
                    "id": self.id(f.id),
                    "status": "final",
                    "text": { "status": "generated", "div": f.text },
                    "issued": self.at(r.at),
                    "effectiveDateTime": self.at(r.at),
                    "code": { "text": f.name },
                    "performer": self.organization()
                });
                if let Some(l) = &f.loinc_code {
                    o["code"]["coding"] = json!({ "system": LOINC, "code": l, "display": f.name });
                }
                if let Some(c) = &f.conclusion {
                    o["conclusion"] = json!(c);
                }
                o
            }).collect::<Vec<_>>()
        })
    }

    /// Everything as one document, which FHIR has start with the summary.
    pub fn document(&self) -> Value {
        let mut resources = vec![
            self.composition(),
            self.patient_resource(),
            self.organization_resource(),
            self.practitioner_resource(),
            self.encounter_resource(),
        ];
        resources.extend(self.diagnoses.iter().map(|d| self.condition(d)));
        resources.extend(self.procedures.iter().map(|p| self.procedure(p)));
        resources.extend(self.medicines.iter().map(|m| self.medication(m)));
        resources.extend(self.reports.iter().map(|r| self.report(r)));
        let made = self.made_at.to_offset(self.offset);
        json!({
            "resourceType": "Bundle",
            "id": self.id(self.sep_id),
            "meta": { "lastUpdated": crate::fhir::at(made) },
            "identifier": { "system": "sep", "value": self.sep_number },
            "type": "document",
            "entry": resources.into_iter().map(|r| json!({ "resource": r })).collect::<Vec<_>>()
        })
    }
}
