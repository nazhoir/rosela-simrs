// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scores and cut-offs of assessments, observations and criteria, against
//! their sources.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use common::{Case, adult, child, filled};
use rosela_clinical_forms::Level::{self, Critical, High, Low, Moderate, Normal};
use serde_json::{Value, json};

fn level(c: &Case) -> Level {
    c.run().result.conclusion.unwrap().level
}

fn score(c: &Case, id: &str) -> i32 {
    let r = c.run().result;
    r.scores.iter().find(|s| s.id == id).unwrap().value
}

#[test]
fn news2_scores_each_vital_sign() {
    let c = filled("news2", adult(60, "male")).set(json!({"spo2": 97, "temperature": 37}));
    assert_eq!(score(&c, "total"), 0);
    assert_eq!(level(&c), Normal);
    // Both sides of every limit in the RCP chart.
    for (item, values) in [
        (
            "respiratory_rate",
            &[
                (8.0, 3),
                (9.0, 1),
                (11.0, 1),
                (12.0, 0),
                (20.0, 0),
                (21.0, 2),
                (24.0, 2),
                (25.0, 3),
            ][..],
        ),
        (
            "spo2",
            &[
                (91.0, 3),
                (92.0, 2),
                (93.0, 2),
                (94.0, 1),
                (95.0, 1),
                (96.0, 0),
            ],
        ),
        (
            "systolic",
            &[
                (90.0, 3),
                (91.0, 2),
                (100.0, 2),
                (101.0, 1),
                (110.0, 1),
                (111.0, 0),
                (219.0, 0),
                (220.0, 3),
            ],
        ),
        (
            "pulse",
            &[
                (40.0, 3),
                (41.0, 1),
                (50.0, 1),
                (51.0, 0),
                (90.0, 0),
                (91.0, 1),
                (110.0, 1),
                (111.0, 2),
                (130.0, 2),
                (131.0, 3),
            ],
        ),
        (
            "temperature",
            &[
                (35.0, 3),
                (35.1, 1),
                (36.0, 1),
                (36.1, 0),
                (38.0, 0),
                (38.1, 1),
                (39.0, 1),
                (39.1, 2),
            ],
        ),
    ] {
        for (value, points) in values {
            let c = c.clone().set(json!({ item: value }));
            assert_eq!(score(&c, "total"), *points, "{item} {value}");
        }
    }
    assert_eq!(score(&c.clone().set(json!({"oxygen": true})), "total"), 2);
    assert_eq!(score(&c.set(json!({"acvpu": "confusion"})), "total"), 3);
}

#[test]
fn news2_has_a_second_oxygen_scale() {
    let c = filled("news2", adult(70, "male")).set(json!({"hypercapnic": true}));
    for (spo2, oxygen, points) in [
        (83, false, 3),
        (84, false, 2),
        (86, false, 1),
        (88, false, 0),
        (92, true, 2),
        (97, false, 0),
        (93, true, 3),
        (95, true, 4),
        (97, true, 5),
    ] {
        let c = c
            .clone()
            .set(json!({"spo2_scale2": spo2, "oxygen": oxygen}));
        assert_eq!(score(&c, "total"), points, "{spo2} {oxygen}");
    }
}

#[test]
fn news2_calls_for_help() {
    let c = filled("news2", adult(60, "male")).set(json!({"spo2": 97, "temperature": 37}));
    // One point, a single red score, five and seven.
    assert_eq!(level(&c.clone().set(json!({"spo2": 95}))), Low);
    let r = c
        .clone()
        .set(json!({"spo2": 91}))
        .run()
        .result
        .conclusion
        .unwrap();
    assert_eq!(
        (r.level, r.label.as_str()),
        (High, "Satu parameter bernilai 3")
    );
    let five = c.set(json!({"spo2": 92, "pulse": 91, "oxygen": true}));
    assert_eq!((score(&five, "total"), level(&five)), (5, High));
    let seven = five.set(json!({"pulse": 131}));
    assert_eq!((score(&seven, "total"), level(&seven)), (7, Critical));
}

#[test]
fn other_early_warnings() {
    let pews = filled("pews", child(48, "male"));
    for (answers, expected) in [
        (json!({}), Normal),
        (json!({"behaviour": "2", "nebuliser": true}), High),
        (json!({"behaviour": "2", "cardiovascular": "1"}), Moderate),
        (json!({"respiratory": "3"}), Critical),
    ] {
        assert_eq!(
            level(&pews.clone().set(answers.clone())),
            expected,
            "{answers}"
        );
    }
    let meows = filled("meows", adult(28, "female")).set(json!({"spo2": 98}));
    for (answers, expected) in [
        (json!({}), Normal),
        (json!({"pulse": 100}), Moderate),
        (json!({"pulse": 100, "systolic": 150}), High),
        (json!({"systolic": 161}), Critical),
        (json!({"spo2": 94}), Critical),
        (json!({"diastolic": 101}), Critical),
        (json!({"neuro": "pain"}), Critical),
    ] {
        assert_eq!(
            level(&meows.clone().set(answers.clone())),
            expected,
            "{answers}"
        );
    }
    let baby = filled("neonate_warning", child(0, "female")).set(json!({"respiratory_rate": 45}));
    for (answers, expected) in [
        (json!({}), Normal),
        (json!({"respiratory_rate": 60}), Critical),
        (json!({"temperature": 37.5}), Critical),
        (json!({"temperature": 36.4}), High),
        (json!({"temperature": 35.4}), Critical),
        (json!({"not_feeding": true}), Critical),
    ] {
        assert_eq!(
            level(&baby.clone().set(answers.clone())),
            expected,
            "{answers}"
        );
    }
}

#[test]
fn grace_adds_age_and_findings() {
    // 65 years 55, pulse 80 7, systolic 130 37, creatinine 1.0 8, Killip I.
    let c = filled("grace", adult(65, "male")).set(json!({"systolic": 130, "creatinine": 1.0}));
    assert_eq!((score(&c, "total"), level(&c)), (107, Low));
    let c = c.set(json!({"st_deviation": true}));
    assert_eq!((score(&c, "total"), level(&c)), (137, Moderate));
    let c = c.set(json!({"markers": true, "killip": "4", "arrest": true}));
    assert_eq!((score(&c, "total"), level(&c)), (137 + 15 + 64 + 43, High));
    let young = filled("grace", adult(39, "male"))
        .set(json!({"systolic": 200, "pulse": 60, "creatinine": 0.3}));
    assert_eq!(score(&young, "total"), 2, "the lowest score there is");
}

#[test]
fn recovery_scores() {
    let best = filled("aldrette", adult(40, "male"));
    assert_eq!((score(&best, "total"), level(&best)), (10, Normal));
    let c = best.set(json!({"oxygen": "1", "activity": "1"}));
    assert_eq!((score(&c, "total"), level(&c)), (8, High));
    let c = filled("steward", child(60, "male")).set(json!({"airway": "1"}));
    assert_eq!((score(&c, "total"), level(&c)), (5, Normal));
    let b = filled("bromage", adult(40, "male")).set(json!({"grade": "3"}));
    assert_eq!(level(&b), High);
}

#[test]
fn obstetric_scores() {
    let c = filled("bishop", adult(28, "female"));
    assert_eq!((score(&c, "total"), level(&c)), (0, Moderate));
    let c =
        c.set(json!({"dilatation": "3", "effacement": "3", "station": "2", "consistency": "1"}));
    assert_eq!((score(&c, "total"), level(&c)), (9, Normal));
    // Under 40 only, then everything in favour.
    let c = filled("tolac_admission", adult(30, "female")).set(json!({"vaginal_birth": "none",
        "cs_reason": "failure", "effacement": "low", "dilatation": "narrow"}));
    assert_eq!(score(&c, "total"), 2);
    let best = filled("tolac_admission", adult(30, "female"));
    assert_eq!(score(&best, "total"), 10);
}

#[test]
fn risk_scales() {
    let barthel = filled("barthel", adult(70, "male"));
    assert_eq!((score(&barthel, "total"), level(&barthel)), (0, Critical));
    let all = json!({"bowels": "2", "bladder": "2", "grooming": "1", "toilet": "2", "feeding": "2",
        "transfer": "3", "mobility": "3", "dressing": "2", "stairs": "2", "bathing": "1"});
    let best = barthel.set(all);
    assert_eq!((score(&best, "total"), level(&best)), (20, Normal));
    assert_eq!(level(&best.set(json!({"bathing": "0"}))), Low);

    let braden = |s: [i32; 6]| {
        filled("pressure_injury", adult(70, "male")).set(json!({"sensory": s[0], "moisture": s[1],
            "activity": s[2], "mobility": s[3], "nutrition": s[4], "friction": s[5]}))
    };
    for (given, total, expected) in [
        ([4, 4, 4, 4, 4, 3], 23, Normal),
        ([3, 3, 3, 3, 3, 3], 18, Low),
        ([2, 2, 3, 3, 2, 2], 14, Moderate),
        ([2, 2, 2, 2, 2, 2], 12, High),
        ([1, 2, 2, 2, 1, 1], 9, Critical),
    ] {
        let c = braden(given);
        assert_eq!((score(&c, "total"), level(&c)), (total, expected));
    }
    let morse = filled("fall_adult", adult(50, "male"));
    assert_eq!(level(&morse), Normal);
    assert_eq!(
        level(&morse.clone().set(json!({"history": "25"}))),
        Moderate
    );
    assert_eq!(
        level(&morse.set(json!({"history": "25", "iv": "20"}))),
        High
    );
    let tug = filled("fall_older", adult(70, "male")).set(json!({"able": true}));
    assert_eq!(level(&tug.clone().set(json!({"seconds": 11.9}))), Low);
    assert_eq!(level(&tug.set(json!({"seconds": 12}))), High);
    assert_eq!(
        level(&filled("fall_older", adult(70, "male"))),
        High,
        "cannot do the test"
    );
}

#[test]
fn dehydration_needs_two_signs() {
    let c = filled("dehydration", child(18, "male"));
    for (answers, expected) in [
        (json!({"eyes": "sunken"}), Normal),
        (json!({"eyes": "sunken", "skin_pinch": "slow"}), High),
        (json!({"eyes": "sunken", "state": "lethargic"}), Critical),
        (json!({"state": "irritable", "thirst": "poor"}), High),
    ] {
        assert_eq!(
            level(&c.clone().set(answers.clone())),
            expected,
            "{answers}"
        );
    }
}

#[test]
fn a_suicide_risk_is_asked_about_now() {
    let c = filled("suicide_risk", adult(30, "male"));
    assert!(!c.run().asked.contains(&"now"));
    assert_eq!(level(&c), Normal);
    let c = c.set(json!({"attempt": true}));
    assert!(c.run().asked.contains(&"now"));
    assert_eq!(level(&c), High);
    assert_eq!(level(&c.set(json!({"now": true}))), Critical);
}

#[test]
fn criteria_and_check_lists() {
    let icu = filled("icu_admission", adult(50, "male"));
    assert_eq!(level(&icu), Normal);
    assert_eq!(level(&icu.set(json!({"shock": true}))), High);
    let out = filled("icu_discharge", adult(50, "male"));
    assert_eq!(level(&out), Moderate);
    let all = json!({"breathing": true, "circulation": true, "neuro": true, "no_monitoring": true,
        "ward_ready": true});
    assert_eq!(level(&out.set(all)), Normal);

    let lysis =
        filled("fibrinolytic", adult(50, "male")).set(json!({"stemi": true, "onset_hours": 3}));
    for (answers, expected) in [
        (json!({}), Normal),
        (json!({"onset_hours": 12.1}), High),
        (json!({"pci_120": true}), High),
        (json!({"surgery": true}), Moderate),
        (json!({"surgery": true, "ich": true}), Critical),
    ] {
        assert_eq!(
            level(&lysis.clone().set(answers.clone())),
            expected,
            "{answers}"
        );
    }
}

#[test]
fn nothing_is_alarming_before_it_is_answered() {
    for d in rosela_clinical_forms::all() {
        let r = Case::new(&d.code, adult(30, "female")).run().result;
        assert!(r.alerts.is_empty(), "{}: {:?}", d.code, r.alerts);
    }
}

#[test]
fn fluids_and_pressures_are_worked_out() {
    let c = Case::new("fluid_balance", adult(40, "male"))
        .set(json!({"oral": 500, "infusion": 1000, "urine": 900}));
    let a = c.run().answers;
    let get = |id: &str| a.get(id).and_then(Value::as_i64);
    assert_eq!(
        (get("intake"), get("output"), get("balance")),
        (Some(1500), Some(900), Some(600))
    );
    let a = Case::new("fluid_balance", adult(40, "male")).run().answers;
    assert!(a.is_empty(), "nothing given is not a balance of zero");
    let a = filled("anaesthesia_monitoring", adult(40, "male"))
        .run()
        .answers;
    assert_eq!(a.get("map").and_then(Value::as_i64), Some(93));
}

#[test]
fn phrases_are_kept_once_and_in_order() {
    let c = Case::new("nursing_outpatient", adult(40, "male"));
    let r = c
        .clone()
        .set(json!({"nursing_problems": [" Nyeri akut ", "", "Cemas", "Nyeri akut"]}))
        .run();
    assert_eq!(
        r.answers["nursing_problems"],
        json!(["Nyeri akut", "Cemas"])
    );
    let many: Vec<String> = (0..51).map(|n| n.to_string()).collect();
    assert_eq!(
        c.clone().set(json!({"nursing_problems": many})).errors(),
        [("nursing_problems", "form.too_many_phrases")]
    );
    assert_eq!(
        c.set(json!({"nursing_problems": "x"})).errors(),
        [("nursing_problems", "form.answer_invalid")]
    );
}

#[test]
fn a_transfusion_is_stopped_for_a_reaction() {
    let c = filled("transfusion_monitoring", adult(40, "female"))
        .set(json!({"two_checks": true, "temperature_before": 36.8, "signs": ["none"]}));
    let worst = |given: Value| {
        c.clone()
            .set(given)
            .run()
            .result
            .alerts
            .iter()
            .map(|a| a.level)
            .max()
    };
    assert_eq!(worst(json!({"temperature": 37.7})), None, "below 38");
    assert_eq!(worst(json!({"temperature": 38.0})), Some(Level::High));
    let warm = json!({"temperature_before": 37.5, "temperature": 38.4});
    assert_eq!(worst(warm), None, "it rose by less than one degree");
    assert_eq!(worst(json!({"signs": ["itch"]})), Some(Level::Moderate));
    let severe = json!({"signs": ["itch", "dyspnoea"]});
    assert_eq!(worst(severe), Some(Level::Critical));
    assert_eq!(worst(json!({"two_checks": false})), Some(Level::Critical));
}

#[test]
fn dialysis_is_held_against_its_target() {
    let c = filled("haemodialysis_session", adult(50, "male"))
        .set(json!({"weight_before": 62.4, "weight_after": 60.1}));
    let r = c.run();
    assert_eq!(
        r.answers.get("weight_change").and_then(Value::as_f64),
        Some(2.3)
    );
    assert!(r.result.alerts.is_empty(), "{:?}", r.result.alerts);
    let alerts = |v: Value| c.clone().set(v).run().result.alerts.len();
    assert_eq!(alerts(json!({"kt_v": 1.2})), 0);
    assert_eq!(alerts(json!({"kt_v": 1.19})), 1);
    assert_eq!(alerts(json!({"hbsag": "reactive"})), 1);
}

/// Nine of the fourteen criteria of Statistics Indonesia.
#[test]
fn a_poor_household_meets_nine_criteria() {
    let c = filled("social_aid_assessment", adult(50, "male")).set(json!({
        "area": 10, "floor": "tile", "wall": "plaster", "toilet": "own"
    }));
    assert_eq!(score(&c, "criteria"), 0);
    let eight = json!({
        "low_education": true, "low_income": true, "area": 7.9, "floor": "earth",
        "wall": "bare", "toilet": "shared", "lighting": "other", "water": "unprotected"
    });
    let c = c.set(eight);
    assert_eq!(score(&c, "criteria"), 8);
    assert_eq!(level(&c), Level::Normal);
    let c = c.set(json!({"fuel": "wood"}));
    assert_eq!(level(&c), Level::Moderate);
    let c = c.set(json!({
        "rare_protein": true, "few_meals": true, "few_clothes": true, "no_care": true,
        "no_savings": true
    }));
    assert_eq!(score(&c, "criteria"), 14);
}
