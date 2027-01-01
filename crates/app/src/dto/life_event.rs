// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths and immunisations.

use super::iso_date;
use rosela_domain::life_event::{BirthOutcome, DeathPlace, Delivery, VaccineProgramme};
use rosela_domain::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LifeEventQuery {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Birth {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub mother_id: Uuid,
    pub mother_mrn: String,
    pub mother_name: String,
    /// The record of a child born alive.
    pub child_id: Option<Uuid>,
    pub child_mrn: Option<String>,
    pub child_name: Option<String>,
    pub outcome: BirthOutcome,
    #[serde(with = "time::serde::rfc3339")]
    pub born_at: OffsetDateTime,
    pub sex: Sex,
    pub delivery: Delivery,
    pub gestation_weeks: Option<i16>,
    pub child_number: Option<i16>,
    pub birth_order: i16,
    pub weight_g: Option<i32>,
    #[schema(value_type = Option<String>, example = "49.5")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub length_cm: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "49.5")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub head_cm: Option<Decimal>,
    pub apgar_1: Option<i16>,
    pub apgar_5: Option<i16>,
    pub apgar_10: Option<i16>,
    pub father_name: Option<String>,
    pub attendant_id: Option<Uuid>,
    pub attendant_name: Option<String>,
    pub complication: Option<String>,
    pub note: Option<String>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BirthInput {
    pub outcome: BirthOutcome,
    #[serde(with = "time::serde::rfc3339")]
    pub born_at: OffsetDateTime,
    pub sex: Sex,
    pub delivery: Delivery,
    #[serde(default)]
    pub gestation_weeks: Option<i16>,
    /// Which child of the mother.
    #[serde(default)]
    pub child_number: Option<i16>,
    /// Which of a multiple birth; 1 when left out.
    #[serde(default)]
    pub birth_order: Option<i16>,
    /// More than one child in this birth.
    #[serde(default)]
    pub several: bool,
    #[serde(default)]
    pub weight_g: Option<i32>,
    #[schema(value_type = Option<String>, example = "49.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub length_cm: Option<Decimal>,
    #[schema(value_type = Option<String>, example = "49.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub head_cm: Option<Decimal>,
    #[serde(default)]
    pub apgar_1: Option<i16>,
    #[serde(default)]
    pub apgar_5: Option<i16>,
    #[serde(default)]
    pub apgar_10: Option<i16>,
    #[serde(default)]
    pub father_name: Option<String>,
    #[serde(default)]
    pub attendant_id: Option<Uuid>,
    #[serde(default)]
    pub complication: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Death {
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub visit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub died_at: OffsetDateTime,
    pub place: DeathPlace,
    pub immediate_cause: Option<String>,
    pub antecedent_cause: Option<String>,
    pub underlying_cause: Option<String>,
    /// ICD-10 of the underlying cause.
    pub underlying_code: Option<String>,
    pub other_conditions: Option<String>,
    pub note: Option<String>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeathInput {
    #[serde(default)]
    pub visit_id: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    pub died_at: OffsetDateTime,
    pub place: DeathPlace,
    #[serde(default)]
    pub immediate_cause: Option<String>,
    #[serde(default)]
    pub antecedent_cause: Option<String>,
    #[serde(default)]
    pub underlying_cause: Option<String>,
    #[serde(default)]
    pub underlying_code: Option<String>,
    #[serde(default)]
    pub other_conditions: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// When a patient died, or nothing.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeathOf {
    pub death: Option<Death>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Immunization {
    pub id: Uuid,
    pub vaccine: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub given_on: Date,
    pub dose_number: Option<i16>,
    pub batch_no: Option<String>,
    pub site: Option<String>,
    /// Given somewhere else and copied from a card.
    pub elsewhere: bool,
    pub given_by: Option<String>,
    pub reaction: Option<String>,
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(with = "iso_date::option")]
    pub expires_on: Option<Date>,
    pub programme: Option<VaccineProgramme>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImmunizationInput {
    pub vaccine: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub given_on: Date,
    #[serde(default)]
    pub dose_number: Option<i16>,
    #[serde(default)]
    pub batch_no: Option<String>,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub elsewhere: bool,
    #[serde(default)]
    pub given_by: Option<String>,
    #[serde(default)]
    pub reaction: Option<String>,
    /// The expiry date on the vial.
    #[schema(value_type = Option<String>, format = Date)]
    #[serde(default, with = "iso_date::option")]
    pub expires_on: Option<Date>,
    #[serde(default)]
    pub programme: Option<VaccineProgramme>,
}
