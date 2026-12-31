// SPDX-License-Identifier: AGPL-3.0-or-later
//! Incidents, audits, surveillance and sanitation: grading and rates.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use common::{adult, filled};
use rosela_clinical_forms::Level::{Critical, High, Low, Moderate, Normal};
use rosela_clinical_forms::{Answers, find, label_of, tally};
use serde_json::{Value, json};

fn answers(v: Value) -> Answers {
    serde_json::from_value(v).unwrap()
}

/// The matrix of Permenkes 11/2017: impact across, probability down.
#[test]
fn incidents_are_graded_by_impact_and_probability() {
    let c = filled("patient_safety_incident", adult(40, "male"));
    for (probability, row) in [
        ("5", [Moderate, Moderate, High, Critical, Critical]),
        ("4", [Moderate, Moderate, High, Critical, Critical]),
        ("3", [Low, Moderate, High, Critical, Critical]),
        ("2", [Low, Low, Moderate, High, Critical]),
        ("1", [Low, Low, Moderate, High, Critical]),
    ] {
        for (n, expected) in row.into_iter().enumerate() {
            let impact = (n + 1).to_string();
            c.level(
                json!({"impact": impact, "probability": probability}),
                expected,
            );
        }
    }
}

#[test]
fn accidents_at_work() {
    let c = filled("work_accident", adult(40, "male"));
    c.level(json!({"impact": "none"}), Low);
    c.level(json!({"impact": "treatment"}), Moderate);
    c.level(json!({"impact": "lost_time", "lost_days": 2}), High);
    c.level(json!({"impact": "death"}), Critical);
    let stick = c.set(json!({"event": "needlestick"})).run();
    assert_eq!(stick.result.alerts.len(), 1);
}

#[test]
fn compliance_leaves_out_what_does_not_apply() {
    let form = find("audit_ppe").unwrap();
    let one = answers(json!({"gloves": "yes", "mask": "no", "gown": "na", "eye": "yes"}));
    let two = answers(json!({"gloves": "yes"}));
    let t = tally(form, &[one, two]);
    assert_eq!(t.records, 2);
    assert_eq!((t.rates[0].count, t.rates[0].of), (3.0, 4.0));
    assert_eq!(t.rates[0].value, Some(75.0));
    let nothing = tally(form, &[answers(json!({"gown": "na"}))]);
    assert_eq!(nothing.rates[0].value, None);
}

#[test]
fn infections_are_counted_per_thousand_device_days() {
    let form = find("hais_daily").unwrap();
    let day = |vap: i32| answers(json!({"ventilator_days": 5, "vap": vap, "patient_days": 20}));
    let t = tally(form, &[day(0), day(1), day(0)]);
    let vap = t.rates.iter().find(|r| r.measure == "vap_rate").unwrap();
    assert_eq!((vap.count, vap.of), (1.0, 15.0));
    assert_eq!(vap.value, Some(66.67));
    let days = t.totals.iter().find(|(id, _)| id == "ventilator_days");
    assert_eq!(days.unwrap().1, 15.0);
}

#[test]
fn hand_hygiene_has_a_rate_for_each_moment() {
    let form = find("audit_hand_hygiene").unwrap();
    let t = tally(
        form,
        &[answers(
            json!({"before_patient_opportunities": 10, "before_patient_done": 7,
                   "after_fluid_opportunities": 2, "after_fluid_done": 2}),
        )],
    );
    let value = |id: &str| t.rates.iter().find(|r| r.measure == id).unwrap().value;
    assert_eq!(value("compliance"), Some(75.0));
    assert_eq!(value("before_patient"), Some(70.0));
    assert_eq!(value("before_aseptic"), None);
}

#[test]
fn waste_water_is_held_against_the_standard() {
    let c = filled("wastewater_quality", adult(40, "male")).set(json!({"ph": 7}));
    c.level(json!({}), Normal);
    c.level(
        json!({"ph": 6, "bod": 30, "cod": 100, "tss": 30, "coliform": 3000}),
        Normal,
    );
    for bad in [
        json!({"ph": 5.99}),
        json!({"ph": 9.01}),
        json!({"bod": 30.01}),
        json!({"cod": 100.01}),
        json!({"coliform": 3001}),
    ] {
        c.level(bad, High);
    }
    let form = find("work_accident").unwrap();
    assert_eq!(label_of(form, "event", "slip"), "Terpeleset atau jatuh");
    assert_eq!(label_of(form, "event", "?"), "?");
}
