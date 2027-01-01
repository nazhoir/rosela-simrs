// SPDX-License-Identifier: AGPL-3.0-or-later
//! Consultations between staff, and scanned documents of a patient.

use crate::code_enum;

code_enum! {
    pub enum ConsultationKind {
        /// One doctor asks another.
        Medical => "medical",
        /// A nurse or midwife reports to a doctor (SBAR).
        Nursing => "nursing",
    }
}

code_enum! {
    pub enum ConsultationPurpose {
        Opinion => "opinion",
        Evaluation => "evaluation",
        JointCare => "joint_care",
        TakeOver => "take_over",
        Perioperative => "perioperative",
        /// What a nurse reports.
        Report => "report",
    }
}

code_enum! {
    pub enum ConsultationStatus {
        Requested => "requested",
        Answered => "answered",
        Cancelled => "cancelled",
    }
}

code_enum! {
    pub enum FileCategory {
        Identity => "identity",
        Guarantee => "guarantee",
        Referral => "referral",
        Consent => "consent",
        Result => "result",
        Letter => "letter",
        Record => "record",
        Photo => "photo",
        Other => "other",
    }
}

/// The largest document, in bytes.
pub const MAX_FILE_SIZE: usize = 10 * 1024 * 1024;

/// The media type of a document by its first bytes; what a browser says
/// about a file is not trusted.
pub fn media_type(content: &[u8]) -> Option<&'static str> {
    if content.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if content.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if content.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if content.starts_with(b"RIFF") && content.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documents_are_told_by_their_first_bytes() {
        assert_eq!(media_type(b"%PDF-1.7\n"), Some("application/pdf"));
        assert_eq!(media_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(media_type(b"RIFF\0\0\0\0WAVE"), None);
        assert_eq!(media_type(b"<html><script>"), None);
        assert_eq!(media_type(b""), None);
    }
}
