// SPDX-License-Identifier: AGPL-3.0-or-later
//! The emergency department: arrivals, triage levels and dispositions.

use crate::DomainError;
use crate::code_enum;

code_enum! {
    /// How the patient reached the emergency department.
    pub enum ArrivalMode {
        WalkIn => "walk_in",
        Ambulance => "ambulance",
        /// Referred by another facility.
        Referral => "referral",
        /// Brought by the police.
        Police => "police",
        Other => "other",
    }
}

code_enum! {
    pub enum CaseKind {
        Trauma => "trauma",
        NonTrauma => "non_trauma",
    }
}

code_enum! {
    /// How an emergency visit ends.
    pub enum Disposition {
        /// Sent home.
        Discharged => "discharged",
        /// Admitted to a ward of this facility.
        Admitted => "admitted",
        /// Referred to another facility.
        Referred => "referred",
        /// Went home at their own request, against medical advice.
        AgainstAdvice => "against_advice",
        /// Left before a doctor saw them.
        LeftUnseen => "left_unseen",
        Died => "died",
        DeadOnArrival => "dead_on_arrival",
    }
}

impl Disposition {
    /// A ward (admission) or a facility (referral) is required.
    pub fn needs_destination(self) -> bool {
        matches!(self, Disposition::Admitted | Disposition::Referred)
    }

    /// The doctor saw the patient: the visit passes through the examination
    /// and is charged as one.
    pub fn was_seen(self) -> bool {
        self != Disposition::LeftUnseen
    }

    /// A primary diagnosis is required before the visit ends.
    pub fn needs_diagnosis(self) -> bool {
        !matches!(self, Disposition::LeftUnseen | Disposition::DeadOnArrival)
    }

    /// The HL7 discharge disposition sent to SATUSEHAT.
    pub fn hl7(self) -> (&'static str, &'static str) {
        match self {
            Disposition::Discharged => ("home", "Home"),
            Disposition::Referred => ("other-hcf", "Other healthcare facility"),
            Disposition::AgainstAdvice => ("aadvice", "Left against advice"),
            Disposition::Died | Disposition::DeadOnArrival => ("exp", "Expired"),
            Disposition::Admitted | Disposition::LeftUnseen => ("oth", "Other"),
        }
    }
}

/// A five-level triage scale: 1 resuscitation, 2 emergency, 3 urgent,
/// 4 semi-urgent, 5 not urgent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TriageLevel(i16);

impl TriageLevel {
    pub fn new(level: i16) -> Result<Self, DomainError> {
        if (1..=5).contains(&level) {
            Ok(TriageLevel(level))
        } else {
            Err(DomainError::InvalidValue {
                field: "level",
                code: "emergency.triage_level_invalid",
            })
        }
    }

    pub fn get(self) -> i16 {
        self.0
    }

    /// Minutes within which a doctor should see the patient.
    pub fn target_minutes(self) -> i64 {
        match self.0 {
            1 => 0,
            2 => 10,
            3 => 30,
            4 => 60,
            _ => 120,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triage_levels() {
        assert!(TriageLevel::new(0).is_err());
        assert!(TriageLevel::new(6).is_err());
        assert_eq!(TriageLevel::new(1).unwrap().target_minutes(), 0);
        assert_eq!(TriageLevel::new(3).unwrap().target_minutes(), 30);
        assert!(TriageLevel::new(1).unwrap() < TriageLevel::new(2).unwrap());
    }

    #[test]
    fn dispositions() {
        assert!(Disposition::Referred.needs_destination());
        assert!(!Disposition::Discharged.needs_destination());
        assert!(!Disposition::LeftUnseen.was_seen());
        assert!(!Disposition::DeadOnArrival.needs_diagnosis());
        assert!(Disposition::Died.needs_diagnosis());
        assert_eq!(Disposition::Died.hl7().0, "exp");
    }
}
