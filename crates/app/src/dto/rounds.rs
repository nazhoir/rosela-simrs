// SPDX-License-Identifier: AGPL-3.0-or-later
//! The round list of the mobile app: a doctor's or nurse's patients of
//! today with their latest vital signs and CPPT state.

use super::{Visit, VitalSigns};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RoundsQuery {
    /// Every open visit of this unit (a nurse's view). Without it, the
    /// visits whose practitioner is the signed-in user's employee record.
    #[serde(default)]
    pub unit_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Rounds {
    /// The employee the user is in this facility; null when the account is
    /// not linked to one (an administrator links it under Users).
    pub practitioner_name: Option<String>,
    pub practitioner_kind: Option<String>,
    pub unit_id: Option<Uuid>,
    pub patients: Vec<RoundPatient>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RoundPatient {
    pub visit: Visit,
    /// The latest vital signs; only for those who may read the record.
    pub vitals: Option<VitalSigns>,
    /// Current signed CPPT notes of the visit.
    pub notes_signed: i64,
    /// True when the user has an unsigned draft note on the visit.
    pub my_draft: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_note_at: Option<OffsetDateTime>,
}
