// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical forms: the catalogue, checking answers, records and register.

use super::{PatientSummary, iso_date};
use rosela_clinical_forms::{
    Answers, Applies, Author, Category, Definition, Evaluation, Level, Scope,
};
use rosela_domain::emr::FormStatus;
use rosela_domain::patient::Sex;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

pub use rosela_clinical_forms::Definition as FormDefinition;

/// A form in the list of forms to fill.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormSummary {
    pub code: String,
    pub title: String,
    pub category: Category,
    pub group: String,
    pub description: Option<String>,
    pub author: Author,
    /// Takes scores only, because the wording belongs to someone else.
    pub licensed: bool,
    /// Filled again and again during a visit.
    pub series: bool,
    /// Whether a record belongs to a visit, or to a day in the facility.
    pub scope: Scope,
    pub applies: Option<Applies>,
}

/// Answers by item: true or false, a value of an option, a list of those,
/// a number, text or a date (`YYYY-MM-DD`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct FormAnswers {
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
}

/// What answers come to, without saving them.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormCheck {
    /// The questions that apply, given the answers so far. Empty when an
    /// answer is invalid.
    pub asked: Vec<String>,
    /// Required questions still open.
    pub missing: Vec<String>,
    /// Answers that cannot be saved.
    pub invalid: Vec<FormAnswerError>,
    /// The answers as they would be saved, with calculated ones.
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    pub result: Option<Evaluation>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormAnswerError {
    pub item: String,
    pub code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FormInput {
    /// Code of the form.
    pub form: String,
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    /// When it was observed; now by default.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub observed_at: Option<OffsetDateTime>,
    /// Who signed besides the author, for forms with `signers`.
    #[serde(default)]
    pub signatures: Vec<FormSignature>,
    /// Signs at once; otherwise the record stays a draft.
    #[serde(default)]
    pub sign: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FormUpdate {
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    /// When it was observed; unchanged by default.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub observed_at: Option<OffsetDateTime>,
    /// Who signed besides the author, for forms with `signers`.
    #[serde(default)]
    pub signatures: Vec<FormSignature>,
    #[serde(default)]
    pub sign: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FormCorrection {
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    /// When it was observed; unchanged by default.
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub observed_at: Option<OffsetDateTime>,
    /// Who signed besides the author, for forms with `signers`.
    #[serde(default)]
    pub signatures: Vec<FormSignature>,
    pub reason: String,
}

/// The signature of a patient, a relative or a witness.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FormSignature {
    /// The `id` of one of the form's `signers`.
    pub role: String,
    pub name: String,
    /// What was drawn, as an SVG path in a box of 400 by 160. Without it
    /// the printed paper is signed by hand.
    #[serde(default)]
    pub drawing: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FormVoid {
    pub reason: String,
}

/// A record in a list.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormEntry {
    pub id: Uuid,
    /// Empty when the record was imported and its visit was not.
    pub visit_id: Option<Uuid>,
    /// The visit's number in the system the record was imported from.
    pub old_reference: Option<String>,
    pub form: String,
    pub title: String,
    pub category: Category,
    pub status: FormStatus,
    /// The conclusion; empty while a draft is incomplete, and for a form
    /// that only records what was found.
    pub outcome: Option<String>,
    pub level: Option<Level>,
    pub author_name: String,
    pub author_profession: Option<String>,
    pub is_mine: bool,
    /// Its form is filled again and again during a visit.
    pub series: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub observed_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub signed_at: Option<OffsetDateTime>,
    /// A later record corrects this one.
    pub replaced_by: Option<Uuid>,
}

/// A record with the form it was filled with.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormRecord {
    #[serde(flatten)]
    pub entry: FormEntry,
    pub patient: PatientSummary,
    pub unit_name: Option<String>,
    /// Of the visit, or the day an imported record was made.
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub visit_date: Date,
    /// Age in months on the day of the visit, as scoring uses it.
    pub age_months: i32,
    pub definition: Definition,
    /// The questions that applied.
    pub asked: Vec<String>,
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    pub result: Evaluation,
    pub replaces: Option<Uuid>,
    pub correction_reason: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub voided_at: Option<OffsetDateTime>,
    pub voided_by_name: Option<String>,
    pub void_reason: Option<String>,
    /// Number of a letter, given when it is signed.
    pub number: Option<String>,
    /// The text of a letter or consent, filled in; empty for other forms.
    pub letter: Vec<String>,
    pub signatures: Vec<FormSignature>,
    /// The viewer may still change, correct or void it.
    pub editable: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PatientFormsQuery {
    /// Only this form.
    pub form: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FormRegisterQuery {
    pub category: Category,
    /// Only this form.
    pub form: Option<String>,
    pub level: Option<Level>,
    /// First day (`YYYY-MM-DD`); the first of this month by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    /// Last day; today by default. At most 366 days after `from`.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// Signed forms of a period: how many at each level, and the records.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormRegister {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    pub recap: Vec<FormRecap>,
    pub total: i64,
    /// The newest records, at most 2000; `total` counts them all.
    pub items: Vec<FormRegisterEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormRecap {
    pub form: String,
    pub title: String,
    /// Empty for a form without a conclusion.
    pub level: Option<Level>,
    pub records: i64,
    pub patients: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormRegisterEntry {
    pub id: Uuid,
    pub visit_id: Option<Uuid>,
    pub old_reference: Option<String>,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    pub age_years: i32,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub visit_date: Date,
    pub unit_name: Option<String>,
    pub form: String,
    pub title: String,
    pub outcome: Option<String>,
    pub level: Option<Level>,
    pub author_name: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub signed_at: Option<OffsetDateTime>,
}

/// The signed records of one form at a visit, side by side.
#[derive(Debug, Serialize, ToSchema)]
pub struct FormSeries {
    pub definition: Definition,
    pub entries: Vec<FormSeriesEntry>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FormSeriesEntry {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub observed_at: OffsetDateTime,
    pub author_name: String,
    #[schema(value_type = BTreeMap<String, serde_json::Value>)]
    pub answers: Answers,
    pub result: Evaluation,
}

/// A phrase or template that the facility keeps for its forms.
#[derive(Debug, Serialize, ToSchema)]
pub struct Phrase {
    pub id: Uuid,
    /// `nursing_adult`, `radiology_report`, `education` and so on.
    pub list: String,
    /// The nursing problem that a plan belongs to.
    pub parent_id: Option<Uuid>,
    pub title: String,
    /// The text of a template; a phrase is its title.
    pub body: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PhraseInput {
    /// List and parent are ignored when changing a phrase.
    pub list: String,
    #[serde(default)]
    pub parent_id: Option<Uuid>,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PhraseQuery {
    pub list: String,
    /// Include phrases that are no longer used.
    #[serde(default)]
    pub all: bool,
}
