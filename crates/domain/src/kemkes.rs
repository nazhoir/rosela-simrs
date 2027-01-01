// SPDX-License-Identifier: AGPL-3.0-or-later
//! Services of the Ministry of Health beside SATUSEHAT.

use crate::code_enum;

code_enum! {
    pub enum KemkesService {
        /// Referrals between facilities.
        Sisrute => "sisrute",
        /// The beds of a hospital.
        SirsOnline => "sirs_online",
    }
}

code_enum! {
    /// Why Sisrute is asked for a patient.
    pub enum SisruteKind {
        Outpatient => "outpatient",
        /// Emergency or inpatient care.
        Emergency => "emergency",
        /// An examination or a specimen only; the patient stays ours.
        Partial => "partial",
    }
}

impl SisruteKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Outpatient => "1",
            Self::Emergency => "2",
            Self::Partial => "3",
        }
    }
}

code_enum! {
    /// A code list of Sisrute.
    pub enum SisruteList {
        Facility => "facility",
        Reason => "reason",
        Diagnosis => "diagnosis",
        Service => "service",
        Criterion => "criterion",
        SpecialCriterion => "special_criterion",
        Staff => "staff",
        ServiceCategory => "service_category",
        CareClass => "care_class",
        CareKind => "care_kind",
        Equipment => "equipment",
        Infrastructure => "infrastructure",
    }
}

code_enum! {
    /// What SIRS Online was last told of a room.
    pub enum SirsRoomStatus {
        Pending => "pending",
        Sent => "sent",
        Failed => "failed",
        Deleted => "deleted",
    }
}
