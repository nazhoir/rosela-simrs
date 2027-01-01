// SPDX-License-Identifier: AGPL-3.0-or-later
//! Outpatient visits and their place in the polyclinic queue.

use crate::DomainError;
use crate::code_enum;

code_enum! {
    /// Where a visit stands in the polyclinic queue.
    pub enum VisitStatus {
        /// Registered, waiting for the nurse's triage.
        Waiting => "waiting",
        /// Vital signs taken, ready for the doctor.
        Ready => "ready",
        /// Called to the room, not there yet.
        Called => "called",
        /// With the doctor.
        InExam => "in_exam",
        /// Examination finished.
        Finished => "finished",
        /// Did not answer the call; can be called back.
        Skipped => "skipped",
        Cancelled => "cancelled",
    }
}

code_enum! {
    pub enum VisitSource {
        Desk => "desk",
        Kiosk => "kiosk",
        /// Booked by the patient in Mobile JKN.
        MobileJkn => "mobile_jkn",
        /// Imported from the facility's earlier system.
        Import => "import",
    }
}

code_enum! {
    /// Who pays: the patient, or BPJS Kesehatan (JKN) under a SEP.
    pub enum Payer {
        SelfPay => "self_pay",
        Bpjs => "bpjs",
    }
}

code_enum! {
    pub enum AppointmentStatus {
        Booked => "booked",
        Arrived => "arrived",
        Cancelled => "cancelled",
        /// Booked for a day that has passed; worked out, not stored.
        Absent => "absent",
    }
}

code_enum! {
    pub enum ReferralDirection {
        In => "in",
        Out => "out",
    }
}

code_enum! {
    pub enum ReferralKind {
        Surgical => "surgical",
        NonSurgical => "non_surgical",
        Obstetric => "obstetric",
        Child => "child",
        Other => "other",
    }
}

code_enum! {
    pub enum Transport {
        Own => "own",
        OurAmbulance => "our_ambulance",
        OtherAmbulance => "other_ambulance",
    }
}

impl VisitStatus {
    /// True when the visit may move from `self` to `next`.
    pub fn can_move_to(self, next: VisitStatus) -> bool {
        use VisitStatus::*;
        matches!(
            (self, next),
            (Waiting, Ready)
                | (Waiting | Ready | Skipped, Called)
                | (Called, Called)
                | (Called, InExam)
                | (Waiting | Ready, InExam)
                | (Called, Skipped)
                | (InExam, Finished)
                | (Waiting | Ready | Called | Skipped, Cancelled)
        )
    }

    /// Checks a move and returns the error code clients show when it is not
    /// allowed.
    pub fn check_move(self, next: VisitStatus) -> Result<(), DomainError> {
        if self.can_move_to(next) {
            Ok(())
        } else {
            Err(DomainError::InvalidValue {
                field: "status",
                code: "visit.status_invalid",
            })
        }
    }

    /// Still in the queue of the day (not finished, cancelled or skipped).
    pub fn is_open(self) -> bool {
        matches!(
            self,
            VisitStatus::Waiting | VisitStatus::Ready | VisitStatus::Called | VisitStatus::InExam
        )
    }
}

/// Queue numbers read like PD-015: the unit's prefix and three digits (more
/// when a day passes 999 visits).
pub fn queue_code(prefix: &str, number: i32) -> String {
    format!("{prefix}-{number:03}")
}

/// The prefix used when a unit has none: the letters of its code, at most
/// four, or "A".
pub fn default_queue_prefix(unit_code: &str) -> String {
    let letters: String = unit_code
        .chars()
        .filter(char::is_ascii_alphabetic)
        .take(4)
        .collect::<String>()
        .to_ascii_uppercase();
    if letters.is_empty() {
        "A".into()
    } else {
        letters
    }
}

/// Initials for public screens, which never show full names: "Siti Aminah"
/// gives "S. A.".
pub fn public_initials(full_name: &str) -> String {
    full_name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphabetic()))
        .take(3)
        .map(|c| format!("{}.", c.to_uppercase()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_codes() {
        assert_eq!(queue_code("PD", 15), "PD-015");
        assert_eq!(queue_code("A", 1234), "A-1234");
        assert_eq!(default_queue_prefix("POLI-UMUM"), "POLI");
        assert_eq!(default_queue_prefix("12"), "A");
    }

    #[test]
    fn initials_hide_names() {
        assert_eq!(public_initials("Siti Aminah"), "S. A.");
        assert_eq!(public_initials("  maria ulfa  tanjung binti x"), "M. U. T.");
        assert_eq!(public_initials(""), "");
    }

    #[test]
    fn status_moves() {
        use VisitStatus::*;
        assert!(Waiting.can_move_to(Ready));
        assert!(Ready.can_move_to(Called));
        assert!(Called.can_move_to(InExam));
        assert!(InExam.can_move_to(Finished));
        assert!(Skipped.can_move_to(Called));
        assert!(!Finished.can_move_to(Waiting));
        assert!(!InExam.can_move_to(Cancelled));
        assert!(!Cancelled.can_move_to(Called));
    }
}
