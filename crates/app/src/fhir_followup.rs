// SPDX-License-Identifier: AGPL-3.0-or-later
//! What follows a visit to SATUSEHAT, one bundle for each kind, after the
//! visit's Encounter is known there.
//!
//! The shapes follow the resource pages of the SATUSEHAT documentation.
//! Check every change against the SATUSEHAT development environment before
//! production.

use crate::fhir::{self, EncounterClass, Medication, at, entry, num, urn};
use rosela_domain::emr::{AllergyCategory, AllergySeverity, Prognosis};
use rosela_domain::integration::DietTerm;
use rosela_domain::life_event::VaccineProgramme as Programme;
use serde_json::{Value, json};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

const CLINICAL_TERM: &str = "http://terminology.kemkes.go.id/CodeSystem/clinical-term";
const SNOMED: &str = "http://snomed.info/sct";

/// The visit these belong to, already resolved to SATUSEHAT ids.
#[derive(Debug, Clone)]
pub struct Context {
    pub visit_id: Uuid,
    pub encounter_id: String,
    pub organization_id: String,
    pub patient_ihs: String,
    pub patient_name: String,
    pub practitioner_ihs: String,
    pub practitioner_name: String,
    pub class: EncounterClass,
    pub started_at: OffsetDateTime,
    pub finished_at: OffsetDateTime,
}

impl Context {
    fn patient(&self) -> Value {
        json!({ "reference": format!("Patient/{}", self.patient_ihs), "display": self.patient_name })
    }

    fn encounter(&self) -> Value {
        json!({ "reference": format!("Encounter/{}", self.encounter_id) })
    }

    fn practitioner(&self) -> Value {
        json!({ "reference": format!("Practitioner/{}", self.practitioner_ihs),
                "display": self.practitioner_name })
    }

    fn organization(&self) -> Value {
        json!({ "reference": format!("Organization/{}", self.organization_id) })
    }

    fn identifier(&self, name: &str, value: impl ToString) -> Value {
        json!([{ "system": format!("http://sys-ids.kemkes.go.id/{name}/{}", self.organization_id),
                 "use": "official", "value": value.to_string() }])
    }
}

/// A transaction bundle that creates these resources.
fn bundle(resources: Vec<Value>) -> Value {
    let entries: Vec<Value> = resources.into_iter().map(|r| entry(&urn(), r)).collect();
    json!({ "resourceType": "Bundle", "type": "transaction", "entry": entries })
}

#[derive(Debug, Clone)]
pub struct Allergy {
    pub id: Uuid,
    pub substance: String,
    pub category: AllergyCategory,
    pub reaction: Option<String>,
    pub severity: Option<AllergySeverity>,
    pub recorded_at: OffsetDateTime,
}

pub fn allergies(c: &Context, list: &[Allergy]) -> Value {
    bundle(
        list.iter()
            .map(|a| {
                let mut r = json!({
                    "resourceType": "AllergyIntolerance",
                    "identifier": c.identifier("allergy", a.id),
                    "clinicalStatus": { "coding": [{
                        "system": "http://terminology.hl7.org/CodeSystem/allergyintolerance-clinical",
                        "code": "active", "display": "Active"
                    }] },
                    // Told by the patient or seen once; not tested here.
                    "verificationStatus": { "coding": [{
                        "system": "http://terminology.hl7.org/CodeSystem/allergyintolerance-verification",
                        "code": "unconfirmed", "display": "Unconfirmed"
                    }] },
                    "category": [a.category.as_str()],
                    "code": { "text": a.substance },
                    "patient": c.patient(),
                    "encounter": c.encounter(),
                    "recordedDate": at(a.recorded_at),
                    "recorder": c.practitioner()
                });
                if let Some(text) = &a.reaction {
                    let mut reaction = json!({ "manifestation": [{ "text": text }] });
                    if let Some(s) = a.severity {
                        reaction["severity"] = json!(s.as_str());
                    }
                    r["reaction"] = json!([reaction]);
                }
                r
            })
            .collect(),
    )
}

/// The doctor's note that sums up the visit.
#[derive(Debug, Clone)]
pub struct Note {
    pub id: Uuid,
    pub signed_at: OffsetDateTime,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub prognosis: Option<Prognosis>,
}

fn prognosis_term(p: Prognosis) -> (&'static str, &'static str) {
    match p {
        Prognosis::Good => ("PR000001", "Prognosis baik"),
        Prognosis::Fair => ("PR000002", "Prognosis dubia et bonam / cenderung baik"),
        Prognosis::Guarded => (
            "PR000003",
            "Prognosis dubia et malam / cenderung tidak baik",
        ),
        Prognosis::Poor => ("PR000004", "Prognosis tidak baik"),
    }
}

pub fn impression(c: &Context, n: &Note, prognosis: Prognosis) -> Value {
    let (code, display) = prognosis_term(prognosis);
    let mut r = json!({
        "resourceType": "ClinicalImpression",
        "identifier": c.identifier("clinicalimpression", n.id),
        "status": "completed",
        "subject": c.patient(),
        "encounter": c.encounter(),
        "effectiveDateTime": at(n.signed_at),
        "date": at(n.signed_at),
        "assessor": c.practitioner(),
        "prognosisCodeableConcept": [{ "coding": [{
            "system": CLINICAL_TERM, "code": code, "display": display
        }] }]
    });
    if let Some(text) = &n.assessment {
        r["summary"] = json!(text);
    }
    bundle(vec![r])
}

pub fn care_plan(c: &Context, n: &Note, plan: &str) -> Value {
    let mut r = json!({
        "resourceType": "CarePlan",
        "identifier": c.identifier("careplan", n.id),
        "status": "active",
        "intent": "plan",
        "title": "Rencana tindak lanjut",
        "description": plan,
        "subject": c.patient(),
        "encounter": c.encounter(),
        "created": at(n.signed_at),
        "author": c.practitioner()
    });
    if c.class == EncounterClass::Inpatient {
        r["category"] = json!([{ "coding": [{
            "system": SNOMED, "code": "736372004", "display": "Discharge care plan"
        }] }]);
    }
    bundle(vec![r])
}

/// Text as the XHTML a FHIR narrative needs.
fn narrative(text: &str) -> Value {
    let escaped = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\n', "<br/>");
    json!({ "status": "additional",
            "div": format!("<div xmlns=\"http://www.w3.org/1999/xhtml\">{escaped}</div>") })
}

/// The summary of the visit as a document: what the patient said, what was
/// found, what it is taken for and what comes next.
pub fn summary(c: &Context, n: &Note) -> Value {
    let parts = [
        (
            "10164-2",
            "History of present illness",
            "Anamnesis",
            &n.subjective,
        ),
        ("29545-1", "Physical findings", "Pemeriksaan", &n.objective),
        ("51848-0", "Evaluation note", "Penilaian", &n.assessment),
        ("18776-5", "Plan of care note", "Rencana", &n.plan),
    ];
    let sections: Vec<Value> = parts
        .into_iter()
        .filter_map(|(code, display, title, text)| {
            text.as_ref().map(|t| {
                json!({ "title": title,
                        "code": { "coding": [{ "system": fhir::LOINC, "code": code, "display": display }] },
                        "text": narrative(t) })
            })
        })
        .collect();
    let title = match c.class {
        EncounterClass::Ambulatory => "Resume Medis Rawat Jalan",
        EncounterClass::Emergency => "Resume Medis Gawat Darurat",
        EncounterClass::Inpatient => "Resume Medis Rawat Inap",
    };
    bundle(vec![json!({
        "resourceType": "Composition",
        "identifier": { "system": format!("http://sys-ids.kemkes.go.id/composition/{}", c.organization_id),
                        "use": "official", "value": c.visit_id.to_string() },
        "status": "final",
        "type": { "coding": [{
            "system": fhir::LOINC, "code": "18842-5", "display": "Discharge summary"
        }] },
        "subject": c.patient(),
        "encounter": c.encounter(),
        "date": at(n.signed_at),
        "author": [c.practitioner()],
        "title": title,
        "custodian": c.organization(),
        "section": sections
    })])
}

/// Who pays. `card` is the number on the JKN card of a patient under a SEP.
pub fn coverage(c: &Context, card: Option<&str>) -> Value {
    let mut r = json!({
        "resourceType": "Coverage",
        "status": "active",
        "beneficiary": c.patient(),
        "period": { "start": at(c.started_at), "end": at(c.finished_at) }
    });
    match card {
        Some(card) => {
            r["type"] = json!({ "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
                "code": "PUBLICPOL", "display": "public healthcare"
            }] });
            r["subscriberId"] = json!(card);
            r["payor"] = json!([{ "type": "Organization", "display": "BPJS Kesehatan" }]);
        }
        None => {
            r["type"] = json!({ "coding": [{
                "system": "http://terminology.hl7.org/CodeSystem/coverage-selfpay",
                "code": "pay", "display": "Pay"
            }] });
            r["payor"] = json!([c.patient()]);
        }
    }
    bundle(vec![r])
}

/// One drug handed over.
#[derive(Debug, Clone)]
pub struct Dispensed {
    pub id: Uuid,
    pub medication: Medication,
    /// Another drug than the one prescribed.
    pub substituted: bool,
    /// The MedicationRequest sent with the visit.
    pub request_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Dispense {
    pub handed_over_at: OffsetDateTime,
    /// Who handed it over, when SATUSEHAT knows them.
    pub pharmacist_ihs: Option<String>,
    pub items: Vec<Dispensed>,
}

/// Each drug as a Medication and the MedicationDispense that points to it.
pub fn dispense(c: &Context, d: &Dispense) -> Value {
    let (code, display) = match c.class {
        EncounterClass::Ambulatory => ("outpatient", "Outpatient"),
        EncounterClass::Emergency | EncounterClass::Inpatient => ("inpatient", "Inpatient"),
    };
    let actor = match &d.pharmacist_ihs {
        Some(id) => json!({ "reference": format!("Practitioner/{id}") }),
        None => c.organization(),
    };
    let mut entries = Vec::new();
    for i in &d.items {
        let drug = urn();
        entries.push(entry(&drug, fhir::medication(&i.medication)));
        let mut r = json!({
            "resourceType": "MedicationDispense",
            "identifier": c.identifier("prescription-item", i.id),
            "status": "completed",
            "category": { "coding": [{
                "system": "http://terminology.hl7.org/fhir/CodeSystem/medicationdispense-category",
                "code": code, "display": display
            }] },
            "medicationReference": { "reference": drug, "display": i.medication.name },
            "subject": c.patient(),
            "context": c.encounter(),
            "performer": [{ "actor": actor }],
            "quantity": { "value": num(i.medication.quantity), "unit": i.medication.unit },
            "whenHandedOver": at(d.handed_over_at),
            "dosageInstruction": [{
                "text": format!("{}, {}", i.medication.dose, i.medication.frequency)
            }],
            "substitution": { "wasSubstituted": i.substituted }
        });
        if let Some(id) = &i.request_id {
            r["authorizingPrescription"] =
                json!([{ "reference": format!("MedicationRequest/{id}") }]);
        }
        entries.push(entry(&urn(), r));
    }
    json!({ "resourceType": "Bundle", "type": "transaction", "entry": entries })
}

/// The pharmacist's review. It is only recorded once every part passed.
#[derive(Debug, Clone)]
pub struct Review {
    pub id: Uuid,
    pub reviewed_at: OffsetDateTime,
    pub pharmacist_ihs: Option<String>,
    pub note: Option<String>,
}

/// The review as answers to the three parts that the standards of
/// pharmaceutical care name. The link ids are ours: no questionnaire is
/// named, because the public documentation has none for this.
pub fn review(c: &Context, r: &Review) -> Value {
    let author = match &r.pharmacist_ihs {
        Some(id) => json!({ "reference": format!("Practitioner/{id}") }),
        None => c.organization(),
    };
    let mut items: Vec<Value> = [
        ("administrative", "Persyaratan administratif"),
        ("pharmaceutical", "Persyaratan farmasetik"),
        ("clinical", "Persyaratan klinis"),
    ]
    .iter()
    .map(
        |(id, text)| json!({ "linkId": id, "text": text, "answer": [{ "valueString": "Sesuai" }] }),
    )
    .collect();
    if let Some(note) = &r.note {
        items.push(json!({ "linkId": "note", "text": "Catatan apoteker",
                           "answer": [{ "valueString": note }] }));
    }
    bundle(vec![json!({
        "resourceType": "QuestionnaireResponse",
        "identifier": c.identifier("prescription-review", r.id)[0],
        "status": "completed",
        "subject": c.patient(),
        "encounter": c.encounter(),
        "authored": at(r.reviewed_at),
        "author": author,
        "item": items
    })])
}

/// A medicine the patient takes.
#[derive(Debug, Clone)]
pub struct Taken {
    pub id: String,
    pub medication: Medication,
    pub from: OffsetDateTime,
    /// The last dose; none while the patient goes on at home.
    pub until: Option<OffsetDateTime>,
}

/// Each medicine and the MedicationStatement that points to it.
pub fn statements(c: &Context, list: &[Taken]) -> Value {
    let (code, display) = match c.class {
        EncounterClass::Ambulatory => ("outpatient", "Outpatient"),
        EncounterClass::Emergency | EncounterClass::Inpatient => ("inpatient", "Inpatient"),
    };
    let mut entries = Vec::new();
    for t in list {
        let drug = urn();
        entries.push(entry(&drug, fhir::medication(&t.medication)));
        let mut period = json!({ "start": at(t.from) });
        if let Some(end) = t.until {
            period["end"] = at(end).into();
        }
        entries.push(entry(
            &urn(),
            json!({
                "resourceType": "MedicationStatement",
                "identifier": c.identifier("medicationstatement", &t.id),
                "status": if t.until.is_some() { "completed" } else { "active" },
                "category": { "coding": [{
                    "system": "http://terminology.hl7.org/CodeSystem/medication-statement-category",
                    "code": code, "display": display
                }] },
                "medicationReference": { "reference": drug, "display": t.medication.name },
                "subject": c.patient(),
                "context": c.encounter(),
                "effectivePeriod": period,
                "dateAsserted": at(t.until.unwrap_or(t.from)),
                "dosage": [{
                    "text": format!("{}, {}", t.medication.dose, t.medication.frequency)
                }]
            }),
        ));
    }
    json!({ "resourceType": "Bundle", "type": "transaction", "entry": entries })
}

#[derive(Debug, Clone)]
pub struct Immunization {
    pub id: Uuid,
    pub vaccine: String,
    /// The vaccine's product code in KFA.
    pub kfa_code: String,
    pub given_on: Date,
    pub dose_number: Option<i16>,
    pub batch_no: Option<String>,
    pub expires_on: Option<Date>,
    pub programme: Option<Programme>,
}

fn programme_term(p: Programme) -> (&'static str, &'static str) {
    match p {
        Programme::Basic => ("IM-Dasar", "Imunisasi Program Rutin Dasar"),
        Programme::Toddler => (
            "IM-Baduta",
            "Imunisasi Program Rutin Lanjutan Bawah Dua Tahun",
        ),
        Programme::School => ("IM-SD", "Imunisasi Program Rutin Lanjutan Sekolah Dasar"),
        Programme::Women => (
            "IM-WUS",
            "Imunisasi Program Rutin Lanjutan Wanita Usia Subur",
        ),
        Programme::Additional => ("IM-Tambahan", "Imunisasi Program Tambahan"),
        Programme::Special => ("IM-Khusus", "Imunisasi Program Khusus"),
        Programme::Elective => ("IM-Pilihan", "Imunisasi Pilihan"),
    }
}

pub fn immunization(c: &Context, i: &Immunization) -> Value {
    let mut r = json!({
        "resourceType": "Immunization",
        "identifier": c.identifier("immunization", i.id),
        "status": "completed",
        "vaccineCode": { "coding": [{
            "system": fhir::KFA, "code": i.kfa_code, "display": i.vaccine
        }] },
        "patient": c.patient(),
        "encounter": c.encounter(),
        "occurrenceDateTime": i.given_on.to_string(),
        "primarySource": true,
        "performer": [{ "actor": c.organization() }]
    });
    if let Some(b) = &i.batch_no {
        r["lotNumber"] = json!(b);
    }
    if let Some(d) = i.expires_on {
        r["expirationDate"] = json!(d.to_string());
    }
    if let Some(p) = i.programme {
        let (code, display) = programme_term(p);
        r["reasonCode"] = json!([{ "coding": [{
            "system": "http://terminology.kemkes.go.id/CodeSystem/immunization-reason",
            "code": code, "display": display
        }] }]);
    }
    if let Some(n) = i.dose_number {
        r["protocolApplied"] = json!([{ "doseNumberPositiveInt": n }]);
    }
    bundle(vec![r])
}

#[derive(Debug, Clone)]
pub struct Diet {
    pub id: Uuid,
    pub term: &'static DietTerm,
    pub ordered_at: OffsetDateTime,
    pub restrictions: Option<String>,
}

pub fn diets(c: &Context, list: &[Diet]) -> Value {
    bundle(
        list.iter()
            .map(|d| {
                let mut diet = json!({ "type": [{ "coding": [{
                    "system": d.term.system, "code": d.term.code, "display": d.term.display
                }] }] });
                if let Some(text) = &d.restrictions {
                    diet["instruction"] = json!(text);
                }
                json!({
                    "resourceType": "NutritionOrder",
                    "identifier": c.identifier("nutritionorder", d.id),
                    "status": "completed",
                    "intent": "order",
                    "patient": c.patient(),
                    "encounter": c.encounter(),
                    "dateTime": at(d.ordered_at),
                    "orderer": c.practitioner(),
                    "oralDiet": diet
                })
            })
            .collect(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    fn context() -> Context {
        let t = OffsetDateTime::from_unix_timestamp(1_798_000_000).unwrap();
        Context {
            visit_id: Uuid::nil(),
            encounter_id: "enc-1".into(),
            organization_id: "100".into(),
            patient_ihs: "P1".into(),
            patient_name: "Contoh".into(),
            practitioner_ihs: "N1".into(),
            practitioner_name: "dr. Contoh".into(),
            class: EncounterClass::Ambulatory,
            started_at: t,
            finished_at: t,
        }
    }

    fn note() -> Note {
        Note {
            id: Uuid::nil(),
            signed_at: OffsetDateTime::UNIX_EPOCH,
            subjective: Some("Batuk <3 hari & demam\nTidak sesak".into()),
            objective: None,
            assessment: Some("ISPA".into()),
            plan: Some("Kontrol 3 hari".into()),
            prognosis: Some(Prognosis::Good),
        }
    }

    #[test]
    fn a_summary_keeps_only_written_parts_and_escapes_them() {
        let b = summary(&context(), &note());
        let r = &b["entry"][0]["resource"];
        assert_eq!(r["title"], "Resume Medis Rawat Jalan");
        let sections = r["section"].as_array().unwrap();
        assert_eq!(sections.len(), 3);
        assert_eq!(
            sections[0]["text"]["div"],
            "<div xmlns=\"http://www.w3.org/1999/xhtml\">Batuk &lt;3 hari &amp; demam<br/>Tidak sesak</div>"
        );
        assert_eq!(r["encounter"]["reference"], "Encounter/enc-1");
    }

    #[test]
    fn a_dispensed_drug_points_to_its_medication_and_request() {
        let d = Dispense {
            handed_over_at: OffsetDateTime::UNIX_EPOCH,
            pharmacist_ihs: None,
            items: vec![Dispensed {
                id: Uuid::nil(),
                medication: Medication {
                    kfa_code: "93001019".into(),
                    name: "Paracetamol 500 mg".into(),
                    dose: "1 tablet".into(),
                    frequency: "3 x 1".into(),
                    quantity: Decimal::from(10),
                    unit: "tablet".into(),
                },
                substituted: false,
                request_id: Some("mr-1".into()),
            }],
        };
        let b = dispense(&context(), &d);
        let r = &b["entry"][1]["resource"];
        assert_eq!(
            r["medicationReference"]["reference"],
            b["entry"][0]["fullUrl"]
        );
        assert_eq!(
            r["authorizingPrescription"][0]["reference"],
            "MedicationRequest/mr-1"
        );
        assert_eq!(r["performer"][0]["actor"]["reference"], "Organization/100");
        assert_eq!(r["quantity"]["value"], 10.0);
    }

    #[test]
    fn coverage_says_who_pays() {
        let jkn = coverage(&context(), Some("0001234567890"));
        let r = &jkn["entry"][0]["resource"];
        assert_eq!(r["type"]["coding"][0]["code"], "PUBLICPOL");
        assert_eq!(r["subscriberId"], "0001234567890");
        let own = coverage(&context(), None);
        let r = &own["entry"][0]["resource"];
        assert_eq!(r["type"]["coding"][0]["code"], "pay");
        assert_eq!(r["payor"][0]["reference"], "Patient/P1");
    }

    #[test]
    fn an_impression_carries_the_prognosis() {
        let b = impression(&context(), &note(), Prognosis::Guarded);
        let r = &b["entry"][0]["resource"];
        assert_eq!(
            r["prognosisCodeableConcept"][0]["coding"][0]["code"],
            "PR000003"
        );
        assert_eq!(r["summary"], "ISPA");
    }

    #[test]
    fn a_diet_order_uses_the_national_code() {
        let list = [Diet {
            id: Uuid::nil(),
            term: rosela_domain::integration::diet_term("386619000").unwrap(),
            ordered_at: OffsetDateTime::UNIX_EPOCH,
            restrictions: Some("Tanpa udang".into()),
        }];
        let b = diets(&context(), &list);
        let r = &b["entry"][0]["resource"];
        assert_eq!(r["oralDiet"]["type"][0]["coding"][0]["code"], "386619000");
        assert_eq!(r["oralDiet"]["instruction"], "Tanpa udang");
        assert_eq!(r["encounter"]["reference"], "Encounter/enc-1");
    }
}
