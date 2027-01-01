// SPDX-License-Identifier: AGPL-3.0-or-later
//! PCare: what primary care facilities send to BPJS, and the codes it uses
//! for what Rosela names itself.

use crate::code_enum;
use crate::emr::Prognosis;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

code_enum! {
    /// What has a code at a BPJS service.
    pub enum MappedKind {
        Doctor => "doctor",
        Polyclinic => "polyclinic",
        Drug => "drug",
        /// A tariff.
        Procedure => "procedure",
    }
}

code_enum! {
    /// Where the care is given (`kdTkp`).
    pub enum PrimaryCare {
        Outpatient => "outpatient",
        Inpatient => "inpatient",
        /// Health promotion.
        Preventive => "preventive",
    }
}

impl PrimaryCare {
    pub fn pcare_code(self) -> &'static str {
        match self {
            PrimaryCare::Outpatient => "10",
            PrimaryCare::Inpatient => "20",
            PrimaryCare::Preventive => "50",
        }
    }
}

code_enum! {
    /// Why a case that primary care could treat is referred (TACC).
    pub enum ReferralReason {
        None => "none",
        Time => "time",
        Age => "age",
        Complication => "complication",
        Comorbidity => "comorbidity",
    }
}

impl ReferralReason {
    pub fn pcare_code(self) -> i32 {
        match self {
            ReferralReason::None => -1,
            ReferralReason::Time => 1,
            ReferralReason::Age => 2,
            ReferralReason::Complication => 3,
            ReferralReason::Comorbidity => 4,
        }
    }
}

code_enum! {
    /// The disease a group of the chronic disease programme is about.
    pub enum ClubKind {
        Diabetes => "diabetes",
        Hypertension => "hypertension",
    }
}

impl ClubKind {
    pub fn pcare_code(self) -> &'static str {
        match self {
            ClubKind::Diabetes => "01",
            ClubKind::Hypertension => "02",
        }
    }
}

code_enum! {
    pub enum ActivityKind {
        Exercise => "exercise",
        Education => "education",
        Both => "both",
    }
}

impl ActivityKind {
    pub fn pcare_code(self) -> &'static str {
        match self {
            ActivityKind::Exercise => "01",
            ActivityKind::Education => "10",
            ActivityKind::Both => "11",
        }
    }
}

code_enum! {
    /// Why Apotek Online pays for a medicine besides the visit's package.
    pub enum DrugClaimKind {
        /// The back-referral programme (PRB).
        BackReferral => "back_referral",
        /// Chronic disease that is not stable yet.
        Chronic => "chronic",
        Chemotherapy => "chemotherapy",
    }
}

/// Days of a chronic medicine that the package of the visit pays for; only
/// what lasts longer is claimed.
const PACKAGE_DAYS: i32 = 7;

impl DrugClaimKind {
    /// `KDJNSOBAT`.
    pub fn pharmacy_code(self) -> &'static str {
        match self {
            DrugClaimKind::BackReferral => "1",
            DrugClaimKind::Chronic => "2",
            DrugClaimKind::Chemotherapy => "3",
        }
    }

    /// How many of what was handed over are claimed, as a proposal.
    pub fn claimed(self, handed: i32, a_day: Decimal) -> i32 {
        match self {
            DrugClaimKind::Chronic => {
                let packaged = (a_day * Decimal::from(PACKAGE_DAYS)).ceil();
                (handed - packaged.to_i32().unwrap_or(0)).max(0)
            }
            _ => handed,
        }
    }
}

/// How many days so many last, at least one.
pub fn supply_days(quantity: i32, a_day: Decimal) -> i32 {
    if a_day <= Decimal::ZERO {
        return 1;
    }
    (Decimal::from(quantity) / a_day)
        .ceil()
        .to_i32()
        .unwrap_or(1)
        .max(1)
}

/// `kdPrognosa` for the prognosis of a note.
pub fn prognosis_code(p: Prognosis) -> &'static str {
    match p {
        Prognosis::Good => "02",
        Prognosis::Fair => "04",
        Prognosis::Guarded => "05",
        Prognosis::Poor => "03",
    }
}

/// A referral to a hospital.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PcareReferral {
    #[serde(with = "crate::pcare::day")]
    #[schema(value_type = String, format = Date)]
    pub planned_date: Date,
    pub provider_code: String,
    pub provider_name: String,
    /// By subspecialty, with the kind of facility it needs.
    #[serde(default)]
    pub subspecialty_code: Option<String>,
    #[serde(default)]
    pub facility_type_code: Option<String>,
    /// Dialysis, thalassaemia, haemophilia and the like, instead of a
    /// subspecialty.
    #[serde(default)]
    pub special_code: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub reason: ReferralReason,
    #[serde(default)]
    pub reason_note: Option<String>,
}

/// What PCare needs of an examination that the record does not hold in its
/// codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Examination {
    /// Codes of the references of PCare.
    pub consciousness_code: String,
    pub discharge_code: String,
    pub prognosis_code: String,
    pub food_allergy_code: String,
    pub air_allergy_code: String,
    pub drug_allergy_code: String,
    #[serde(default)]
    pub other_therapy: Option<String>,
    #[serde(default)]
    pub supplies: Option<String>,
    /// Sent on to another polyclinic here.
    #[serde(default)]
    pub internal_poli_code: Option<String>,
    #[serde(default)]
    pub referral: Option<PcareReferral>,
}

/// A day as `YYYY-MM-DD`.
pub mod day {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use time::Date;
    use time::macros::format_description;

    pub fn serialize<S: Serializer>(d: &Date, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(d)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        let text = String::deserialize(d)?;
        Date::parse(&text, format_description!("[year]-[month]-[day]")).map_err(D::Error::custom)
    }
}

/// A day as PCare writes it: `DD-MM-YYYY`.
pub fn pcare_day(d: Date) -> String {
    format!("{:02}-{:02}-{:04}", d.day(), u8::from(d.month()), d.year())
}

/// How often a day and how much at once, read from the way a prescription is
/// written ("3 x 1", "2 x sehari" with a dose of "1 tablet"). What cannot be
/// read counts as one.
pub fn signa(dose: &str, frequency: &str) -> (i32, Decimal) {
    let first = numbers(frequency);
    let times = first.first().and_then(Decimal::to_i32).unwrap_or(1);
    let each = first
        .get(1)
        .copied()
        .or_else(|| {
            // "500 mg" says a strength, not how many.
            let strength = ["mg", "mcg", "ml", "gr", "iu"]
                .iter()
                .any(|u| dose.to_ascii_lowercase().contains(u));
            numbers(dose).first().copied().filter(|_| !strength)
        })
        .unwrap_or(Decimal::ONE);
    let sane = |n: Decimal| n > Decimal::ZERO && n <= Decimal::from(24);
    (
        if (1..=24).contains(&times) { times } else { 1 },
        if sane(each) { each } else { Decimal::ONE },
    )
}

/// The numbers in a text; `1/2` and `0,5` are halves.
fn numbers(text: &str) -> Vec<Decimal> {
    let mut out = Vec::new();
    let is_number = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '/');
    for word in text.split(|c: char| !is_number(c)) {
        let word = word
            .trim_matches(|c: char| !c.is_ascii_digit())
            .replace(',', ".");
        let value = match word.split_once('/') {
            Some((a, b)) => match (a.parse::<Decimal>(), b.parse::<Decimal>()) {
                (Ok(a), Ok(b)) if !b.is_zero() => Some(a / b),
                _ => None,
            },
            None => word.parse().ok(),
        };
        out.extend(value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prescription_is_read() {
        let half = Decimal::new(5, 1);
        for (dose, frequency, times, each) in [
            ("1 tablet", "3 x 1", 3, Decimal::ONE),
            ("1 tablet", "2 x sehari", 2, Decimal::ONE),
            ("500 mg", "3x sehari", 3, Decimal::ONE),
            ("2 kapsul", "1 x sehari", 1, Decimal::TWO),
            ("1/2 tablet", "2 x sehari", 2, half),
            ("1 tablet", "2 x 0,5", 2, half),
            ("secukupnya", "bila perlu", 1, Decimal::ONE),
            ("1 tablet", "1000 x 1", 1, Decimal::ONE),
        ] {
            assert_eq!(signa(dose, frequency), (times, each), "{dose}, {frequency}");
        }
    }

    #[test]
    fn a_day_is_written_backwards() {
        let d = Date::from_calendar_date(2027, time::Month::January, 5).unwrap();
        assert_eq!(pcare_day(d), "05-01-2027");
    }

    #[test]
    fn the_package_pays_a_week_of_chronic_medicine() {
        let a_day = Decimal::TWO;
        assert_eq!(DrugClaimKind::Chronic.claimed(60, a_day), 46);
        assert_eq!(DrugClaimKind::Chronic.claimed(10, a_day), 0);
        assert_eq!(DrugClaimKind::BackReferral.claimed(60, a_day), 60);
        assert_eq!(supply_days(46, a_day), 23);
        assert_eq!(supply_days(5, a_day), 3);
        assert_eq!(supply_days(5, Decimal::ZERO), 1);
    }
}
