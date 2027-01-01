// SPDX-License-Identifier: AGPL-3.0-or-later
//! Human resources basics: shifts, leave and the monthly attendance recap.

use crate::code_enum;
use crate::error::DomainError;
use std::collections::BTreeSet;
use time::Date;

code_enum! {
    pub enum LeaveKind {
        /// Cuti tahunan, counted against the yearly entitlement.
        Annual => "annual",
        Sick => "sick",
        /// Izin.
        Permission => "permission",
        Maternity => "maternity",
        Other => "other",
    }
}

code_enum! {
    pub enum LeaveStatus {
        Pending => "pending",
        Approved => "approved",
        Rejected => "rejected",
        Cancelled => "cancelled",
    }
}

code_enum! {
    pub enum ClockSource {
        Web => "web",
        Mobile => "mobile",
        /// A card scanned at a station.
        Card => "card",
        /// An attendance machine, by fingerprint, face, card or PIN.
        Machine => "machine",
    }
}

code_enum! {
    /// The highest education an employee finished.
    pub enum EducationLevel {
        Primary => "primary",
        JuniorHigh => "junior_high",
        SeniorHigh => "senior_high",
        Diploma => "diploma",
        Bachelor => "bachelor",
        /// Pendidikan profesi, such as ners or apoteker.
        Profession => "profession",
        Master => "master",
        Specialist => "specialist",
        Doctorate => "doctorate",
    }
}

code_enum! {
    pub enum Employment {
        Permanent => "permanent",
        Contract => "contract",
        Honorary => "honorary",
        PartTime => "part_time",
        Outsourced => "outsourced",
        Internship => "internship",
    }
}

code_enum! {
    /// Income tax status: single (TK) or married (K), with dependants.
    pub enum TaxStatus {
        Tk0 => "tk0",
        Tk1 => "tk1",
        Tk2 => "tk2",
        Tk3 => "tk3",
        K0 => "k0",
        K1 => "k1",
        K2 => "k2",
        K3 => "k3",
    }
}

code_enum! {
    pub enum CareerKind {
        Position => "position",
        Education => "education",
        PayRaise => "pay_raise",
        Training => "training",
        Research => "research",
        Award => "award",
        Warning => "warning",
    }
}

code_enum! {
    pub enum PayKind {
        Earning => "earning",
        Deduction => "deduction",
    }
}

code_enum! {
    pub enum PayrollStatus {
        Draft => "draft",
        Paid => "paid",
        Voided => "voided",
    }
}

/// A shift code: one to six capital letters or digits, such as P, S, M or
/// PS12.
pub fn check_shift_code(value: &str) -> Result<String, DomainError> {
    let v = value.trim().to_ascii_uppercase();
    if (1..=6).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        Ok(v)
    } else {
        Err(DomainError::InvalidValue {
            field: "code",
            code: "hr.shift_code_invalid",
        })
    }
}

/// The days of leave asked for between `first` and `last`: the rostered
/// days among them, or every day when none of them is rostered.
pub fn leave_days(first: Date, last: Date, rostered: &BTreeSet<Date>) -> i64 {
    let on_roster = rostered.range(first..=last).count() as i64;
    if on_roster > 0 {
        on_roster
    } else {
        (last - first).whole_days() + 1
    }
}

/// One employee's month as the recap counts it, up to and including
/// `until`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recap {
    pub rostered: i64,
    pub present: i64,
    /// Rostered days, before `until`, with neither attendance nor approved
    /// leave.
    pub absent: i64,
    /// Days of approved leave in the period.
    pub on_leave: i64,
}

pub fn recap(
    rostered: &BTreeSet<Date>,
    present: &BTreeSet<Date>,
    leave: &[(Date, Date)],
    from: Date,
    until: Date,
) -> Recap {
    let on_leave = |d: Date| leave.iter().any(|(a, b)| d >= *a && d <= *b);
    let mut r = Recap::default();
    let mut day = from;
    while day <= until {
        let is_rostered = rostered.contains(&day);
        let is_present = present.contains(&day);
        if is_rostered {
            r.rostered += 1;
        }
        if is_present {
            r.present += 1;
        }
        if on_leave(day) {
            r.on_leave += 1;
        } else if is_rostered && !is_present && day < until {
            r.absent += 1;
        }
        let Some(next) = day.next_day() else { break };
        day = next;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn shift_codes() {
        assert_eq!(check_shift_code(" p ").ok().as_deref(), Some("P"));
        assert!(check_shift_code("pagi-1").is_err());
        assert!(check_shift_code("").is_err());
    }

    #[test]
    fn leave_and_recap() {
        let rostered: BTreeSet<Date> = [
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            date!(2026 - 12 - 03),
            date!(2026 - 12 - 05),
        ]
        .into();
        assert_eq!(
            leave_days(date!(2026 - 12 - 02), date!(2026 - 12 - 04), &rostered),
            2
        );
        assert_eq!(
            leave_days(date!(2026 - 12 - 10), date!(2026 - 12 - 12), &rostered),
            3
        );
        let present: BTreeSet<Date> = [date!(2026 - 12 - 01), date!(2026 - 12 - 04)].into();
        let r = recap(
            &rostered,
            &present,
            &[(date!(2026 - 12 - 03), date!(2026 - 12 - 03))],
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 05),
        );
        // Dec 2 is absent; Dec 5 is today and not over yet.
        assert_eq!(
            r,
            Recap {
                rostered: 4,
                present: 2,
                absent: 1,
                on_leave: 1
            }
        );
    }
}
