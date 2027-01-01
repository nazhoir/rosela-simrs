// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fills forms for the scoring tests.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use rosela_clinical_forms::{
    Answers, Checked, Definition, ItemKind, Level, Subject, evaluate, find,
};
use serde_json::{Value, json};

pub fn child(age_months: i32, sex: &'static str) -> Subject<'static> {
    Subject { age_months, sex }
}

pub fn adult(years: i32, sex: &'static str) -> Subject<'static> {
    child(years * 12, sex)
}

#[derive(Clone)]
pub struct Case {
    form: &'static Definition,
    subject: Subject<'static>,
    answers: Answers,
}

/// A form with every question answered the way that raises nothing: no, the
/// first option, and an ordinary number.
pub fn filled(code: &str, subject: Subject<'static>) -> Case {
    let mut c = Case::new(code, subject);
    for i in c.form.items().filter(|i| !i.optional) {
        let ordinary = match i.id.as_str() {
            "systolic" => 120.0,
            "diastolic" => 80.0,
            "respiratory_rate" => 18.0,
            "temperature" => 36.8,
            "pulse" => 80.0,
            "haemoglobin" => 14.0,
            "weight" => 55.0,
            "height" => 160.0,
            "functional_teeth" | "teeth_present" => 20.0,
            _ => i.min.unwrap_or_default(),
        };
        let v = match i.kind {
            ItemKind::YesNo => json!(false),
            ItemKind::Choice => json!(i.options[0].value),
            ItemKind::Number => json!(ordinary),
            ItemKind::Date => json!("2026-01-02"),
            ItemKind::Text | ItemKind::LongText => json!("x"),
            ItemKind::Multi | ItemKind::Phrases | ItemKind::Calculated => continue,
        };
        c.answers.insert(i.id.clone(), v);
    }
    c
}

impl Case {
    pub fn new(code: &str, subject: Subject<'static>) -> Self {
        Self {
            form: find(code).unwrap_or_else(|| panic!("no form {code}")),
            subject,
            answers: Answers::new(),
        }
    }

    pub fn set(mut self, given: Value) -> Self {
        for (k, v) in given.as_object().unwrap() {
            self.answers.insert(k.clone(), v.clone());
        }
        self
    }

    pub fn run(&self) -> Checked<'static> {
        evaluate(self.form, &self.answers, self.subject).unwrap()
    }

    pub fn errors(&self) -> Vec<(&'static str, &'static str)> {
        evaluate(self.form, &self.answers, self.subject)
            .unwrap_err()
            .into_iter()
            .map(|e| (e.item, e.code))
            .collect()
    }

    /// The conclusion with these answers changed.
    pub fn conclusion(&self, change: Value) -> (String, Level) {
        for id in change.as_object().unwrap().keys() {
            assert!(self.form.items().any(|i| &i.id == id), "no item {id}");
        }
        let r = self.clone().set(change).run();
        assert!(r.missing.is_empty(), "{}: {:?}", self.form.code, r.missing);
        let c = r.result.conclusion.expect("a conclusion");
        (c.label, c.level)
    }

    #[track_caller]
    pub fn level(&self, change: Value, level: Level) {
        let c = self.conclusion(change.clone());
        assert_eq!(c.1, level, "{}: {change} gives {}", self.form.code, c.0);
    }

    #[track_caller]
    pub fn concludes(&self, change: Value, label: &str) {
        assert_eq!(self.conclusion(change.clone()).0, label, "{change}");
    }

    #[track_caller]
    pub fn expect(&self, change: Value, score: i32, level: Level) {
        self.level(change.clone(), level);
        let r = self.clone().set(change.clone()).run();
        assert_eq!(r.result.scores[0].value, score, "{change}");
    }

    #[track_caller]
    pub fn expect_label(&self, change: Value, score: i32, label: &str) {
        assert_eq!(self.conclusion(change.clone()).0, label, "{change}");
        let r = self.clone().set(change.clone()).run();
        assert_eq!(r.result.scores[0].value, score, "{change}");
    }
}
