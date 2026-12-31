// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: orders, specimens, results and how a result is flagged
//! against its reference range.

use crate::code_enum;
use crate::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

code_enum! {
    pub enum Specimen {
        WholeBlood => "whole_blood",
        Serum => "serum",
        Plasma => "plasma",
        Urine => "urine",
        Stool => "stool",
        Sputum => "sputum",
        Swab => "swab",
        /// Cerebrospinal fluid.
        Csf => "csf",
        Other => "other",
    }
}

code_enum! {
    pub enum ValueType {
        Numeric => "numeric",
        Text => "text",
    }
}

code_enum! {
    pub enum Priority {
        Routine => "routine",
        /// Cito.
        Urgent => "urgent",
    }
}

code_enum! {
    /// Where a laboratory order stands.
    pub enum LabOrderStatus {
        /// Waiting for the specimen.
        Ordered => "ordered",
        Collected => "collected",
        /// Every test has a value; waiting for validation.
        Resulted => "resulted",
        /// Released to the doctor, the record and the cashier.
        Validated => "validated",
        Cancelled => "cancelled",
    }
}

code_enum! {
    /// How a result compares with its reference.
    pub enum ResultFlag {
        Normal => "normal",
        Low => "low",
        High => "high",
        CriticalLow => "critical_low",
        CriticalHigh => "critical_high",
        /// A text result the analyst marked as outside the reference.
        Abnormal => "abnormal",
    }
}

impl ResultFlag {
    pub fn is_critical(self) -> bool {
        matches!(self, ResultFlag::CriticalLow | ResultFlag::CriticalHigh)
    }

    /// The HL7 v2 interpretation code SATUSEHAT expects.
    pub fn hl7(self) -> (&'static str, &'static str) {
        match self {
            ResultFlag::Normal => ("N", "Normal"),
            ResultFlag::Low => ("L", "Low"),
            ResultFlag::High => ("H", "High"),
            ResultFlag::CriticalLow => ("LL", "Critical low"),
            ResultFlag::CriticalHigh => ("HH", "Critical high"),
            ResultFlag::Abnormal => ("A", "Abnormal"),
        }
    }
}

/// The reference a numeric result is compared with. Any end may be open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Range {
    pub low: Option<Decimal>,
    pub high: Option<Decimal>,
    pub critical_low: Option<Decimal>,
    pub critical_high: Option<Decimal>,
}

impl Range {
    /// Critical limits first, then the reference range.
    pub fn flag(&self, value: Decimal) -> ResultFlag {
        if self.critical_low.is_some_and(|c| value < c) {
            ResultFlag::CriticalLow
        } else if self.critical_high.is_some_and(|c| value > c) {
            ResultFlag::CriticalHigh
        } else if self.low.is_some_and(|l| value < l) {
            ResultFlag::Low
        } else if self.high.is_some_and(|h| value > h) {
            ResultFlag::High
        } else {
            ResultFlag::Normal
        }
    }

    /// Critical limits, when set, must lie outside the reference range.
    pub fn is_consistent(&self) -> bool {
        let below = match (self.critical_low, self.low) {
            (Some(c), Some(l)) => c <= l,
            _ => true,
        };
        let above = match (self.critical_high, self.high) {
            (Some(c), Some(h)) => c >= h,
            _ => true,
        };
        let ordered = match (self.low, self.high) {
            (Some(l), Some(h)) => l <= h,
            _ => true,
        };
        below && above && ordered
    }
}

code_enum! {
    /// What the ages of a range are counted in.
    pub enum AgeUnit {
        Day => "day",
        Month => "month",
        Year => "year",
    }
}

/// The reference for some patients: a sex, an age, or both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct PatientRange {
    /// Any sex when left out.
    #[serde(default)]
    pub sex: Option<Sex>,
    pub age_unit: AgeUnit,
    /// The youngest age it holds for.
    #[serde(default)]
    pub from_age: Option<i32>,
    /// The first age that is too old for it.
    #[serde(default)]
    pub below_age: Option<i32>,
    #[schema(value_type = Option<String>, example = "12")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub low: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "16")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub high: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub critical_low: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub critical_high: Option<Decimal>,
    /// The reference of a text result, or a remark on the range.
    #[serde(default)]
    pub text: Option<String>,
}

/// Whole days, months or years lived on a day.
pub fn age_in(unit: AgeUnit, birth: Date, day: Date) -> i32 {
    let months = (day.year() - birth.year()) * 12 + i32::from(day.month() as u8)
        - i32::from(birth.month() as u8)
        - i32::from(day.day() < birth.day());
    match unit {
        AgeUnit::Day => i32::try_from((day - birth).whole_days()).unwrap_or(i32::MAX),
        AgeUnit::Month => months,
        AgeUnit::Year => months.div_euclid(12),
    }
}

impl PatientRange {
    pub fn fits(&self, sex: Sex, birth: Date, day: Date) -> bool {
        let age = age_in(self.age_unit, birth, day);
        self.sex.is_none_or(|s| s == sex)
            && self.from_age.is_none_or(|a| age >= a)
            && self.below_age.is_none_or(|a| age < a)
    }

    pub fn range(&self) -> Range {
        Range {
            low: self.low,
            high: self.high,
            critical_low: self.critical_low,
            critical_high: self.critical_high,
        }
    }
}

/// Order numbers per facility and year: LAB-2026-000001.
pub fn order_number(prefix: &str, year: i32, n: i32) -> String {
    format!("{prefix}-{year}-{n:06}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: i64) -> Decimal {
        Decimal::from(v)
    }

    #[test]
    fn flags_against_the_range_and_critical_limits() {
        let hb = Range {
            low: Some(d(12)),
            high: Some(d(16)),
            critical_low: Some(d(7)),
            critical_high: Some(d(20)),
        };
        assert_eq!(hb.flag(d(14)), ResultFlag::Normal);
        assert_eq!(hb.flag(d(11)), ResultFlag::Low);
        assert_eq!(hb.flag(d(17)), ResultFlag::High);
        assert_eq!(hb.flag(d(6)), ResultFlag::CriticalLow);
        assert_eq!(hb.flag(d(21)), ResultFlag::CriticalHigh);
        assert_eq!(hb.flag(d(12)), ResultFlag::Normal);
        let open = Range {
            high: Some(d(200)),
            ..Range::default()
        };
        assert_eq!(open.flag(d(0)), ResultFlag::Normal);
        assert_eq!(open.flag(d(201)), ResultFlag::High);
    }

    #[test]
    fn a_range_fits_a_sex_and_an_age() {
        use time::macros::date;
        let birth = date!(2024 - 05 - 31);
        assert_eq!(age_in(AgeUnit::Day, birth, date!(2024 - 06 - 14)), 14);
        assert_eq!(age_in(AgeUnit::Month, birth, date!(2024 - 06 - 30)), 0);
        assert_eq!(age_in(AgeUnit::Month, birth, date!(2024 - 07 - 31)), 2);
        assert_eq!(age_in(AgeUnit::Year, birth, date!(2026 - 05 - 30)), 1);
        assert_eq!(age_in(AgeUnit::Year, birth, date!(2026 - 05 - 31)), 2);
        let newborn = PatientRange {
            sex: None,
            age_unit: AgeUnit::Day,
            from_age: None,
            below_age: Some(28),
            low: Some(d(14)),
            high: Some(d(22)),
            critical_low: None,
            critical_high: None,
            text: None,
        };
        assert!(newborn.fits(Sex::Female, birth, date!(2024 - 06 - 27)));
        assert!(!newborn.fits(Sex::Female, birth, date!(2024 - 06 - 28)));
        let men = PatientRange {
            sex: Some(Sex::Male),
            age_unit: AgeUnit::Year,
            from_age: Some(18),
            below_age: None,
            ..newborn
        };
        let adult = date!(2000 - 01 - 01);
        assert!(men.fits(Sex::Male, adult, date!(2026 - 01 - 01)));
        assert!(!men.fits(Sex::Female, adult, date!(2026 - 01 - 01)));
        assert!(!men.fits(Sex::Unknown, adult, date!(2026 - 01 - 01)));
    }

    #[test]
    fn critical_limits_lie_outside_the_range() {
        let bad = Range {
            low: Some(d(12)),
            critical_low: Some(d(13)),
            ..Range::default()
        };
        assert!(!bad.is_consistent());
        assert!(Range::default().is_consistent());
        assert_eq!(order_number("LAB", 2026, 12), "LAB-2026-000012");
    }
}
