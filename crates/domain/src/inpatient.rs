// SPDX-License-Identifier: AGPL-3.0-or-later
//! Inpatient care: care classes, beds, admissions, discharges and the days
//! of a stay that are charged.

use crate::DomainError;
use crate::code_enum;
use time::Date;

code_enum! {
    /// The care class of a room (kelas perawatan).
    pub enum CareClass {
        Vvip => "vvip",
        Vip => "vip",
        #[serde(rename = "class_1")]
        Class1 => "class_1",
        #[serde(rename = "class_2")]
        Class2 => "class_2",
        #[serde(rename = "class_3")]
        Class3 => "class_3",
        /// Intensive care unit.
        Icu => "icu",
        /// Intensive cardiac care unit.
        Iccu => "iccu",
        /// Neonatal intensive care unit.
        Nicu => "nicu",
        /// Paediatric intensive care unit.
        Picu => "picu",
        /// High care unit.
        Hcu => "hcu",
        Isolation => "isolation",
    }
}

impl CareClass {
    /// Intensive and high care rooms, counted apart in bed reports.
    pub fn is_intensive(self) -> bool {
        matches!(
            self,
            CareClass::Icu | CareClass::Iccu | CareClass::Nicu | CareClass::Picu | CareClass::Hcu
        )
    }
}

impl CareClass {
    /// The class code Rosela assumes for BPJS bed availability (Aplicares)
    /// when the facility sets none. Check against the reference list of the
    /// facility's Aplicares documentation; each code can be changed.
    pub fn aplicares_code(self) -> &'static str {
        match self {
            CareClass::Vvip => "VVP",
            CareClass::Vip => "VIP",
            CareClass::Class1 => "KL1",
            CareClass::Class2 => "KL2",
            CareClass::Class3 => "KL3",
            CareClass::Icu => "ICU",
            CareClass::Iccu => "ICC",
            CareClass::Nicu => "NIC",
            CareClass::Picu => "PIC",
            CareClass::Hcu => "HCU",
            CareClass::Isolation => "ISO",
        }
    }
}

code_enum! {
    /// The class a BPJS participant is entitled to (hak kelas).
    pub enum EntitledClass {
        #[serde(rename = "class_1")]
        Class1 => "class_1",
        #[serde(rename = "class_2")]
        Class2 => "class_2",
        #[serde(rename = "class_3")]
        Class3 => "class_3",
    }
}

code_enum! {
    pub enum RoomSex {
        Male => "male",
        Female => "female",
        Mixed => "mixed",
    }
}

code_enum! {
    pub enum BedStatus {
        Available => "available",
        Occupied => "occupied",
        /// Being cleaned after a patient left.
        Cleaning => "cleaning",
        /// Out of use.
        Maintenance => "maintenance",
    }
}

impl BedStatus {
    /// Status changes made by hand; occupied comes only with a stay.
    pub fn can_set(self, next: BedStatus) -> bool {
        use BedStatus::*;
        matches!(
            (self, next),
            (Cleaning, Available) | (Available | Cleaning, Maintenance) | (Maintenance, Available)
        )
    }
}

code_enum! {
    /// Where the patient came from.
    pub enum AdmissionOrigin {
        Emergency => "emergency",
        Outpatient => "outpatient",
        /// Admitted directly, for example a planned admission.
        Direct => "direct",
    }
}

code_enum! {
    /// How the patient left (cara keluar).
    pub enum DischargeKind {
        /// Sent home by the doctor.
        OnAdvice => "on_advice",
        /// At their own request, against medical advice (pulang paksa).
        AgainstAdvice => "against_advice",
        Referred => "referred",
        /// Left without telling anyone.
        Absconded => "absconded",
        Died => "died",
    }
}

impl DischargeKind {
    /// The HL7 discharge disposition sent to SATUSEHAT.
    pub fn hl7(self) -> (&'static str, &'static str) {
        match self {
            DischargeKind::OnAdvice => ("home", "Home"),
            DischargeKind::Referred => ("other-hcf", "Other healthcare facility"),
            DischargeKind::AgainstAdvice | DischargeKind::Absconded => {
                ("aadvice", "Left against advice")
            }
            DischargeKind::Died => ("exp", "Expired"),
        }
    }
}

code_enum! {
    /// The patient's state at discharge (keadaan keluar).
    pub enum DischargeCondition {
        Recovered => "recovered",
        Improved => "improved",
        NotImproved => "not_improved",
        Died => "died",
    }
}

/// Checks that the kind and the condition of a discharge agree: a death is
/// recorded as both, never as one alone.
pub fn check_discharge(
    kind: DischargeKind,
    condition: DischargeCondition,
) -> Result<(), DomainError> {
    if (kind == DischargeKind::Died) == (condition == DischargeCondition::Died) {
        Ok(())
    } else {
        Err(DomainError::InvalidValue {
            field: "condition",
            code: "inpatient.discharge_condition_mismatch",
        })
    }
}

/// Days charged for a bed, from the day the patient lay down in it to the
/// day they left it, in the facility's calendar: the night is what counts,
/// so a stay that starts and ends on the same day is 0 days here.
pub fn nights(from: Date, to: Date) -> i64 {
    (to - from).whole_days().max(0)
}

/// The length of stay (lama dirawat) in days: discharge day minus
/// admission day, and at least one, so a patient admitted and discharged on
/// the same day is charged one day.
pub fn length_of_stay(admitted: Date, discharged: Date) -> i64 {
    nights(admitted, discharged).max(1)
}

/// Spreads the days of a stay over its beds. `segments` are the calendar
/// days each bed started and ended, in order; the result has the days
/// charged for each. When the nights add up to less than the length of
/// stay (a same-day stay), the last bed takes the difference.
pub fn charged_days(segments: &[(Date, Date)]) -> Vec<i64> {
    let mut days: Vec<i64> = segments.iter().map(|(a, b)| nights(*a, *b)).collect();
    if let (Some((first, _)), Some((_, last))) = (segments.first(), segments.last()) {
        let total = length_of_stay(*first, *last);
        let sum: i64 = days.iter().sum();
        if sum < total
            && let Some(d) = days.last_mut()
        {
            *d += total - sum;
        }
    }
    days
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn codes_match_json() {
        for c in CareClass::ALL {
            let json = serde_json::to_string(c).unwrap();
            assert_eq!(json, format!("\"{}\"", c.as_str()));
        }
    }

    #[test]
    fn bed_status_changes() {
        assert!(BedStatus::Cleaning.can_set(BedStatus::Available));
        assert!(BedStatus::Available.can_set(BedStatus::Maintenance));
        assert!(!BedStatus::Occupied.can_set(BedStatus::Available));
        assert!(!BedStatus::Available.can_set(BedStatus::Occupied));
    }

    #[test]
    fn discharge_kind_and_condition_agree() {
        assert!(check_discharge(DischargeKind::Died, DischargeCondition::Died).is_ok());
        assert!(check_discharge(DischargeKind::OnAdvice, DischargeCondition::Died).is_err());
        assert!(check_discharge(DischargeKind::Died, DischargeCondition::Improved).is_err());
        assert!(check_discharge(DischargeKind::Referred, DischargeCondition::NotImproved).is_ok());
    }

    #[test]
    fn days_of_a_stay() {
        assert_eq!(
            length_of_stay(date!(2026 - 12 - 1), date!(2026 - 12 - 1)),
            1
        );
        assert_eq!(
            length_of_stay(date!(2026 - 12 - 1), date!(2026 - 12 - 4)),
            3
        );
        assert_eq!(
            charged_days(&[(date!(2026 - 12 - 1), date!(2026 - 12 - 1))]),
            vec![1]
        );
        assert_eq!(
            charged_days(&[
                (date!(2026 - 12 - 1), date!(2026 - 12 - 3)),
                (date!(2026 - 12 - 3), date!(2026 - 12 - 5)),
            ]),
            vec![2, 2]
        );
        // Moved on the day of admission, discharged the same day.
        assert_eq!(
            charged_days(&[
                (date!(2026 - 12 - 1), date!(2026 - 12 - 1)),
                (date!(2026 - 12 - 1), date!(2026 - 12 - 1)),
            ]),
            vec![0, 1]
        );
        assert!(CareClass::Icu.is_intensive());
        assert!(!CareClass::Class3.is_intensive());
    }
}
