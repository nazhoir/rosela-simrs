// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Mobile JKN online queue (Antrean Online): booking codes, visit
//! kinds and the task ids of a visit's steps.

use crate::DomainError;
use crate::bpjs::SepBasis;
use time::{Date, Time};

/// Task ids BPJS knows a visit's steps by.
pub mod task {
    /// Admission (registration) finished; waiting for the polyclinic.
    pub const ADMISSION_DONE: i16 = 3;
    /// The doctor starts the examination.
    pub const DOCTOR_START: i16 = 4;
    /// The doctor finishes; waiting for the pharmacy.
    pub const DOCTOR_DONE: i16 = 5;
    /// The pharmacy starts preparing the medicine.
    pub const PHARMACY_START: i16 = 6;
    /// The medicine is handed over.
    pub const PHARMACY_DONE: i16 = 7;
}

/// `jeniskunjungan` of a visit by what its SEP rests on.
pub fn visit_kind(basis: SepBasis) -> i16 {
    match basis {
        // Emergency and admission SEPs never reach the online queue.
        SepBasis::PrimaryReferral | SepBasis::Emergency | SepBasis::Admission => 1,
        SepBasis::Control => 3,
        SepBasis::HospitalReferral => 4,
    }
}

/// A booking code from the day and the queue code: `20261224-PD-015`.
pub fn booking_code(day: Date, queue_code: &str) -> String {
    format!(
        "{:04}{:02}{:02}-{queue_code}",
        day.year(),
        day.month() as u8,
        day.day()
    )
}

/// Parses a practice time as Mobile JKN writes it: `08:00-12:00`.
pub fn parse_hours(value: &str) -> Result<(Time, Time), DomainError> {
    let bad = DomainError::InvalidValue {
        field: "jampraktek",
        code: "jkn.hours_invalid",
    };
    let (a, b) = value.trim().split_once('-').ok_or(bad.clone())?;
    let t = |s: &str| -> Option<Time> {
        let (h, m) = s.trim().split_once(':')?;
        Time::from_hms(h.parse().ok()?, m.parse().ok()?, 0).ok()
    };
    match (t(a), t(b)) {
        (Some(x), Some(y)) if x < y => Ok((x, y)),
        _ => Err(bad),
    }
}

/// Practice hours written as Mobile JKN expects them.
pub fn format_hours(start: Time, end: Time) -> String {
    format!(
        "{:02}:{:02}-{:02}:{:02}",
        start.hour(),
        start.minute(),
        end.hour(),
        end.minute()
    )
}

/// UTC offset in hours of the Indonesian time zones facilities use.
pub fn utc_offset_hours(zone: &str) -> i8 {
    match zone {
        "Asia/Makassar" => 8,
        "Asia/Jayapura" => 9,
        _ => 7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, time};

    #[test]
    fn codes_and_hours() {
        assert_eq!(
            booking_code(date!(2026 - 12 - 24), "PD-015"),
            "20261224-PD-015"
        );
        assert_eq!(
            parse_hours("08:00-12:30").unwrap(),
            (time!(08:00), time!(12:30))
        );
        assert!(parse_hours("12:00-08:00").is_err());
        assert!(parse_hours("08.00").is_err());
        assert_eq!(format_hours(time!(08:00), time!(12:00)), "08:00-12:00");
        assert_eq!(visit_kind(SepBasis::Control), 3);
        assert_eq!(utc_offset_hours("Asia/Jayapura"), 9);
    }
}
