// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library: what it lends, to whom, and what is due when something comes
//! back late, broken or not at all.

use crate::code_enum;
use rust_decimal::Decimal;
use time::Date;

code_enum! {
    pub enum LibraryKind {
        Book => "book",
        Journal => "journal",
        Disc => "disc",
        Video => "video",
        /// Research done at the facility; it may be on paper, a file or both.
        Research => "research",
        /// Read on a screen; it has a file and is not lent.
        Ebook => "ebook",
        Other => "other",
    }
}

code_enum! {
    pub enum LibrarySource {
        Purchase => "purchase",
        Grant => "grant",
        Donation => "donation",
        Unknown => "unknown",
    }
}

code_enum! {
    pub enum LibraryCondition {
        Good => "good",
        Damaged => "damaged",
        Lost => "lost",
    }
}

code_enum! {
    pub enum LibraryMemberKind {
        Employee => "employee",
        Patient => "patient",
        Public => "public",
    }
}

code_enum! {
    pub enum LibraryFineReason {
        Late => "late",
        Damaged => "damaged",
        Lost => "lost",
    }
}

impl LibraryKind {
    /// May a file be kept with it?
    pub fn has_file(self) -> bool {
        matches!(self, Self::Ebook | Self::Research)
    }
}

/// How many days after the day it was due something came back.
pub fn days_late(due: Date, back: Date) -> i64 {
    (back - due).whole_days().max(0)
}

pub fn late_fine(due: Date, back: Date, per_day: Decimal) -> Decimal {
    per_day * Decimal::from(days_late(due, back))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn only_days_after_the_due_day_cost_something() {
        let due = date!(2026 - 12 - 30);
        let fine = |back| late_fine(due, back, Decimal::from(500));
        assert_eq!(fine(date!(2026 - 12 - 28)), Decimal::ZERO);
        assert_eq!(fine(due), Decimal::ZERO);
        assert_eq!(fine(date!(2027 - 01 - 02)), Decimal::from(1500));
    }
}
