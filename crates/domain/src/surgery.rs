// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operating theatre: bookings, the WHO Surgical Safety Checklist and
//! the operation report.

use crate::DomainError;
use crate::code_enum;
use std::collections::BTreeMap;

code_enum! {
    pub enum Urgency {
        Elective => "elective",
        Urgent => "urgent",
        Emergency => "emergency",
    }
}

code_enum! {
    pub enum Anaesthesia {
        General => "general",
        Regional => "regional",
        Local => "local",
        Sedation => "sedation",
    }
}

code_enum! {
    pub enum BookingStatus {
        Scheduled => "scheduled",
        InProgress => "in_progress",
        Completed => "completed",
        Cancelled => "cancelled",
    }
}

code_enum! {
    /// The three phases of the WHO Surgical Safety Checklist.
    pub enum ChecklistPhase {
        /// Before induction of anaesthesia.
        SignIn => "sign_in",
        /// Before skin incision.
        TimeOut => "time_out",
        /// Before the patient leaves the operating room.
        SignOut => "sign_out",
    }
}

code_enum! {
    /// An answer to one checklist item.
    pub enum Answer {
        Yes => "yes",
        /// Not applicable, for example no site to mark.
        NotApplicable => "not_applicable",
    }
}

/// One item of the checklist: its code and whether "not applicable" is a
/// valid answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub code: &'static str,
    pub may_not_apply: bool,
}

const fn item(code: &'static str, may_not_apply: bool) -> Item {
    Item {
        code,
        may_not_apply,
    }
}

const SIGN_IN: &[Item] = &[
    // Identity, site, procedure and consent confirmed.
    item("identity_confirmed", false),
    item("site_marked", true),
    item("anaesthesia_check_done", false),
    item("pulse_oximeter_on", false),
    item("allergy_known", false),
    item("airway_risk_prepared", true),
    item("blood_loss_risk_prepared", true),
];

const TIME_OUT: &[Item] = &[
    item("team_introduced", false),
    item("patient_site_procedure_confirmed", false),
    item("antibiotic_given", true),
    item("critical_events_reviewed", false),
    item("sterility_confirmed", false),
    item("imaging_displayed", true),
];

const SIGN_OUT: &[Item] = &[
    item("procedure_recorded", false),
    item("counts_correct", false),
    item("specimen_labelled", true),
    item("equipment_problems_addressed", true),
    item("recovery_concerns_reviewed", false),
];

impl ChecklistPhase {
    /// The items of the phase, after the WHO Surgical Safety Checklist.
    pub fn items(self) -> &'static [Item] {
        match self {
            ChecklistPhase::SignIn => SIGN_IN,
            ChecklistPhase::TimeOut => TIME_OUT,
            ChecklistPhase::SignOut => SIGN_OUT,
        }
    }

    /// The phases that must be recorded before this one.
    pub fn before(self) -> Option<ChecklistPhase> {
        match self {
            ChecklistPhase::SignIn => None,
            ChecklistPhase::TimeOut => Some(ChecklistPhase::SignIn),
            ChecklistPhase::SignOut => Some(ChecklistPhase::TimeOut),
        }
    }
}

/// Checks the answers of a phase: every item answered, only known items,
/// and "not applicable" only where it may be.
pub fn check_answers(
    phase: ChecklistPhase,
    answers: &BTreeMap<String, Answer>,
) -> Result<(), DomainError> {
    let items = phase.items();
    if answers.keys().any(|k| !items.iter().any(|i| i.code == k)) {
        return Err(DomainError::InvalidValue {
            field: "answers",
            code: "surgery.checklist_unknown_item",
        });
    }
    for i in items {
        match answers.get(i.code) {
            None => {
                return Err(DomainError::InvalidValue {
                    field: "answers",
                    code: "surgery.checklist_incomplete",
                });
            }
            Some(Answer::NotApplicable) if !i.may_not_apply => {
                return Err(DomainError::InvalidValue {
                    field: "answers",
                    code: "surgery.checklist_item_required",
                });
            }
            _ => {}
        }
    }
    Ok(())
}

/// `OK-2026-000001`: the facility's calendar year and a number that starts
/// again every year.
pub fn booking_number(year: i32, n: i32) -> String {
    format!("OK-{year:04}-{n:06}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_yes(phase: ChecklistPhase) -> BTreeMap<String, Answer> {
        phase
            .items()
            .iter()
            .map(|i| (i.code.to_owned(), Answer::Yes))
            .collect()
    }

    #[test]
    fn checklist_answers() {
        let mut a = all_yes(ChecklistPhase::SignIn);
        assert!(check_answers(ChecklistPhase::SignIn, &a).is_ok());
        a.insert("site_marked".into(), Answer::NotApplicable);
        assert!(check_answers(ChecklistPhase::SignIn, &a).is_ok());
        a.insert("identity_confirmed".into(), Answer::NotApplicable);
        assert!(check_answers(ChecklistPhase::SignIn, &a).is_err());
        let mut b = all_yes(ChecklistPhase::TimeOut);
        b.remove("team_introduced");
        assert!(check_answers(ChecklistPhase::TimeOut, &b).is_err());
        let mut c = all_yes(ChecklistPhase::SignOut);
        c.insert("something_else".into(), Answer::Yes);
        assert!(check_answers(ChecklistPhase::SignOut, &c).is_err());
        assert_eq!(
            ChecklistPhase::SignOut.before(),
            Some(ChecklistPhase::TimeOut)
        );
    }

    #[test]
    fn numbers() {
        assert_eq!(booking_number(2026, 7), "OK-2026-000007");
    }
}
