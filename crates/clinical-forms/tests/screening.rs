// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scores and cut-offs of the screening forms, against their sources.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use common::{Case, adult, child, filled};
use rosela_clinical_forms::Level::{Critical, High, Low, Moderate, Normal};
use serde_json::json;

const YEAR: i32 = 12;

#[test]
fn an_open_question_leaves_the_conclusion_open() {
    let r = Case::new("curb65", adult(70, "male"))
        .set(json!({"confusion": true}))
        .run();
    assert!(r.result.conclusion.is_none());
    assert!(r.missing.contains(&"urea"));
    // The score so far is still shown: confusion and age.
    assert_eq!(r.result.scores[0].value, 2);
    assert!(r.result.scores[0].outcome.is_none());
}

#[test]
fn answers_are_checked() {
    let c = Case::new("curb65", adult(70, "male"));
    assert_eq!(
        c.clone().set(json!({"respiratory_rate": 900})).errors(),
        [("respiratory_rate", "form.answer_out_of_range")]
    );
    assert_eq!(
        c.clone().set(json!({"confusion": "maybe"})).errors(),
        [("confusion", "form.answer_invalid")]
    );
    // An answer to a question that is not in the form is dropped.
    let r = c.set(json!({"nonsense": 1})).run();
    assert!(!r.answers.contains_key("nonsense"));
}

#[test]
fn outside_the_group_is_said() {
    assert!(
        filled("curb65", child(60, "male"))
            .run()
            .result
            .outside_group
    );
    assert!(
        !filled("curb65", adult(18, "male"))
            .run()
            .result
            .outside_group
    );
    assert!(
        filled("srq20", child(14 * YEAR, "male"))
            .run()
            .result
            .outside_group
    );
    assert!(
        filled("breast_cancer", adult(40, "male"))
            .run()
            .result
            .outside_group
    );
}

#[test]
fn curb65() {
    let c = filled("curb65", adult(64, "male"));
    c.expect(json!({}), 0, Low);
    c.expect(json!({"respiratory_rate": 29}), 0, Low);
    c.expect(json!({"respiratory_rate": 30}), 1, Low);
    c.expect(json!({"systolic": 90, "diastolic": 61}), 0, Low);
    c.expect(json!({"systolic": 89}), 1, Low);
    c.expect(json!({"diastolic": 60}), 1, Low);
    // Low systolic and diastolic together are one point.
    c.expect(json!({"systolic": 80, "diastolic": 50}), 1, Low);
    c.expect(json!({"confusion": true, "urea": true}), 2, Moderate);
    c.expect(
        json!({"confusion": true, "urea": true, "respiratory_rate": 30, "systolic": 80}),
        4,
        High,
    );
    filled("curb65", adult(65, "male")).expect(json!({}), 1, Low);
}

#[test]
fn pneumonia_severity_index() {
    let young = filled("psi", adult(50, "male"));
    assert_eq!(young.conclusion(json!({})).0, "Kelas I");
    // Any comorbidity or vital sign out of range leaves class I.
    young.expect_label(json!({"liver": true}), 70, "Kelas II");
    young.expect_label(json!({"pulse": 125}), 60, "Kelas II");
    young.expect_label(json!({"temperature": 40.0}), 65, "Kelas II");
    young.expect_label(json!({"cancer": true}), 80, "Kelas III");
    let man = filled("psi", adult(70, "male"));
    man.expect_label(json!({}), 70, "Kelas II");
    man.expect_label(json!({"nursing_home": true}), 80, "Kelas III");
    man.expect_label(json!({"ph": 7.34}), 100, "Kelas IV");
    man.expect_label(json!({"ph": 7.35}), 70, "Kelas II");
    man.expect_label(json!({"bun": 30, "sodium": 129}), 110, "Kelas IV");
    man.expect_label(
        json!({"cancer": true, "altered_mental": true, "respiratory_rate": 30}),
        140,
        "Kelas V",
    );
    man.expect_label(
        json!({"glucose": 250, "haematocrit": 29, "effusion": true}),
        100,
        "Kelas IV",
    );
    filled("psi", adult(70, "female")).expect_label(json!({}), 60, "Kelas II");
}

#[test]
fn puma() {
    let c = filled("puma", adult(45, "female"));
    c.expect(json!({}), 0, Normal);
    let smoker = |cigarettes: i32, years: i32| json!({"smoking": "current", "cigarettes": cigarettes, "smoking_years": years});
    c.expect(smoker(20, 19), 0, Normal);
    c.expect(smoker(20, 20), 1, Normal);
    c.expect(smoker(20, 30), 1, Normal);
    c.expect(smoker(20, 31), 2, Normal);
    let symptoms = json!({"dyspnoea": true, "phlegm": true, "cough": true, "spirometry": true});
    c.expect(symptoms.clone(), 4, Normal);
    filled("puma", adult(50, "female")).expect(symptoms.clone(), 5, High);
    filled("puma", adult(60, "male")).expect(symptoms, 7, High);
}

#[test]
fn nicotine_dependence() {
    let c = filled("nicotine_dependence", adult(40, "male"))
        .set(json!({"first_cigarette": "after_60", "hardest_to_give_up": "other"}));
    c.expect(json!({}), 0, Low);
    let all = json!({
        "first_cigarette": "within_5", "hard_to_refrain": true, "hardest_to_give_up": "morning",
        "per_day": "over_30", "more_in_morning": true, "smokes_when_ill": true
    });
    c.expect(all, 10, High);
    c.expect(
        json!({"first_cigarette": "within_5", "hard_to_refrain": true, "per_day": "n11_20"}),
        5,
        Moderate,
    );
    c.expect(
        json!({"first_cigarette": "within_5", "hard_to_refrain": true, "per_day": "n21_30"}),
        6,
        High,
    );
}

#[test]
fn srq20() {
    let c = filled("srq20", adult(30, "female"));
    let yes = |n: usize| {
        serde_json::Value::Object((1..=n).map(|i| (format!("q{i}"), json!(true))).collect())
    };
    c.expect(yes(5), 5, Normal);
    c.expect(yes(6), 6, High);
    c.expect(yes(20), 20, High);
    // Thoughts of ending life are raised whatever the score, and before the
    // form is complete.
    let r = Case::new("srq20", adult(30, "female"))
        .set(json!({"q17": true}))
        .run();
    assert!(r.result.conclusion.is_none());
    assert_eq!(r.result.alerts[0].level, Critical);
}

#[test]
fn frail() {
    let c = filled("frail", adult(70, "female")).set(json!({"fatigue": "rarely"}));
    c.expect(json!({}), 0, Normal);
    let ill = json!({
        "illness_hypertension": true, "illness_diabetes": true,
        "illness_cancer": true, "illness_stroke": true
    });
    c.expect(ill.clone(), 0, Normal);
    c.clone()
        .set(ill)
        .expect(json!({"illness_kidney": true}), 1, Moderate);
    c.expect(
        json!({"fatigue": "mostly", "resistance": true}),
        2,
        Moderate,
    );
    c.expect(
        json!({"fatigue": "always", "resistance": true, "ambulation": true}),
        3,
        High,
    );
    c.expect(json!({"fatigue": "sometimes"}), 0, Normal);
}

#[test]
fn abbreviated_mental_test() {
    let c = filled("amt", adult(75, "male"));
    let ids = [
        "age",
        "time",
        "year",
        "place",
        "persons",
        "birth_date",
        "independence",
        "president",
        "countdown",
        "address_recall",
    ];
    let right = |n: usize| {
        serde_json::Value::Object(
            ids[..n]
                .iter()
                .map(|i| ((*i).to_owned(), json!(true)))
                .collect(),
        )
    };
    c.expect(right(3), 3, High);
    c.expect(right(7), 7, Moderate);
    c.expect(right(8), 8, Normal);
    c.expect(right(10), 10, Normal);
}

#[test]
fn partner_violence() {
    let c = filled("partner_violence", adult(30, "female"));
    c.expect(json!({"safe_now": true}), 8, Normal);
    c.expect(json!({"tension": "much", "arguments": "hard"}), 12, Normal);
    c.expect(
        json!({"tension": "much", "arguments": "hard", "frightened": "sometimes"}),
        13,
        High,
    );
    let r = c
        .clone()
        .set(json!({"physical": "sometimes", "safe_now": true}))
        .run();
    assert_eq!(r.result.alerts.len(), 1);
    assert_eq!(r.result.alerts[0].level, Critical);
}

#[test]
fn nutrition_scores() {
    let c = filled("nutrition_mst", adult(50, "male"));
    c.expect(json!({}), 0, Normal);
    c.expect(json!({"poor_appetite": true}), 1, Normal);
    c.expect(json!({"weight_loss": "unsure"}), 2, High);
    c.expect(
        json!({"weight_loss": "kg_over_15", "poor_appetite": true}),
        5,
        High,
    );

    let c = filled("nutrition_must", adult(50, "male"));
    c.expect(json!({}), 0, Normal);
    c.expect(json!({"weight_step": "1"}), 1, Moderate);
    c.expect(json!({"disease_step": "2"}), 2, High);

    let c = filled("nutrition_strongkids", child(24, "male"));
    c.expect(json!({}), 0, Normal);
    c.expect(json!({"weight_loss": true}), 1, Moderate);
    c.expect(
        json!({"high_risk_disease": true, "poor_status": true}),
        3,
        Moderate,
    );
    c.expect(
        json!({"high_risk_disease": true, "poor_status": true, "weight_loss": true}),
        4,
        High,
    );

    let c = filled("nutrition_mna_sf", adult(70, "male"));
    for (score, level) in [
        (14, Normal),
        (12, Normal),
        (11, Moderate),
        (8, Moderate),
        (7, High),
    ] {
        assert_eq!(
            c.conclusion(json!({"total_score": score})).1,
            level,
            "{score}"
        );
    }
}

#[test]
fn pregnancy_nutrition() {
    let c =
        filled("nutrition_pregnancy", adult(25, "female")).set(json!({"arm_circumference": 26}));
    c.level(json!({"trimester": "2"}), Normal);
    c.level(json!({"arm_circumference": 23.4}), Moderate);
    c.level(json!({"arm_circumference": 23.5}), Normal);
    c.level(json!({"prepregnancy_bmi": 18.4}), High);
    c.level(json!({"haemoglobin": 10.9}), Moderate);
    c.level(json!({"haemoglobin": 9.9}), High);
    c.level(json!({"trimester": "1", "monthly_gain": 1}), Normal);
    c.level(json!({"trimester": "2", "monthly_gain": 1}), High);
}

#[test]
fn colorectal() {
    let c = filled("colorectal_cancer", adult(49, "female"));
    c.expect(json!({}), 0, Normal);
    c.expect(json!({"smoking": "ever"}), 1, Normal);
    c.expect(json!({"family_history": "yes"}), 2, Moderate);
    let man = filled("colorectal_cancer", adult(50, "male"));
    man.expect(json!({}), 3, Moderate);
    man.expect(json!({"smoking": "ever"}), 4, High);
    filled("colorectal_cancer", adult(70, "male")).expect(
        json!({"family_history": "yes", "smoking": "ever"}),
        7,
        High,
    );
    // A finding decides, whatever the score.
    c.level(json!({"occult_blood": "positive"}), High);
    c.level(json!({"rectal_exam": "mass"}), Critical);
}

#[test]
fn tuberculosis() {
    let c = filled("tuberculosis", adult(30, "male"));
    c.level(json!({}), Normal);
    // Any one symptom is enough.
    for symptom in ["cough", "fever", "weight_loss", "night_sweats"] {
        c.level(json!({symptom: true}), High);
    }
    c.level(json!({"chest_xray": "tb"}), High);
    c.level(
        json!({"contact": "household", "contact_type": "clinical"}),
        Moderate,
    );
    c.level(json!({"hiv": true}), Moderate);
}

/// The case definitions of the WHO, 22 July 2022.
#[test]
fn covid19() {
    let c = filled("covid19", adult(40, "female"));
    c.level(json!({}), Normal);
    // Fever and cough, or any three symptoms.
    c.level(json!({"fever": true}), Normal);
    c.level(json!({"fever": true, "headache": true}), Normal);
    c.concludes(json!({"fever": true, "cough": true}), "Suspek Covid-19");
    let three = json!({"coryza": true, "headache": true, "fatigue": true});
    c.concludes(three, "Suspek Covid-19");
    c.concludes(json!({"contact_case": true}), "Suspek Covid-19");
    c.concludes(json!({"sari": true}), "Suspek Covid-19");
    // Travel alone is recorded and decides nothing.
    c.level(
        json!({"travel": true, "travel_area": "Kota Contoh", "arrival_date": "2026-01-01"}),
        Normal,
    );
    c.concludes(
        json!({"fever": true, "cough": true, "cluster": true}),
        "Probable Covid-19",
    );
    // A positive NAAT is enough; a rapid test needs symptoms or contact.
    c.concludes(json!({"naat": "positive"}), "Konfirmasi Covid-19");
    c.concludes(json!({"antigen": "positive"}), "Suspek Covid-19");
    c.concludes(
        json!({"antigen": "positive", "contact_case": true}),
        "Konfirmasi Covid-19",
    );
    // A negative NAAT leaves the criteria standing and says so.
    let r = c
        .clone()
        .set(json!({"fever": true, "cough": true, "naat": "negative"}))
        .run();
    assert_eq!(r.result.conclusion.unwrap().label, "Suspek Covid-19");
    assert_eq!(r.result.alerts.len(), 1);
}

#[test]
fn covid19_case_and_care() {
    let c = filled("covid19_case", adult(40, "male"));
    c.concludes(json!({}), "Suspek");
    c.concludes(json!({"case_status": "confirmed"}), "Konfirmasi");
    c.concludes(
        json!({"case_status": "confirmed", "ending": "died",
               "died_on": "2026-01-03", "death_cause": "Gagal napas"}),
        "Meninggal",
    );
    let c = filled("covid19_treatment", adult(40, "male"));
    let r = c
        .clone()
        .set(json!({"days_icu_ventilator": 3, "days_negative": 7}))
        .run();
    assert_eq!(r.answers["days_total"], 10);
    // What was done with the body is asked only after a death.
    assert!(!r.asked.contains(&"body_bag"));
    let r = c.clone().set(json!({"died": true})).run();
    assert!(r.asked.contains(&"body_bag"));
}

#[test]
fn blood_pressure() {
    let c = filled("hypertension", adult(50, "male"));
    let bp = |s: i32, d: i32| json!({"systolic": s, "diastolic": d});
    c.level(bp(129, 84), Normal);
    c.level(bp(130, 70), Moderate);
    c.level(bp(120, 85), Moderate);
    assert_eq!(c.conclusion(bp(140, 80)).0, "Hipertensi derajat 1");
    assert_eq!(c.conclusion(bp(120, 90)).0, "Hipertensi derajat 1");
    assert_eq!(c.conclusion(bp(160, 80)).0, "Hipertensi derajat 2");
    assert_eq!(c.conclusion(bp(150, 100)).0, "Hipertensi derajat 2");
    c.level(bp(180, 90), Critical);
}

#[test]
fn glucose() {
    let c = filled("diabetes", adult(50, "male"));
    c.level(json!({}), Low);
    c.level(json!({"fasting_glucose": 99}), Normal);
    c.level(json!({"fasting_glucose": 100}), Moderate);
    c.level(json!({"fasting_glucose": 126}), High);
    c.level(json!({"hba1c": 5.6}), Normal);
    c.level(json!({"hba1c": 5.7}), Moderate);
    c.level(json!({"hba1c": 6.5}), High);
    c.level(json!({"random_glucose": 199}), Normal);
    c.level(json!({"random_glucose": 200}), High);
}

#[test]
fn body_mass_index() {
    let c = filled("obesity", adult(40, "female")).set(json!({"height": 160, "waist": 70}));
    // 160 cm: 18.5 is 47.4 kg, 23 is 58.9, 25 is 64, 30 is 76.8.
    for (kg, level) in [
        (47.0, Moderate),
        (47.4, Normal),
        (58.7, Normal),
        (58.9, Moderate),
        (64.0, High),
    ] {
        c.level(json!({"weight": kg}), level);
    }
    assert_eq!(c.conclusion(json!({"weight": 76.8})).0, "Obesitas II");
    let waist = |sex, cm| {
        filled("obesity", adult(40, sex))
            .set(json!({"waist": cm}))
            .run()
            .result
            .alerts
            .len()
    };
    assert_eq!((waist("female", 79), waist("female", 80)), (0, 1));
    assert_eq!((waist("male", 89), waist("male", 90)), (0, 1));
}

/// WHO 2024, in g/dL: the lowest value without anaemia, without moderate
/// and without severe anaemia.
#[test]
fn anaemia() {
    let groups = [
        (child(12, "male"), json!({}), 10.5, 9.5, 7.0),
        (child(24, "male"), json!({}), 11.0, 10.0, 7.0),
        (child(5 * YEAR, "female"), json!({}), 11.5, 11.0, 8.0),
        (child(12 * YEAR, "female"), json!({}), 12.0, 11.0, 8.0),
        (adult(15, "female"), json!({}), 12.0, 11.0, 8.0),
        (adult(15, "male"), json!({}), 13.0, 11.0, 8.0),
        (
            adult(25, "female"),
            json!({"pregnancy": "t1"}),
            11.0,
            10.0,
            7.0,
        ),
        (
            adult(25, "female"),
            json!({"pregnancy": "t2"}),
            10.5,
            9.5,
            7.0,
        ),
        (
            adult(25, "female"),
            json!({"pregnancy": "t3"}),
            11.0,
            10.0,
            7.0,
        ),
    ];
    for (subject, extra, normal, moderate, severe) in groups {
        let c = filled("anaemia", subject).set(extra);
        let below = |v: f64| json!({"haemoglobin": v - 0.1});
        c.level(json!({"haemoglobin": normal}), Normal);
        c.level(below(normal), Moderate);
        assert_eq!(c.conclusion(below(normal)).0, "Anemia ringan");
        assert_eq!(c.conclusion(below(moderate)).0, "Anemia sedang");
        assert_eq!(
            c.conclusion(json!({"haemoglobin": severe})).0,
            "Anemia sedang"
        );
        c.level(below(severe), Critical);
    }
}

#[test]
fn lung_cancer_eligibility() {
    let smoker = json!({"smoking": "current", "cigarettes": 20, "smoking_years": 20});
    filled("lung_cancer", adult(50, "male")).level(smoker.clone(), High);
    filled("lung_cancer", adult(80, "male")).level(smoker.clone(), High);
    filled("lung_cancer", adult(49, "male")).level(smoker.clone(), Moderate);
    filled("lung_cancer", adult(81, "male")).level(smoker, Moderate);
    let former = |years| json!({"smoking": "former", "cigarettes": 20, "smoking_years": 30, "quit_years": years});
    filled("lung_cancer", adult(60, "male")).level(former(15), High);
    filled("lung_cancer", adult(60, "male")).level(former(16), Moderate);
    filled("lung_cancer", adult(60, "male")).level(json!({"haemoptysis": true}), High);
}

#[test]
fn thalassaemia() {
    let c = filled("thalassaemia", adult(20, "female")).set(json!({"mcv": 85, "mch": 29}));
    c.level(json!({}), Normal);
    c.level(json!({"mcv": 79.9}), High);
    c.level(json!({"mch": 26.9}), High);
    c.level(json!({"mcv": 70, "hb_analysis": "normal"}), Normal);
    c.level(json!({"family_history": true}), Moderate);
}

#[test]
fn child_questionnaire_scores() {
    let c = filled("sdq", child(10 * YEAR, "male"));
    let scales = |version: &str, total: i32| {
        json!({"version": version, "emotional": total / 2, "conduct": total - total / 2,
               "hyperactivity": 0, "peer": 0, "prosocial": 10})
    };
    for (version, borderline, abnormal) in
        [("parent", 14, 17), ("teacher", 12, 16), ("self", 16, 20)]
    {
        c.level(scales(version, borderline - 1), Normal);
        c.level(scales(version, borderline), Moderate);
        c.level(scales(version, abnormal), High);
    }
    // The strengths scale is not part of the difficulties.
    assert_eq!(
        c.clone().set(scales("parent", 10)).run().result.scores[0].value,
        10
    );
    filled("kmpe", child(48, "male")).level(json!({"yes_answers": 1}), Moderate);
    filled("kmpe", child(48, "male")).level(json!({"yes_answers": 2}), High);
    filled("acrs", child(48, "male")).level(json!({"total_score": 13}), High);
    filled("esat", child(18, "male")).level(json!({"failed_items": 3}), High);
}

#[test]
fn cancer_findings() {
    let c = filled("breast_cancer", adult(40, "female"));
    c.level(json!({}), Normal);
    c.level(json!({"family_history": true}), Moderate);
    c.level(json!({"lump": "left", "hard_or_fixed": false}), High);
    c.level(json!({"lump": "left", "hard_or_fixed": true}), Critical);
    let c = filled("cervical_cancer", adult(40, "female"));
    c.level(json!({}), Low);
    c.level(json!({"via": "negative"}), Normal);
    c.level(json!({"via": "positive"}), High);
    c.level(json!({"via": "suspicious"}), Critical);
    c.level(json!({"via": "negative", "contact_bleeding": true}), High);
}

#[test]
fn first_contact() {
    let c = filled("outpatient_entry", adult(40, "male"));
    c.level(json!({}), Normal);
    c.level(json!({"breathing": "short"}), Critical);
    c.level(json!({"cough": true, "cough_days": 14}), High);
    c.level(json!({"cough": true, "cough_days": 3}), Normal);
    c.level(json!({"unsteady": true}), Low);
    c.level(json!({"unsteady": true, "walking_aid": true}), Moderate);
}

#[test]
fn senses_and_teeth() {
    let c = filled("vision", adult(40, "male"));
    c.level(json!({}), Normal);
    c.level(json!({"left_eye": "mild", "pinhole": "improved"}), Moderate);
    c.level(json!({"left_eye": "severe", "right_eye": "blind"}), High);
    let c = filled("hearing", adult(40, "male"));
    c.level(json!({"whisper_left": "impaired"}), High);
    c.level(
        json!({"whisper_left": "impaired", "ear_wax": "left"}),
        Moderate,
    );
    let c = filled("dental_adult", adult(40, "male"));
    c.level(json!({}), Normal);
    c.level(json!({"decayed_teeth": 1}), High);
    c.level(json!({"lesion": true}), Critical);
}
