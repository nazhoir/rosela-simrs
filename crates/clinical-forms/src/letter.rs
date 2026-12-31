// SPDX-License-Identifier: AGPL-3.0-or-later
//! Fills the text of a letter or a consent with the answers and the facts
//! about the patient, the visit and the facility.

use crate::evaluate::{Answers, Context, Subject, holds};
use crate::model::{Definition, Item, ItemKind};
use serde_json::Value;
use std::collections::BTreeMap;

/// What a text can name besides the answers.
pub const FACTS: [&str; 13] = [
    "patient.name",
    "patient.mrn",
    "patient.sex",
    "patient.age",
    "patient.birth_place",
    "patient.birth_date",
    "patient.occupation",
    "patient.address",
    "visit.unit",
    "visit.date",
    "author.name",
    "facility.name",
    "today",
];

/// The facts by name; what is not known is left out and reads as dots.
pub type Facts = BTreeMap<&'static str, String>;

const UNKNOWN: &str = "................";

const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// `2026-12-31` as people write it: 31 Desember 2026.
pub fn day(iso: &str) -> String {
    let mut parts = iso.splitn(3, '-');
    let (y, m, d) = (parts.next(), parts.next(), parts.next());
    let month = m
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|m| MONTHS.get(m.wrapping_sub(1)));
    match (y, month, d.and_then(|d| d.parse::<u8>().ok())) {
        (Some(y), Some(month), Some(d)) => format!("{d} {month} {y}"),
        _ => iso.to_owned(),
    }
}

/// An answer as it reads within a sentence.
fn text_of(item: &Item, value: &Value) -> String {
    let label = |v: &str| {
        item.options
            .iter()
            .find(|o| o.value == v)
            .map_or_else(|| v.to_owned(), |o| o.label.clone())
    };
    match value {
        Value::Bool(b) => if *b { "ya" } else { "tidak" }.to_owned(),
        Value::Number(n) => {
            let n = n.to_string().replace('.', ",");
            match &item.unit {
                Some(u) => format!("{n} {u}"),
                None => n,
            }
        }
        Value::String(s) if item.kind == ItemKind::Date => day(s),
        Value::String(s) => label(s),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .map(label)
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

/// The paragraphs that apply, with every place filled in.
pub fn render(
    form: &Definition,
    answers: &Answers,
    subject: Subject<'_>,
    facts: &Facts,
) -> Vec<String> {
    let Some(letter) = &form.letter else {
        return Vec::new();
    };
    let x = Context {
        answers,
        scores: &[],
        subject,
    };
    letter
        .paragraphs
        .iter()
        .filter(|p| p.when.as_ref().is_none_or(|c| holds(c, &x)))
        .filter_map(|p| fill(&p.text, form, answers, facts))
        .collect()
}

fn fill(text: &str, form: &Definition, answers: &Answers, facts: &Facts) -> Option<String> {
    let mut out = String::new();
    let (mut asked, mut given) = (0, 0);
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        let (name, after) = after.split_once('}')?;
        out.push_str(before);
        if let Some(item) = form.items().find(|i| i.id == name) {
            asked += 1;
            if let Some(v) = answers.get(name) {
                given += 1;
                out.push_str(&text_of(item, v));
            } else {
                out.push_str(UNKNOWN);
            }
        } else {
            out.push_str(facts.get(name).map_or(UNKNOWN, String::as_str));
        }
        rest = after;
    }
    out.push_str(rest);
    // Nothing was answered: the paragraph would say nothing.
    (asked == 0 || given > 0).then_some(out)
}
