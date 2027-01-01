// SPDX-License-Identifier: AGPL-3.0-or-later
//! The patient portal: account states and activation codes.

use crate::code_enum;

code_enum! {
    pub enum PortalStatus {
        /// Invited; waits for the patient to set a password with the code.
        Invited => "invited",
        Active => "active",
        Revoked => "revoked",
    }
}

code_enum! {
    /// What a patient writes about.
    pub enum ConversationKind {
        Question => "question",
        Complaint => "complaint",
        Suggestion => "suggestion",
    }
}

/// An activation code as typed by the patient, normalised before it is
/// compared: lower case, without spaces or dashes.
pub fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_normalised() {
        assert_eq!(normalize_code(" AbCd-efgh-2345 "), "abcdefgh2345");
    }
}
