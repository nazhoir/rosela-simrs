// SPDX-License-Identifier: AGPL-3.0-or-later
//! The text of letters and consents.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
use common::{adult, filled};
use rosela_clinical_forms::{Answers, Category, Facts, all, day, find, render};
use serde_json::{Value, json};

fn answers(v: &Value) -> Answers {
    serde_json::from_value(v.clone()).unwrap()
}

fn facts() -> Facts {
    [
        ("patient.name", "Yohana Contoh"),
        ("patient.mrn", "00-00-00-01"),
        ("visit.date", "31 Desember 2026"),
        ("author.name", "dr. Contoh"),
    ]
    .into_iter()
    .map(|(k, v)| (k, v.to_owned()))
    .collect()
}

#[test]
fn a_letter_reads_with_the_answers_in_it() {
    let form = find("sick_leave").unwrap();
    let given = answers(&json!({"days": 3, "start": "2026-12-31", "end": "2027-01-02"}));
    let text = render(form, &given, adult(30, "female"), &facts());
    assert!(text[1].contains("Nama: Yohana Contoh"));
    assert!(text[1].contains("Pekerjaan: ................"), "not known");
    assert_eq!(
        text[2],
        "Berdasarkan pemeriksaan pada tanggal 31 Desember 2026, yang bersangkutan sakit dan perlu \
         istirahat selama 3 hari, terhitung mulai 31 Desember 2026 sampai 2 Januari 2027."
    );
    // The purpose was left open, so its line is not there.
    assert!(!text.iter().any(|p| p.contains("Keperluan")));
}

#[test]
fn a_consent_says_what_was_decided() {
    let form = find("procedure_consent").unwrap();
    let mut given = answers(&json!({"signer": "spouse", "signer_name": "Budi Contoh",
        "procedure": "Apendektomi", "decision": "agree"}));
    let text = render(form, &given, adult(30, "female"), &facts()).join("\n");
    assert!(text.contains("Budi Contoh, suami atau istri dari pasien Yohana Contoh"));
    assert!(text.contains("saya menyetujui dilakukannya tindakan Apendektomi"));
    assert!(!text.contains("akibat dari penolakan"));
    given.insert("decision".into(), json!("refuse"));
    let text = render(form, &given, adult(30, "female"), &facts()).join("\n");
    assert!(text.contains("saya menolak dilakukannya tindakan Apendektomi"));
    assert!(text.contains("akibat dari penolakan"));
}

#[test]
fn every_text_can_be_filled() {
    for d in all().iter().filter(|d| d.letter.is_some()) {
        let c = filled(&d.code, adult(30, "female")).run();
        assert!(c.missing.is_empty(), "{}: {:?}", d.code, c.missing);
        let text = render(d, &c.answers, adult(30, "female"), &facts());
        assert!(!text.is_empty(), "{}", d.code);
        assert!(!text.iter().any(|p| p.contains(['{', '}'])), "{}", d.code);
    }
    let codes: Vec<&str> = all()
        .iter()
        .filter(|d| d.category == Category::Letter)
        .filter_map(|d| d.letter.as_ref()?.number_code.as_deref())
        .collect();
    let unique: std::collections::HashSet<_> = codes.iter().collect();
    assert_eq!(
        unique.len(),
        codes.len(),
        "two letters share a number series"
    );
}

#[test]
fn days_are_written_out() {
    assert_eq!(day("2026-01-05"), "5 Januari 2026");
    assert_eq!(day("2026-13-05"), "2026-13-05");
    assert_eq!(day("besok"), "besok");
}
