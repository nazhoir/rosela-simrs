// SPDX-License-Identifier: AGPL-3.0-or-later
//! Guarantee letters of Mandiri Inhealth.

use crate::code_enum;

code_enum! {
    pub enum InhealthCare {
        PrimaryOutpatient => "primary_outpatient",
        PrimaryInpatient => "primary_inpatient",
        ReferredOutpatient => "referred_outpatient",
        ReferredInpatient => "referred_inpatient",
    }
}

impl InhealthCare {
    pub fn code(self) -> &'static str {
        match self {
            Self::PrimaryOutpatient => "1",
            Self::PrimaryInpatient => "2",
            Self::ReferredOutpatient => "3",
            Self::ReferredInpatient => "4",
        }
    }
}

code_enum! {
    pub enum InhealthAccident {
        None => "none",
        Work => "work",
        Traffic => "traffic",
    }
}

impl InhealthAccident {
    pub fn code(self) -> &'static str {
        match self {
            Self::None => "0",
            Self::Work => "1",
            Self::Traffic => "2",
        }
    }
}

code_enum! {
    /// What of the facility has a code at Inhealth.
    pub enum InhealthKind {
        Polyclinic => "polyclinic",
        Doctor => "doctor",
        /// Procedures, examinations and rooms.
        Tariff => "tariff",
    }
}

code_enum! {
    /// A list of Inhealth.
    pub enum InhealthList {
        Polyclinic => "polyclinic",
        Provider => "provider",
    }
}
