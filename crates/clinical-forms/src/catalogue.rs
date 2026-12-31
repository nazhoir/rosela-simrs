// SPDX-License-Identifier: AGPL-3.0-or-later
//! The forms that ship with Rosela, read from `forms/` at compile time.

use crate::model::Definition;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

macro_rules! forms {
    ($($path:literal),+ $(,)?) => {
        /// Path and text of every form.
        const FILES: &[(&str, &str)] =
            &[$(($path, include_str!(concat!("../forms/", $path, ".json")))),+];
    };
}

forms![
    "screening/outpatient-entry",
    "screening/nutrition-mst",
    "screening/nutrition-must",
    "screening/nutrition-strongkids",
    "screening/nutrition-mna-sf",
    "screening/nutrition-pregnancy",
    "screening/tuberculosis",
    "screening/puma",
    "screening/lung-cancer",
    "screening/breast-cancer",
    "screening/cervical-cancer",
    "screening/colorectal-cancer",
    "screening/hypertension",
    "screening/diabetes",
    "screening/obesity",
    "screening/anaemia",
    "screening/thalassaemia",
    "screening/vision",
    "screening/hearing",
    "screening/dental-toddler",
    "screening/dental-child",
    "screening/dental-adult",
    "screening/dental-older",
    "screening/smoking-youth",
    "screening/nicotine-dependence",
    "screening/srq20",
    "screening/sdq",
    "screening/acrs",
    "screening/kmpe",
    "screening/esat",
    "screening/amt",
    "screening/frail",
    "screening/curb65",
    "screening/psi",
    "screening/partner-violence",
    "assessment/medical-emergency",
    "assessment/medical-emergency-psychiatric",
    "assessment/medical-outpatient",
    "assessment/medical-inpatient",
    "assessment/medical-inpatient-neonate",
    "assessment/newborn",
    "assessment/medical-child",
    "assessment/medical-obgyn-outpatient",
    "assessment/medical-obgyn-inpatient",
    "assessment/medical-cardiology-outpatient",
    "assessment/medical-cardiology-inpatient",
    "assessment/medical-urology",
    "assessment/medical-dental",
    "assessment/medical-ent",
    "assessment/medical-psychiatry-outpatient",
    "assessment/medical-psychiatry-inpatient",
    "assessment/medical-internal",
    "assessment/medical-eye",
    "assessment/medical-neurology",
    "assessment/medical-orthopaedics",
    "assessment/medical-surgery",
    "assessment/medical-oral-surgery",
    "assessment/medical-geriatric",
    "assessment/medical-dermatology",
    "assessment/medical-pulmonology",
    "assessment/medical-rehabilitation",
    "assessment/medical-haemodialysis",
    "assessment/nursing-outpatient",
    "assessment/nursing-inpatient",
    "assessment/nursing-emergency",
    "assessment/nursing-dental",
    "assessment/nursing-eye",
    "assessment/nursing-midwifery-outpatient",
    "assessment/nursing-midwifery-inpatient",
    "assessment/nursing-child-outpatient",
    "assessment/nursing-child-inpatient",
    "assessment/nursing-psychiatric",
    "assessment/nursing-geriatric",
    "assessment/nursing-neonate",
    "assessment/nursing-icu",
    "assessment/nursing-picu",
    "assessment/nursing-nicu",
    "assessment/nursing-invasive",
    "assessment/fall-adult",
    "assessment/fall-child",
    "assessment/fall-older",
    "assessment/fall-geriatric",
    "assessment/fall-neonate",
    "assessment/fall-psychiatric",
    "assessment/pressure-injury",
    "assessment/barthel",
    "assessment/pain-reassessment",
    "assessment/moca-ina",
    "assessment/dehydration",
    "assessment/suicide-risk",
    "assessment/violence-risk",
    "assessment/absconding-risk",
    "assessment/terminal-patient",
    "assessment/abuse-victim",
    "assessment/infectious-patient",
    "assessment/immunocompromised",
    "assessment/poisoning",
    "assessment/child-anxiety",
    "assessment/psychology",
    "assessment/psychology-clinical",
    "assessment/patient-classification",
    "assessment/restraint",
    "assessment/medical-checkup-result",
    "monitoring/news2",
    "monitoring/pews",
    "monitoring/meows",
    "monitoring/neonate-warning",
    "monitoring/observation-emergency",
    "monitoring/observation-ward",
    "monitoring/observation-midwifery",
    "monitoring/observation-postpartum",
    "monitoring/observation-operating-room",
    "monitoring/observation-infant",
    "monitoring/observation-labour",
    "monitoring/observation-induction",
    "monitoring/observation-restraint",
    "monitoring/observation-ventilator",
    "monitoring/observation-haemodialysis",
    "monitoring/fluid-balance",
    "monitoring/haemodialysis-fluid",
    "monitoring/dengue",
    "monitoring/glucose",
    "monitoring/nursing-note-outpatient",
    "monitoring/nursing-note-inpatient",
    "monitoring/anaesthesia-monitoring",
    "monitoring/tolac-monitoring",
    "examination/us-obstetric",
    "examination/us-gynaecology",
    "examination/us-urology",
    "examination/us-neonate",
    "examination/us-abdomen",
    "examination/us-testis",
    "examination/us-head",
    "examination/us-breast",
    "examination/spirometry",
    "examination/ecg",
    "examination/treadmill",
    "examination/slit-lamp",
    "examination/oct",
    "examination/echocardiography",
    "examination/echocardiography-child",
    "examination/endoscopy-throat",
    "examination/endoscopy-nose",
    "examination/endoscopy-ear",
    "perioperative/preoperative-checklist",
    "perioperative/postoperative-checklist",
    "perioperative/preoperative-assessment",
    "perioperative/preinduction",
    "perioperative/preanaesthesia",
    "perioperative/anaesthesia-readiness",
    "perioperative/anaesthesia-record",
    "perioperative/aldrette",
    "perioperative/steward",
    "perioperative/bromage",
    "perioperative/postoperative-assessment",
    "perioperative/eswl",
    "perioperative/procedure-report",
    "perioperative/tolac-screening",
    "perioperative/tolac-admission",
    "perioperative/tolac-outcome",
    "perioperative/bishop",
    "criteria/icu-admission",
    "criteria/icu-discharge",
    "criteria/hcu-admission",
    "criteria/hcu-discharge",
    "criteria/picu-admission",
    "criteria/picu-discharge",
    "criteria/nicu-admission",
    "criteria/nicu-discharge",
    "criteria/isolation-admission",
    "criteria/isolation-discharge",
    "assessment/grace",
    "criteria/fibrinolytic",
    "care/education-outpatient",
    "care/education-session",
    "care/case-manager-screening",
    "care/case-manager-evaluation",
    "care/case-manager-implementation",
    "care/discharge-planning",
    "care/ward-transfer",
    "care/delivery-note",
];

/// The path of every form below `forms/`, in the order of [`all`].
pub fn paths() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|(path, _)| *path)
}

static CATALOGUE: LazyLock<Vec<Definition>> = LazyLock::new(|| {
    FILES
        .iter()
        .map(|(path, text)| match serde_json::from_str(text) {
            Ok(d) => d,
            // The files are part of the binary and every one is parsed by
            // the tests, so this cannot happen in a released build.
            Err(e) => unreachable!("clinical form {path}: {e}"),
        })
        .collect()
});

/// Every form, in the order they are listed.
pub fn all() -> &'static [Definition] {
    &CATALOGUE
}

pub fn find(code: &str) -> Option<&'static Definition> {
    CATALOGUE.iter().find(|d| d.code == code)
}

/// Identifies the exact content of a definition, so a record can point to
/// the one it was filled with.
pub fn digest(d: &Definition) -> String {
    let text = serde_json::to_vec(d).unwrap_or_default();
    hex::encode(Sha256::digest(text))
}
