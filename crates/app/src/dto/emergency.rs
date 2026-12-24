// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the emergency department: arrivals, triage, dispositions and
//! the board.

use super::Visit;
use rosela_domain::emergency::{ArrivalMode, CaseKind, Disposition};
use rosela_domain::patient::Sex;
use rosela_domain::visit::Payer;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// A patient who cannot be identified yet. Registered on arrival with an
/// estimated age; the identity is completed later on the patient page.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UnidentifiedPatient {
    pub sex: Sex,
    /// Estimated age in years.
    pub estimated_age: i16,
}

/// An arrival: an existing patient (`patient_id`) or one who cannot be
/// identified yet (`unidentified`), exactly one of the two.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ArrivalInput {
    pub unit_id: Uuid,
    #[serde(default)]
    pub patient_id: Option<Uuid>,
    #[serde(default)]
    pub unidentified: Option<UnidentifiedPatient>,
    pub arrival_mode: ArrivalMode,
    #[serde(default)]
    pub referred_from: Option<String>,
    #[serde(default)]
    pub brought_by: Option<String>,
    pub case_kind: CaseKind,
    pub chief_complaint: String,
    /// The doctor in charge, when already known.
    #[serde(default)]
    pub practitioner_id: Option<Uuid>,
    /// BPJS for a JKN participant, who then needs a SEP.
    #[serde(default = "self_pay")]
    pub payer: Payer,
}

fn self_pay() -> Payer {
    Payer::SelfPay
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TriageInput {
    /// 1 resuscitation, 2 emergency, 3 urgent, 4 semi-urgent, 5 not urgent.
    pub level: i16,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DispositionInput {
    pub disposition: Disposition,
    /// The doctor in charge; required when the visit has none and the
    /// patient was seen.
    #[serde(default)]
    pub practitioner_id: Option<Uuid>,
    /// Ward for an admission, facility for a referral.
    #[serde(default)]
    pub destination: Option<String>,
    /// Why the patient was referred or left against advice.
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub time_of_death: Option<OffsetDateTime>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Triage {
    pub id: Uuid,
    pub level: i16,
    pub note: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub triaged_at: OffsetDateTime,
    pub triaged_by_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmergencyVisit {
    pub visit: Visit,
    /// True when the patient was registered without identity.
    pub unidentified: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub arrived_at: OffsetDateTime,
    pub arrival_mode: ArrivalMode,
    pub referred_from: Option<String>,
    pub brought_by: Option<String>,
    pub case_kind: CaseKind,
    pub chief_complaint: String,
    pub triage_level: Option<i16>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub triaged_at: Option<OffsetDateTime>,
    /// Minutes within which a doctor should see the patient, from the
    /// triage level.
    pub target_minutes: Option<i64>,
    /// True when the target passed and no doctor started the examination.
    pub overdue: bool,
    pub disposition: Option<Disposition>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub disposition_at: Option<OffsetDateTime>,
    pub disposition_by_name: Option<String>,
    pub destination: Option<String>,
    pub disposition_reason: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub time_of_death: Option<OffsetDateTime>,
    pub disposition_note: Option<String>,
    /// Every triage, newest first; filled when one visit is opened.
    pub triages: Vec<Triage>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EmergencyBoardQuery {
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    /// Also patients who left in the last 24 hours.
    #[serde(default)]
    pub recent: bool,
}
