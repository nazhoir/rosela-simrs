// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory: tests of water, waste water, air or food
//! against the limits of a standard.

use crate::code_enum;
use rust_decimal::Decimal;

code_enum! {
    pub enum EnvCategory {
        Physics => "physics",
        Chemistry => "chemistry",
        Microbiology => "microbiology",
    }
}

code_enum! {
    pub enum EnvStatus {
        /// The sample came in; nobody decided yet whether it can be tested.
        Received => "received",
        /// It cannot be tested here.
        Refused => "refused",
        /// Accepted and given to an analyst.
        Testing => "testing",
        /// Every result was checked.
        Verified => "verified",
        /// Validated: the certificate may go to the customer.
        Released => "released",
    }
}

/// The number in a result as an analyst writes it, "7,2" or "< 0,01", and
/// whether it lies below or above what is written.
fn measured(text: &str) -> Option<(Decimal, i8)> {
    let text = text.trim();
    let (side, digits) = match text.chars().next()? {
        '<' | '≤' => (-1, text.trim_start_matches(['<', '≤', '='])),
        '>' | '≥' => (1, text.trim_start_matches(['>', '≥', '='])),
        _ => (0, text),
    };
    let digits = digits.trim();
    // A comma is the decimal sign unless there is a point as well.
    let plain = if digits.contains('.') {
        digits.to_owned()
    } else {
        digits.replace(',', ".")
    };
    plain.parse().ok().map(|v| (v, side))
}

/// Whether a result meets the standard. None when it has no limit, or when
/// the text does not say.
pub fn meets(
    result: &str,
    lower: Option<Decimal>,
    upper: Option<Decimal>,
    expected: Option<&str>,
) -> Option<bool> {
    if let Some(e) = expected {
        let same = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        return Some(same(result) == same(e));
    }
    if lower.is_none() && upper.is_none() {
        return None;
    }
    let (value, side) = measured(result)?;
    let high = upper.map(|u| match side {
        // "< 0.01" is fine up to there; "> 100" is above anything up to 100.
        1 => (value >= u).then_some(false),
        -1 => (value <= u).then_some(true),
        _ => Some(value <= u),
    });
    let low = lower.map(|l| match side {
        -1 => (value <= l).then_some(false),
        1 => (value >= l).then_some(true),
        _ => Some(value >= l),
    });
    match (low, high) {
        (Some(Some(false)), _) | (_, Some(Some(false))) => Some(false),
        (Some(None), _) | (_, Some(None)) => None,
        _ => Some(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: i64, scale: u32) -> Option<Decimal> {
        Some(Decimal::new(v, scale))
    }

    #[test]
    fn numbers_are_held_against_both_limits() {
        // pH 6.5 to 8.5.
        for (text, ok) in [
            ("7,2", true),
            ("6.5", true),
            ("8,5", true),
            ("8.51", false),
            ("6,4", false),
        ] {
            assert_eq!(meets(text, d(65, 1), d(85, 1), None), Some(ok), "{text}");
        }
        assert_eq!(meets("7", None, None, None), None);
        assert_eq!(meets("keruh", None, d(3, 0), None), None);
    }

    #[test]
    fn below_or_above_what_can_be_measured() {
        assert_eq!(meets("< 0,01", None, d(5, 2), None), Some(true));
        assert_eq!(meets("<0.1", None, d(5, 2), None), None, "may be either");
        assert_eq!(meets("> 2400", None, d(50, 0), None), Some(false));
        assert_eq!(meets(">2400", d(100, 0), None, None), Some(true));
        assert_eq!(meets("≥50", None, d(100, 0), None), None);
        assert_eq!(meets("<1", d(1, 0), None, None), Some(false));
    }

    #[test]
    fn words_are_compared_as_words() {
        assert_eq!(
            meets(" tidak  Berbau", None, None, Some("Tidak berbau")),
            Some(true)
        );
        assert_eq!(
            meets("Berbau", None, None, Some("Tidak berbau")),
            Some(false)
        );
    }
}
