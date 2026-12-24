// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: orders, specimens, results and how a result is flagged
//! against its reference range.

use crate::code_enum;
use rust_decimal::Decimal;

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
