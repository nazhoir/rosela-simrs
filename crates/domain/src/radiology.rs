// SPDX-License-Identifier: AGPL-3.0-or-later
//! Radiology: examinations by DICOM modality, orders and reports.

use crate::code_enum;

code_enum! {
    /// DICOM modality codes the facility orders by.
    pub enum Modality {
        /// Computed radiography (X-ray).
        #[serde(rename = "CR")]
        Cr => "CR",
        /// Digital radiography (X-ray).
        #[serde(rename = "DX")]
        Dx => "DX",
        #[serde(rename = "CT")]
        Ct => "CT",
        #[serde(rename = "MR")]
        Mr => "MR",
        /// Ultrasound.
        #[serde(rename = "US")]
        Us => "US",
        /// Mammography.
        #[serde(rename = "MG")]
        Mg => "MG",
        /// Fluoroscopy.
        #[serde(rename = "FL")]
        Fl => "FL",
        #[serde(rename = "OT")]
        Ot => "OT",
    }
}

code_enum! {
    pub enum RadiologyStatus {
        /// On the modality worklist.
        Ordered => "ordered",
        /// Images taken; waiting for the report.
        Performed => "performed",
        /// The radiologist's report is released.
        Reported => "reported",
        Cancelled => "cancelled",
    }
}

code_enum! {
    /// How the modality states the dose: air kerma, dose length product,
    /// dose area product or an effective dose.
    pub enum DoseUnit {
        Mgy => "mgy",
        MgyCm => "mgy_cm",
        GyCm2 => "gy_cm2",
        MgyCm2 => "mgy_cm2",
        Msv => "msv",
    }
}

/// Fills a PACS viewer URL template. Values are percent-encoded; a
/// template without a placeholder is refused when it is saved.
pub fn viewer_link(template: &str, accession: &str, study_uid: Option<&str>) -> String {
    let enc = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    template
        .replace("{accession}", &enc(accession))
        .replace("{study_uid}", &enc(study_uid.unwrap_or_default()))
}

/// True when a template has at least one placeholder.
pub fn has_placeholder(template: &str) -> bool {
    template.contains("{accession}") || template.contains("{study_uid}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_the_viewer_template() {
        assert_eq!(
            viewer_link(
                "https://pacs.example/viewer?acc={accession}&uid={study_uid}",
                "RAD-2026-000001",
                Some("1.2.840.1")
            ),
            "https://pacs.example/viewer?acc=RAD-2026-000001&uid=1.2.840.1"
        );
        assert_eq!(viewer_link("x/{accession}", "a b&c", None), "x/a%20b%26c");
        assert!(!has_placeholder("https://pacs.example/"));
        assert_eq!(Modality::parse("CT"), Some(Modality::Ct));
    }
}
