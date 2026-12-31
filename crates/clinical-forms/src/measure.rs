// SPDX-License-Identifier: AGPL-3.0-or-later
//! Adds up many records of one form: totals of its numbers and its rates.

use crate::evaluate::Answers;
use crate::model::{Definition, ItemKind, Measure};
use serde_json::Value;

/// What records of a form add up to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    pub records: usize,
    /// Each number of the form that was answered at least once.
    pub totals: Vec<(String, f64)>,
    /// Each measure with what it counted, and its rate when there was
    /// anything to count over.
    pub rates: Vec<Rate>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    pub measure: String,
    pub count: f64,
    pub of: f64,
    pub value: Option<f64>,
}

/// Yes, no, or neither: not asked, left open or not applicable.
fn met(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s == "yes" => Some(true),
        Value::String(s) if s == "no" => Some(false),
        _ => None,
    }
}

fn rate(m: &Measure, records: &[Answers]) -> Rate {
    let add = |ids: &[String], one: &dyn Fn(&Value) -> f64| -> f64 {
        records
            .iter()
            .flat_map(|a| ids.iter().filter_map(|id| a.get(id)))
            .map(one)
            .sum()
    };
    let count = add(&m.count, &|v| {
        v.as_f64()
            .unwrap_or_else(|| f64::from(u8::from(met(v) == Some(true))))
    });
    let of = add(&m.of, &|v| {
        v.as_f64()
            .unwrap_or_else(|| f64::from(u8::from(met(v).is_some())))
    });
    Rate {
        measure: m.id.clone(),
        count,
        of,
        value: (of > 0.0).then(|| (count / of * f64::from(m.per) * 100.0).round() / 100.0),
    }
}

pub fn tally(form: &Definition, records: &[Answers]) -> Tally {
    let totals = form
        .items()
        .filter(|i| matches!(i.kind, ItemKind::Number | ItemKind::Calculated))
        .filter_map(|i| {
            let given: Vec<f64> = records
                .iter()
                .filter_map(|a| a.get(&i.id).and_then(Value::as_f64))
                .collect();
            (!given.is_empty()).then(|| (i.id.clone(), given.iter().sum()))
        })
        .collect();
    Tally {
        records: records.len(),
        totals,
        rates: form.measures.iter().map(|m| rate(m, records)).collect(),
    }
}

/// How an answer to a choice reads; the value itself when it is not one.
pub fn label_of(form: &Definition, item: &str, value: &str) -> String {
    form.items()
        .find(|i| i.id == item)
        .and_then(|i| i.options.iter().find(|o| o.value == value))
        .map_or_else(|| value.to_owned(), |o| o.label.clone())
}
