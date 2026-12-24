// SPDX-License-Identifier: AGPL-3.0-or-later
//! Turning rows of the old database into Rosela values. Pure functions, so
//! that each rule is tested on its own. A rule that cannot place a value
//! returns `Err` with the reason that goes to the rejects file.

use rosela_domain::emr::check_vital;
use rosela_domain::nik::Nik;
use rosela_domain::patient::{Education, MaritalStatus, Religion, Sex, normalize_mrn};
use rosela_domain::visit::Payer;

/// Text from the old database: trimmed, with empty and "-" as nothing.
pub fn text(v: Option<&str>) -> Option<String> {
    let t = v?.trim();
    if t.is_empty() || t == "-" {
        None
    } else {
        Some(t.to_owned())
    }
}

/// Upper-case names (common in older systems) as written by people:
/// "BUDI CONTOH" becomes "Budi Contoh"; mixed case is kept.
pub fn name_case(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.trim().to_owned();
    }
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f
                    .to_uppercase()
                    .chain(c.flat_map(char::to_lowercase))
                    .collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

pub fn mrn(v: &str) -> Result<String, &'static str> {
    normalize_mrn(v.trim()).ok_or("the medical record number is not a number of up to 8 digits")
}

/// A valid NIK, or nothing (the patient is marked "not recorded").
pub fn nik(v: Option<&str>) -> Option<String> {
    let t = text(v)?;
    Nik::parse(&t).ok().map(|n| n.as_str().to_owned())
}

pub fn sex(v: &str) -> Sex {
    match v.trim() {
        "L" => Sex::Male,
        "P" => Sex::Female,
        _ => Sex::Unknown,
    }
}

pub fn religion(v: Option<&str>) -> Option<Religion> {
    let t = text(v)?.to_uppercase();
    Some(match t.as_str() {
        "ISLAM" => Religion::Islam,
        "KRISTEN" | "PROTESTAN" | "KRISTEN PROTESTAN" => Religion::Protestant,
        "KATOLIK" | "KATHOLIK" | "KRISTEN KATOLIK" => Religion::Catholic,
        "HINDU" => Religion::Hindu,
        "BUDHA" | "BUDDHA" => Religion::Buddhist,
        "KONGHUCU" | "KONG HU CU" | "KHONGHUCU" => Religion::Confucian,
        _ => Religion::Other,
    })
}

pub fn education(v: Option<&str>) -> Option<Education> {
    let t = text(v)?.to_uppercase();
    match t.as_str() {
        "TS" | "TK" => Some(Education::None),
        "SD" => Some(Education::Primary),
        "SMP" => Some(Education::JuniorHigh),
        "SMA" | "SLTA/SEDERAJAT" | "SMK" => Some(Education::SeniorHigh),
        "D1" | "D2" | "D3" | "D4" => Some(Education::Diploma),
        "S1" => Some(Education::Bachelor),
        "S2" => Some(Education::Master),
        "S3" => Some(Education::Doctorate),
        _ => None,
    }
}

pub fn marital(v: Option<&str>) -> Option<MaritalStatus> {
    let t = text(v)?.to_uppercase();
    match t.as_str() {
        "BELUM MENIKAH" | "JOMBLO" => Some(MaritalStatus::Single),
        "MENIKAH" => Some(MaritalStatus::Married),
        "JANDA" | "DUDHA" | "DUDA" => Some(MaritalStatus::Widowed),
        _ => None,
    }
}

/// A phone number that Rosela accepts, or nothing.
pub fn phone(v: Option<&str>) -> Option<String> {
    let t = text(v)?;
    rosela_domain::patient::normalize_phone(&t).ok()
}

/// The payer of a visit, from the name of the old payer: BPJS for
/// anything named BPJS or JKN, self-pay otherwise. Other insurers are not
/// in Rosela yet; their visits count as self-pay and are listed in the
/// report.
pub fn payer(name: Option<&str>) -> (Payer, bool) {
    let n = name.unwrap_or_default().to_uppercase();
    if n.contains("BPJS") || n.contains("JKN") {
        (Payer::Bpjs, false)
    } else {
        let general = n.is_empty() || n.contains("UMUM") || n.contains("PRIBADI");
        (Payer::SelfPay, !general)
    }
}

/// A cancelled visit stays cancelled; every other past visit is finished.
pub fn visit_cancelled(stts: Option<&str>) -> bool {
    stts.is_some_and(|s| s.trim().eq_ignore_ascii_case("batal"))
}

/// The practitioner kind of a doctor, from the name of their speciality.
pub fn practitioner_kind(speciality: Option<&str>) -> &'static str {
    let s = speciality.unwrap_or_default().to_uppercase();
    if s.contains("GIGI") {
        "dentist"
    } else if s.is_empty() || s.contains("UMUM") {
        "doctor"
    } else {
        "specialist"
    }
}

/// A Khanza unit code as a Rosela queue prefix: its letters, at most 4.
pub fn queue_prefix(code: &str) -> String {
    let p: String = code
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .take(4)
        .collect();
    if p.is_empty() { "P".into() } else { p }
}

/// Blood pressure written as "120/80".
pub fn blood_pressure(v: Option<&str>) -> Option<(i16, i16)> {
    let t = text(v)?;
    let (s, d) = t.split_once('/')?;
    let s: i16 = s.trim().parse().ok()?;
    let d: i16 = d.trim().parse().ok()?;
    let ok = check_vital("systolic", Some(f64::from(s))).is_ok()
        && check_vital("diastolic", Some(f64::from(d))).is_ok();
    ok.then_some((s, d))
}

/// A whole-number vital sign within its plausible range.
pub fn vital_int(field: &'static str, v: Option<&str>) -> Option<i16> {
    let n: i16 = text(v)?.parse().ok()?;
    check_vital(field, Some(f64::from(n))).ok().map(|()| n)
}

/// A decimal vital sign (comma or point) within its range, one decimal.
pub fn vital_decimal(field: &'static str, v: Option<&str>) -> Option<rust_decimal::Decimal> {
    let t = text(v)?.replace(',', ".");
    let n: f64 = t.parse().ok()?;
    check_vital(field, Some(n)).ok()?;
    rust_decimal::Decimal::from_f64_retain(n).map(|d| d.round_dp(1))
}

/// Allergy text worth keeping: not empty, "-", "tidak ada" and the like.
pub fn allergy(v: Option<&str>) -> Option<String> {
    let t = text(v)?;
    let l = t.to_lowercase();
    let none = [
        "tidak ada",
        "tidak",
        "tdk ada",
        "tdk",
        "disangkal",
        "negatif",
        "nihil",
        "-",
    ];
    if none.contains(&l.as_str()) {
        None
    } else {
        Some(t)
    }
}

/// The drug form, guessed from the counted unit's name.
pub fn drug_form(unit: &str) -> &'static str {
    let u = unit.to_lowercase();
    if u.contains("tab") || u.contains("kaplet") {
        "tablet"
    } else if u.contains("kap") {
        "capsule"
    } else if u.contains("botol") || u.contains("sirup") || u.contains("btl") {
        "syrup"
    } else if u.contains("amp") || u.contains("vial") {
        "injection"
    } else if u.contains("tube") || u.contains("salep") {
        "ointment"
    } else {
        "other"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    #[test]
    fn names_and_text() {
        assert_eq!(name_case("BUDI  CONTOH"), "Budi Contoh");
        assert_eq!(
            name_case("dr. Contoh Satu, Sp.PD"),
            "dr. Contoh Satu, Sp.PD"
        );
        assert_eq!(text(Some(" - ")), None);
        assert_eq!(text(Some(" a ")), Some("a".into()));
    }

    #[test]
    fn identity() {
        assert_eq!(mrn("000001").unwrap(), "00-00-00-01");
        assert!(mrn("RM-01").is_err());
        assert_eq!(
            nik(Some("3301010101700001")).as_deref(),
            Some("3301010101700001")
        );
        assert_eq!(nik(Some("-")), None);
        assert_eq!(nik(Some("12345")), None);
        assert_eq!(sex("P"), Sex::Female);
    }

    #[test]
    fn social_data() {
        assert_eq!(religion(Some("Kristen")), Some(Religion::Protestant));
        assert_eq!(religion(Some("KEPERCAYAAN")), Some(Religion::Other));
        assert_eq!(
            education(Some("SLTA/SEDERAJAT")),
            Some(Education::SeniorHigh)
        );
        assert_eq!(education(Some("-")), None);
        assert_eq!(marital(Some("DUDHA")), Some(MaritalStatus::Widowed));
    }

    #[test]
    fn payers_and_kinds() {
        assert_eq!(payer(Some("BPJS KESEHATAN")), (Payer::Bpjs, false));
        assert_eq!(payer(Some("UMUM")), (Payer::SelfPay, false));
        assert_eq!(payer(Some("ASURANSI CONTOH")), (Payer::SelfPay, true));
        assert_eq!(
            practitioner_kind(Some("Spesialis Penyakit Dalam")),
            "specialist"
        );
        assert_eq!(practitioner_kind(Some("Dokter Gigi")), "dentist");
        assert_eq!(queue_prefix("INT1"), "INT");
        assert_eq!(queue_prefix("123"), "P");
        assert!(visit_cancelled(Some("Batal")));
    }

    #[test]
    fn vital_signs() {
        assert_eq!(blood_pressure(Some("150/95")), Some((150, 95)));
        assert_eq!(blood_pressure(Some("-")), None);
        assert_eq!(blood_pressure(Some("900/95")), None);
        assert_eq!(vital_int("pulse", Some("88")), Some(88));
        assert_eq!(vital_int("pulse", Some("")), None);
        assert_eq!(
            vital_decimal("temperature", Some("36,8")),
            Some(Decimal::from_str("36.8").unwrap())
        );
        assert_eq!(vital_decimal("temperature", Some("368")), None);
        assert_eq!(allergy(Some("Tidak ada")), None);
        assert_eq!(allergy(Some("Amoksisilin")).as_deref(), Some("Amoksisilin"));
        assert_eq!(drug_form("Tablet"), "tablet");
    }
}
