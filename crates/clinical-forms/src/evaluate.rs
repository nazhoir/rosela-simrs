// SPDX-License-Identifier: AGPL-3.0-or-later
//! Checks the answers to a form and works out its scores and conclusion.

use crate::model::{Applies, Band, Condition, Definition, Formula, Item, ItemKind, Level, Points};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use utoipa::ToSchema;

pub type Answers = BTreeMap<String, Value>;

/// The patient, as far as scoring needs to know.
#[derive(Debug, Clone, Copy)]
pub struct Subject<'a> {
    pub age_months: i32,
    /// `male`, `female` or `unknown`.
    pub sex: &'a str,
}

/// An answer that cannot be accepted: the item and the error code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid<'d> {
    pub item: &'d str,
    pub code: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = FormOutcome)]
pub struct Outcome {
    pub label: String,
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = FormScoreResult)]
pub struct ScoreResult {
    pub id: String,
    pub label: String,
    pub value: i32,
    /// What the value means, when the form says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[schema(as = FormResult)]
pub struct Evaluation {
    pub scores: Vec<ScoreResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conclusion: Option<Outcome>,
    pub alerts: Vec<Outcome>,
    /// The patient is outside the group the form is meant for.
    pub outside_group: bool,
}

pub(crate) struct Context<'a> {
    pub answers: &'a Answers,
    pub scores: &'a [ScoreResult],
    pub subject: Subject<'a>,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn in_range(value: f64, c: &Condition) -> bool {
    c.gte.is_none_or(|g| value >= g) && c.lt.is_none_or(|l| value < l)
}

pub(crate) fn holds(c: &Condition, x: &Context<'_>) -> bool {
    if let Some(id) = &c.item {
        let Some(answer) = x.answers.get(id) else {
            return false;
        };
        let has = |wanted: &Value| match answer {
            Value::Array(list) => list.contains(wanted),
            one => one == wanted,
        };
        if c.is.as_ref().is_some_and(|w| !has(w)) {
            return false;
        }
        if !c.any_of.is_empty() && !c.any_of.iter().any(|w| has(&Value::from(w.as_str()))) {
            return false;
        }
        if (c.gte.is_some() || c.lt.is_some()) && !number(answer).is_some_and(|n| in_range(n, c)) {
            return false;
        }
    }
    if let Some(id) = &c.score {
        let value = x.scores.iter().find(|s| &s.id == id).map(|s| s.value);
        if !value.is_some_and(|v| in_range(f64::from(v), c)) {
            return false;
        }
    }
    if c.age_months && !in_range(f64::from(x.subject.age_months), c) {
        return false;
    }
    if c.sex.as_deref().is_some_and(|s| s != x.subject.sex) {
        return false;
    }
    if !c.yes_count.is_empty() {
        let n = c
            .yes_count
            .iter()
            .filter(|id| x.answers.get(*id) == Some(&Value::Bool(true)))
            .count();
        if !in_range(n as f64, c) {
            return false;
        }
    }
    c.all.iter().all(|c| holds(c, x))
        && (c.any.is_empty() || c.any.iter().any(|c| holds(c, x)))
        && c.not.as_ref().is_none_or(|c| !holds(c, x))
}

fn round(value: f64, decimals: u8) -> f64 {
    let f = 10f64.powi(i32::from(decimals));
    (value * f).round() / f
}

/// Whole numbers stay whole in JSON, so answers compare and read the same.
fn to_json(value: f64, decimals: u8) -> Value {
    if decimals == 0 {
        Value::from(value.round() as i64)
    } else {
        Value::from(round(value, decimals))
    }
}

fn calculate(item: &Item, answers: &Answers) -> Option<Value> {
    let given: Vec<Option<f64>> = item
        .from
        .iter()
        .map(|id| answers.get(id).and_then(number))
        .collect();
    let formula = item.formula?;
    if matches!(formula, Formula::Sum | Formula::Difference) {
        if given.iter().all(Option::is_none) {
            return None;
        }
        let mut given = given.into_iter().map(Option::unwrap_or_default);
        let value = match formula {
            Formula::Sum => given.sum(),
            _ => given.next()? - given.next()?,
        };
        return Some(to_json(value, item.decimals));
    }
    let (a, b) = ((*given.first()?)?, (*given.get(1)?)?);
    let value = match formula {
        Formula::Bmi if b > 0.0 => a / (b / 100.0).powi(2),
        Formula::Bmi => return None,
        Formula::MeanPressure => (a + 2.0 * b) / 3.0,
        _ => a / 20.0 * b,
    };
    Some(to_json(value, item.decimals))
}

fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        text.get(r)
            .filter(|t| t.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|t| t.parse::<u32>().ok())
    };
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && digits(0..4).is_some_and(|y| y >= 1900)
        && digits(5..7).is_some_and(|m| (1..=12).contains(&m))
        && digits(8..10).is_some_and(|d| (1..=31).contains(&d))
}

/// The answer in its stored form, or the error code.
fn read(item: &Item, given: &Value) -> Result<Option<Value>, &'static str> {
    const INVALID: &str = "form.answer_invalid";
    let known = |v: &str| item.options.iter().any(|o| o.value == v);
    Ok(match (item.kind, given) {
        (_, Value::Null) => None,
        (ItemKind::YesNo, Value::Bool(_)) => Some(given.clone()),
        (ItemKind::Choice, Value::String(s)) if s.is_empty() => None,
        (ItemKind::Choice, Value::String(s)) if known(s) => Some(given.clone()),
        (ItemKind::Multi, Value::Array(list)) => {
            if !list.iter().all(|v| v.as_str().is_some_and(known)) {
                return Err(INVALID);
            }
            // In the order of the form, once each.
            let chosen: Vec<Value> = item
                .options
                .iter()
                .map(|o| Value::from(o.value.as_str()))
                .filter(|v| list.contains(v))
                .collect();
            (!chosen.is_empty()).then_some(Value::Array(chosen))
        }
        (ItemKind::Number, Value::Number(_)) => {
            let n = number(given).ok_or(INVALID)?;
            if item.min.is_some_and(|m| n < m) || item.max.is_some_and(|m| n > m) {
                return Err("form.answer_out_of_range");
            }
            Some(to_json(n, item.decimals))
        }
        (ItemKind::Text | ItemKind::LongText, Value::String(s)) => {
            let max = if item.kind == ItemKind::Text {
                300
            } else {
                4000
            };
            let s = s.trim();
            if s.chars().count() > max {
                return Err("common.too_long");
            }
            (!s.is_empty()).then(|| Value::from(s))
        }
        (ItemKind::Phrases, Value::Array(list)) => {
            let mut chosen: Vec<Value> = Vec::new();
            for v in list {
                let s = v.as_str().ok_or(INVALID)?.trim();
                if s.chars().count() > 500 {
                    return Err("common.too_long");
                }
                let v = Value::from(s);
                if !s.is_empty() && !chosen.contains(&v) {
                    chosen.push(v);
                }
            }
            if chosen.len() > 50 {
                return Err("form.too_many_phrases");
            }
            (!chosen.is_empty()).then_some(Value::Array(chosen))
        }
        (ItemKind::Date, Value::String(s)) if s.is_empty() => None,
        (ItemKind::Date, Value::String(s)) if is_date(s) => Some(given.clone()),
        _ => return Err(INVALID),
    })
}

fn points_of(list: &[Points], x: &Context<'_>) -> i32 {
    list.iter()
        .find(|p| holds(&p.when, x))
        .map_or(0, |p| p.score)
}

fn item_points(item: &Item, x: &Context<'_>) -> i32 {
    let chosen = |v: &Value| {
        item.options
            .iter()
            .find(|o| v.as_str() == Some(o.value.as_str()))
            .and_then(|o| o.score)
            .unwrap_or(0)
    };
    let from_options = match x.answers.get(&item.id) {
        Some(Value::Array(list)) => list.iter().map(chosen).sum(),
        Some(one) => chosen(one),
        None => 0,
    };
    from_options + points_of(&item.points, x)
}

fn band_of(bands: &[Band], value: i32) -> Option<Outcome> {
    bands
        .iter()
        .find(|b| b.min.is_none_or(|m| value >= m) && b.max.is_none_or(|m| value <= m))
        .map(|b| Outcome {
            label: b.label.clone(),
            level: b.level,
            advice: b.advice.clone(),
        })
}

fn outside(applies: Option<&Applies>, s: Subject<'_>) -> bool {
    applies.is_some_and(|a| {
        a.sex.as_deref().is_some_and(|sex| sex != s.sex)
            || a.min_age_months.is_some_and(|m| s.age_months < m)
            || a.below_age_months.is_some_and(|m| s.age_months >= m)
    })
}

/// Answers in their stored form with what they come to.
#[derive(Debug, Clone)]
pub struct Checked<'d> {
    pub answers: Answers,
    pub result: Evaluation,
    /// The questions that apply, given the other answers.
    pub asked: Vec<&'d str>,
    /// Required questions without an answer.
    pub missing: Vec<&'d str>,
}

/// Checks and scores the answers. Answers to questions that are not asked,
/// or are not in the form, are dropped. While a required question is open
/// there is no conclusion, because it could still change.
pub fn evaluate<'d>(
    form: &'d Definition,
    given: &Answers,
    subject: Subject<'_>,
) -> Result<Checked<'d>, Vec<Invalid<'d>>> {
    let mut answers = Answers::new();
    let mut invalid = Vec::new();
    let mut asked = Vec::new();
    let mut missing = Vec::new();
    // In the order of the form: a question may depend on an earlier one.
    for item in form.items() {
        let applies = item.show_if.as_ref().is_none_or(|c| {
            holds(
                c,
                &Context {
                    answers: &answers,
                    scores: &[],
                    subject,
                },
            )
        });
        if !applies {
            continue;
        }
        asked.push(item.id.as_str());
        let value = if item.kind == ItemKind::Calculated {
            calculate(item, &answers)
        } else {
            match read(item, given.get(&item.id).unwrap_or(&Value::Null)) {
                Ok(v) => {
                    // Nothing ticked is an answer to a list.
                    if v.is_none() && !item.optional && item.kind != ItemKind::Multi {
                        missing.push(item.id.as_str());
                    }
                    v
                }
                Err(code) => {
                    invalid.push(Invalid {
                        item: &item.id,
                        code,
                    });
                    None
                }
            }
        };
        if let Some(v) = value {
            answers.insert(item.id.clone(), v);
        }
    }
    if !invalid.is_empty() {
        return Err(invalid);
    }

    let complete = missing.is_empty();
    let mut scores: Vec<ScoreResult> = Vec::new();
    for s in &form.scores {
        let x = Context {
            answers: &answers,
            scores: &scores,
            subject,
        };
        let points = form
            .items()
            .filter(|i| s.items.is_empty() || s.items.contains(&i.id))
            .map(|i| item_points(i, &x));
        let mut value: i32 = if s.highest {
            points.max().unwrap_or(0)
        } else {
            points.sum()
        };
        value += s
            .extra
            .iter()
            .filter(|p| holds(&p.when, &x))
            .map(|p| p.score)
            .sum::<i32>();
        value += s
            .sum
            .iter()
            .filter_map(|id| answers.get(id).and_then(Value::as_i64))
            .filter_map(|n| i32::try_from(n).ok())
            .sum::<i32>();
        if s.add_age_years {
            value += subject.age_months / 12;
        }
        scores.push(ScoreResult {
            id: s.id.clone(),
            label: s.label.clone(),
            value,
            outcome: band_of(&s.bands, value).filter(|_| complete),
        });
    }
    let x = Context {
        answers: &answers,
        scores: &scores,
        subject,
    };
    let outcome = |r: &crate::model::Rule| Outcome {
        label: r.label.clone(),
        level: r.level,
        advice: r.advice.clone(),
    };
    let conclusion = form
        .conclusions
        .iter()
        .find(|r| holds(&r.when, &x))
        .map(outcome)
        .or_else(|| scores.first().and_then(|s| s.outcome.clone()))
        .filter(|_| complete);
    let alerts = form
        .alerts
        .iter()
        .filter(|r| holds(&r.when, &x))
        .map(outcome)
        .collect();
    let result = Evaluation {
        outside_group: outside(form.applies.as_ref(), subject),
        conclusion,
        alerts,
        scores,
    };
    Ok(Checked {
        answers,
        result,
        asked,
        missing,
    })
}
