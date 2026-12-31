// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every form in `forms/` is listed and well formed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rosela_clinical_forms::{
    Category, Condition, Definition, FACTS, Formula, Item, ItemKind, Level, PHRASE_LISTS, Scope,
    all, digest, find,
};
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

fn is_code(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[test]
fn every_file_is_in_the_folder_of_its_category() {
    for (path, d) in rosela_clinical_forms::paths().zip(all()) {
        assert_eq!(path.split('/').next(), Some(d.category.as_str()), "{path}");
    }
}

fn files(dir: &Path, out: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, out);
        } else {
            let stem = path.file_stem().unwrap().to_str().unwrap();
            assert!(out.insert(stem.replace('-', "_")), "{stem} is there twice");
        }
    }
}

#[test]
fn every_file_is_listed_under_its_code() {
    let mut on_disk = BTreeSet::new();
    files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("forms"),
        &mut on_disk,
    );
    let listed: BTreeSet<String> = all().iter().map(|d| d.code.clone()).collect();
    assert_eq!(listed.len(), all().len(), "a code is used twice");
    assert_eq!(listed, on_disk);
}

/// Everything wrong with a condition: unknown items or scores, values that
/// are not an option, tests that a kind of answer cannot take.
fn check(c: &Condition, items: &[&Item], scores: &[&str], at: &str) {
    let item = |id: &str| {
        *items
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{at}: no earlier item {id}"))
    };
    let ranged = c.gte.is_some() || c.lt.is_some();
    if let Some(id) = &c.item {
        let i = item(id);
        let option = |v: &str| {
            assert!(
                i.options.iter().any(|o| o.value == v),
                "{at}: {id} has no option {v}"
            );
        };
        for v in &c.any_of {
            option(v);
        }
        match (&c.is, i.kind) {
            (None, _) => {}
            (Some(v), ItemKind::YesNo) => assert!(v.is_boolean(), "{at}: {id}"),
            (Some(v), ItemKind::Choice | ItemKind::Multi) => option(v.as_str().unwrap()),
            _ => panic!("{at}: `is` on {id}"),
        }
        assert!(
            c.is.is_some() || !c.any_of.is_empty() || ranged,
            "{at}: {id} is not tested"
        );
        if ranged {
            assert!(
                matches!(i.kind, ItemKind::Number | ItemKind::Calculated),
                "{at}: {id} is not a number"
            );
        }
    }
    if let Some(id) = &c.score {
        assert!(scores.contains(&id.as_str()), "{at}: no score {id}");
        assert!(ranged, "{at}");
    }
    if c.age_months {
        assert!(ranged, "{at}: age without a range");
    }
    for id in &c.yes_count {
        assert_eq!(item(id).kind, ItemKind::YesNo, "{at}: {id}");
    }
    if let Some(s) = &c.sex {
        assert!(["male", "female"].contains(&s.as_str()), "{at}");
    }
    let used = c.item.is_some()
        || c.score.is_some()
        || c.age_months
        || c.sex.is_some()
        || !c.yes_count.is_empty()
        || !c.all.is_empty()
        || !c.any.is_empty()
        || c.not.is_some();
    assert!(used != c.otherwise, "{at}: empty condition");
    for inner in c.all.iter().chain(&c.any).chain(c.not.as_deref()) {
        check(inner, items, scores, at);
    }
}

fn check_form(d: &Definition) {
    let at = d.code.as_str();
    assert!(is_code(at), "{at}");
    assert!(
        !d.title.trim().is_empty() && !d.group.trim().is_empty(),
        "{at}"
    );
    assert!(!d.sources.is_empty(), "{at}: no source");
    for s in &d.sources {
        assert!(s.citation.len() > 10, "{at}: {}", s.citation);
        assert!(s.url.as_ref().is_none_or(|u| u.starts_with("https://")));
    }
    if d.licensed {
        assert!(d.description.is_some(), "{at}: say who owns the wording");
    }

    let mut seen: Vec<&Item> = Vec::new();
    for i in d.items() {
        let at = format!("{}.{}", d.code, i.id);
        assert!(is_code(&i.id), "{at}");
        assert!(seen.iter().all(|s| s.id != i.id), "{at} is there twice");
        assert!(!i.label.trim().is_empty(), "{at}");
        if let Some(c) = &i.show_if {
            // Only earlier questions, because they are read in order.
            check(c, &seen, &[], &at);
        }
        let has_options = matches!(i.kind, ItemKind::Choice | ItemKind::Multi);
        assert_eq!(has_options, i.options.len() > 1, "{at}: options");
        let values: HashSet<_> = i.options.iter().map(|o| &o.value).collect();
        assert_eq!(values.len(), i.options.len(), "{at}: options repeat");
        if i.kind == ItemKind::Number {
            assert!(i.min.unwrap() < i.max.unwrap(), "{at}: range");
            assert!(i.unit.is_some(), "{at}: unit");
        }
        assert_eq!(i.kind == ItemKind::Calculated, i.formula.is_some(), "{at}");
        assert!(
            match i.formula {
                None => i.from.is_empty(),
                Some(Formula::Sum) => i.from.len() > 1,
                Some(_) => i.from.len() == 2,
            },
            "{at}: from"
        );
        if let Some(list) = &i.phrases {
            assert!(
                PHRASE_LISTS.contains(&list.trim_end_matches(".plan")),
                "{at}: {list}"
            );
            assert!(
                matches!(i.kind, ItemKind::Phrases | ItemKind::LongText),
                "{at}: phrases"
            );
        }
        assert!(i.kind != ItemKind::Phrases || i.phrases.is_some(), "{at}");
        assert!(!i.daily_total || d.series, "{at}: total without a series");
        for f in &i.from {
            assert!(seen.iter().any(|s| &s.id == f), "{at}: from {f}");
        }
        seen.push(i);
        for p in &i.points {
            check(&p.when, &seen, &[], &at);
        }
    }

    let scores: Vec<&str> = d.scores.iter().map(|s| s.id.as_str()).collect();
    for s in &d.scores {
        let at = format!("{}.{}", d.code, s.id);
        for id in &s.items {
            assert!(seen.iter().any(|i| &i.id == id), "{at}: no item {id}");
        }
        for id in &s.sum {
            assert!(
                seen.iter()
                    .any(|i| &i.id == id && i.kind == ItemKind::Number && i.decimals == 0),
                "{at}: no whole number {id}"
            );
        }
        for p in &s.extra {
            check(&p.when, &seen, &scores, &at);
        }
        // Bands follow each other without a gap.
        for pair in s.bands.windows(2) {
            assert_eq!(pair[0].max.unwrap() + 1, pair[1].min.unwrap(), "{at}");
        }
    }
    for r in d.conclusions.iter().chain(&d.alerts) {
        check(&r.when, &seen, &scores, at);
        assert!(!r.label.trim().is_empty(), "{at}");
        assert!(
            r.level < Level::High
                || r.advice.is_some()
                || d.alerts.iter().any(|a| std::ptr::eq(a, r)),
            "{at}: {} says nothing to do",
            r.label
        );
    }
    if let Some(letter) = &d.letter {
        assert!(!letter.paragraphs.is_empty(), "{at}: empty letter");
        for p in &letter.paragraphs {
            if let Some(c) = &p.when {
                check(c, &seen, &[], at);
            }
            for place in p.text.split('{').skip(1) {
                let name = place.split_once('}').expect("a closed place").0;
                assert!(
                    FACTS.contains(&name) || seen.iter().any(|i| i.id == name),
                    "{at}: nothing fills {{{name}}}"
                );
            }
        }
    }
    for m in &d.measures {
        assert_eq!(d.scope, Scope::Facility, "{at}: measures of visits");
        for id in m.count.iter().chain(&m.of) {
            let item = seen.iter().find(|i| &i.id == id).expect("a known item");
            let counts = match item.kind {
                ItemKind::Number | ItemKind::YesNo => true,
                ItemKind::Choice => item.options.iter().any(|o| o.value == "yes"),
                _ => false,
            };
            assert!(counts, "{at}: {id} cannot be counted");
        }
    }
    let for_facility = matches!(
        d.category,
        Category::Incident
            | Category::Audit
            | Category::Surveillance
            | Category::Sanitation
            | Category::Construction
    );
    assert_eq!(for_facility, d.scope == Scope::Facility, "{at}: scope");
    let roles: HashSet<_> = d.signers.iter().map(|s| &s.id).collect();
    assert_eq!(roles.len(), d.signers.len(), "{at}: signers repeat");
    if d.category == Category::Letter {
        assert!(
            d.letter.as_ref().is_some_and(|l| l.number_code.is_some()),
            "{at}"
        );
    }
    if d.category == Category::Consent {
        assert!(d.letter.is_some() && !d.signers.is_empty(), "{at}");
    }

    // The rules always reach a conclusion, or leave it to a score. Forms
    // that only record what was found need none.
    let last = d.conclusions.iter().position(|r| r.when.otherwise);
    let banded = d.scores.first().is_some_and(|s| !s.bands.is_empty());
    if d.category != Category::Screening && d.conclusions.is_empty() && !banded {
        return;
    }
    if d.scores.first().is_none_or(|s| s.bands.is_empty()) {
        assert_eq!(last, Some(d.conclusions.len() - 1), "{at}: otherwise");
    } else {
        assert_eq!(last, None, "{at}: otherwise hides the score");
    }
}

#[test]
fn every_form_is_well_formed() {
    for d in all() {
        check_form(d);
    }
}

#[test]
fn a_definition_keeps_its_digest_through_json() {
    for d in all() {
        let copy: Definition = serde_json::from_value(serde_json::to_value(d).unwrap()).unwrap();
        assert_eq!(digest(d), digest(&copy), "{}", d.code);
    }
    assert!(find("no_such_form").is_none());
}
