// SPDX-License-Identifier: AGPL-3.0-or-later
//! What Rosela sends to other systems, starting with SATUSEHAT.

use crate::code_enum;

code_enum! {
    pub enum SatusehatEnvironment {
        Development => "development",
        Staging => "staging",
        Production => "production",
    }
}

code_enum! {
    /// Where a visit stands with SATUSEHAT.
    pub enum SubmissionStatus {
        Queued => "queued",
        Sent => "sent",
        /// Waiting for a person (see the problem) or for the next attempt.
        Failed => "failed",
        /// SATUSEHAT cannot take this visit, for example a patient without NIK.
        Skipped => "skipped",
    }
}

code_enum! {
    /// Why a visit was not sent; the screen explains each one.
    pub enum SubmissionProblem {
        NotConfigured => "not_configured",
        PatientWithoutNik => "patient_without_nik",
        PatientNotFound => "patient_not_found",
        PractitionerMissing => "practitioner_missing",
        PractitionerNotFound => "practitioner_not_found",
        LocationMissing => "location_missing",
        Unauthorized => "unauthorized",
        Rejected => "rejected",
        Unreachable => "unreachable",
    }
}

code_enum! {
    /// BPJS gateway environment.
    pub enum BpjsEnvironment {
        Development => "development",
        Production => "production",
    }
}
