// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of nutrition: diets, diet orders, the meal list, malnutrition
//! screening and nutrition care notes.

use super::iso_date;
use rosela_domain::nutrition::{DietKind, Intake, Meal, MealStatus, WeightLoss};
use rosela_domain::patient::Sex;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Diet {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: DietKind,
    pub energy_kcal: Option<i32>,
    pub description: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DietInput {
    /// Ignored when changing a diet.
    pub code: String,
    pub name: String,
    pub kind: DietKind,
    #[serde(default)]
    pub energy_kcal: Option<i32>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DietOrderInput {
    pub diet_id: Uuid,
    /// The first day of the diet; today or later.
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    /// The first meal of that day.
    pub starts_meal: Meal,
    /// Allergies, dislikes and anything else the kitchen must know.
    #[serde(default)]
    pub restrictions: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DietOrder {
    pub id: Uuid,
    pub diet_id: Uuid,
    pub diet_name: String,
    pub diet_kind: DietKind,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub starts_on: Date,
    pub starts_meal: Meal,
    pub restrictions: Option<String>,
    pub note: Option<String>,
    pub ordered_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub ordered_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScreeningInput {
    pub weight_loss: WeightLoss,
    pub poor_appetite: bool,
    #[serde(default)]
    pub note: Option<String>,
}

/// A Malnutrition Screening Tool (MST) result.
#[derive(Debug, Serialize, ToSchema)]
pub struct Screening {
    pub id: Uuid,
    pub weight_loss: WeightLoss,
    pub poor_appetite: bool,
    pub score: i16,
    /// A score of 2 or more: the patient should be seen by a dietitian.
    pub at_risk: bool,
    pub note: Option<String>,
    pub recorded_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CareNoteInput {
    pub assessment: String,
    pub diagnosis: String,
    pub intervention: String,
    #[serde(default)]
    pub monitoring: Option<String>,
}

/// A dietitian's note in the assessment, diagnosis, intervention and
/// monitoring steps.
#[derive(Debug, Serialize, ToSchema)]
pub struct CareNote {
    pub id: Uuid,
    pub assessment: String,
    pub diagnosis: String,
    pub intervention: String,
    pub monitoring: Option<String>,
    pub author_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub written_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MealRecord {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    pub meal: Meal,
    pub diet_name: String,
    pub status: MealStatus,
    pub intake: Option<Intake>,
    #[serde(with = "time::serde::rfc3339")]
    pub served_at: OffsetDateTime,
}

/// Everything nutrition knows of one stay.
#[derive(Debug, Serialize, ToSchema)]
pub struct NutritionRecord {
    pub visit_id: Uuid,
    /// Newest start first; the first one that has started is in force.
    pub orders: Vec<DietOrder>,
    pub screenings: Vec<Screening>,
    pub care_notes: Vec<CareNote>,
    pub meals: Vec<MealRecord>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MealListQuery {
    /// Day (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    pub meal: Meal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MealListEntry {
    pub visit_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub age_years: i32,
    pub ward_name: String,
    pub room_name: Option<String>,
    pub bed_code: Option<String>,
    /// The diet in force for this meal; none when nothing was ordered yet.
    pub diet_id: Option<Uuid>,
    pub diet_name: Option<String>,
    pub diet_kind: Option<DietKind>,
    pub restrictions: Option<String>,
    pub diet_note: Option<String>,
    pub status: Option<MealStatus>,
    pub intake: Option<Intake>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub served_at: Option<OffsetDateTime>,
    /// The latest screening found a risk of malnutrition.
    pub at_risk: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServeInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    pub meal: Meal,
    pub status: MealStatus,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct IntakeInput {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub day: Date,
    pub meal: Meal,
    pub intake: Intake,
}

/// When the kitchen serves a meal.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct MealTime {
    pub meal: Meal,
    /// Such as "07:00", in the time of the facility.
    pub at: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MealTimesInput {
    pub items: Vec<MealTime>,
}
