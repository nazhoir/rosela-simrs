// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anatomical pathology and microbiology: studies of one specimen that are
//! reported in words, isolates and susceptibilities.

use crate::code_enum;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

code_enum! {
    pub enum StudyKind {
        /// Anatomical pathology: histology, cytology.
        Pathology => "pathology",
        Microbiology => "microbiology",
    }
}

impl StudyKind {
    /// Prefix of its order numbers.
    pub fn prefix(self) -> &'static str {
        match self {
            StudyKind::Pathology => "PA",
            StudyKind::Microbiology => "MB",
        }
    }
}

code_enum! {
    pub enum StudyStatus {
        /// Waiting for the specimen.
        Ordered => "ordered",
        /// The laboratory has the specimen.
        Received => "received",
        /// The report was released.
        Reported => "reported",
        Cancelled => "cancelled",
    }
}

code_enum! {
    pub enum Susceptibility {
        Susceptible => "susceptible",
        /// Susceptible at increased exposure.
        Intermediate => "intermediate",
        Resistant => "resistant",
    }
}

code_enum! {
    pub enum Growth {
        /// Still growing: a preliminary report.
        Pending => "pending",
        NoGrowth => "no_growth",
        Growth => "growth",
        /// Normal flora or several contaminants.
        Contaminated => "contaminated",
    }
}

/// One antibiotic against one organism.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct AntibioticResult {
    pub antibiotic: String,
    pub result: Susceptibility,
    /// Minimum inhibitory concentration as reported ("<=0.25").
    #[serde(default)]
    pub mic: Option<String>,
    /// Zone of inhibition in millimetres.
    #[serde(default)]
    pub zone_mm: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Isolate {
    pub organism: String,
    /// Colony count or how much grew ("> 10^5 CFU/mL").
    #[serde(default)]
    pub quantity: Option<String>,
    /// Resistance found: ESBL, MRSA, a carbapenemase.
    #[serde(default)]
    pub resistance: Option<String>,
    #[serde(default)]
    pub antibiotics: Vec<AntibioticResult>,
}

/// What a report says, by kind of study.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schema(as = StudyFindings)]
pub enum Findings {
    Pathology {
        macroscopic: String,
        microscopic: String,
        /// Immunohistochemistry and special stains.
        #[serde(default)]
        stains: Option<String>,
    },
    Microbiology {
        /// Gram, Ziehl-Neelsen, KOH and other direct stains.
        #[serde(default)]
        microscopy: Option<String>,
        growth: Growth,
        #[serde(default)]
        isolates: Vec<Isolate>,
    },
}

impl Findings {
    pub fn kind(&self) -> StudyKind {
        match self {
            Findings::Pathology { .. } => StudyKind::Pathology,
            Findings::Microbiology { .. } => StudyKind::Microbiology,
        }
    }

    pub fn isolates(&self) -> &[Isolate] {
        match self {
            Findings::Pathology { .. } => &[],
            Findings::Microbiology { isolates, .. } => isolates,
        }
    }
}

/// Fewest isolates of an organism that make a percentage worth reading
/// (CLSI M39).
pub const ANTIBIOGRAM_MIN_ISOLATES: i64 = 30;
