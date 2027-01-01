// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shape of a form definition.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormCategory)]
pub enum Category {
    /// Looking for a disease or a risk in someone not known to have it.
    Screening,
    /// What a profession finds when it takes on a patient, or looks again.
    Assessment,
    /// Observations repeated through a stay, with early warning scores.
    Monitoring,
    /// Findings of an examination such as an ECG or an ultrasound.
    Examination,
    /// Before, during and after surgery and anaesthesia.
    Perioperative,
    /// Criteria to enter or leave a unit.
    Criteria,
    /// Notes, education, case management and reports of a procedure.
    Care,
    /// Agreements and refusals that the patient or family signs.
    Consent,
    /// Statements that a doctor or the facility gives out.
    Letter,
    /// Patient safety incidents and accidents at work.
    Incident,
    /// Whether a unit or a member of staff works as agreed.
    Audit,
    /// Healthcare associated infections.
    Surveillance,
    /// Water, waste and pests.
    Sanitation,
    /// Building work and what it does to safety and infections.
    Construction,
}

/// What a record of the form belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormScope)]
pub enum Scope {
    /// A visit of a patient, in the medical record.
    #[default]
    Visit,
    /// A day in the facility, for quality and safety.
    Facility,
}

impl Category {
    pub const ALL: [Category; 14] = [
        Category::Screening,
        Category::Assessment,
        Category::Monitoring,
        Category::Examination,
        Category::Perioperative,
        Category::Criteria,
        Category::Care,
        Category::Consent,
        Category::Letter,
        Category::Incident,
        Category::Audit,
        Category::Surveillance,
        Category::Sanitation,
        Category::Construction,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Category::Screening => "screening",
            Category::Assessment => "assessment",
            Category::Monitoring => "monitoring",
            Category::Examination => "examination",
            Category::Perioperative => "perioperative",
            Category::Criteria => "criteria",
            Category::Care => "care",
            Category::Consent => "consent",
            Category::Letter => "letter",
            Category::Incident => "incident",
            Category::Audit => "audit",
            Category::Surveillance => "surveillance",
            Category::Sanitation => "sanitation",
            Category::Construction => "construction",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == value)
    }
}

/// The lists of phrases and templates that a facility keeps for itself.
/// Nursing problems have the plans that belong to them.
pub const PHRASE_LISTS: [&str; 18] = [
    "nursing_adult",
    "nursing_dental",
    "nursing_child",
    "nursing_eye",
    "nursing_emergency",
    "nursing_icu",
    "nursing_picu",
    "nursing_nicu",
    "nursing_psychiatric",
    "nursing_geriatric",
    "nursing_neonate",
    "examination",
    "radiology_report",
    "operation_report",
    "education",
    "checkup_conclusion",
    "checkup_advice",
    "consent",
];

/// Who may fill a form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormAuthor)]
pub enum Author {
    /// Any clinical staff who may record forms.
    #[default]
    Staff,
    /// Doctors only.
    Doctor,
}

/// How much attention a result needs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, ToSchema,
)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormLevel)]
pub enum Level {
    Normal,
    Low,
    Moderate,
    High,
    Critical,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Normal => "normal",
            Level::Low => "low",
            Level::Moderate => "moderate",
            Level::High => "high",
            Level::Critical => "critical",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        [
            Level::Normal,
            Level::Low,
            Level::Moderate,
            Level::High,
            Level::Critical,
        ]
        .into_iter()
        .find(|l| l.as_str() == value)
    }
}

/// Where the questions, points and cut-offs come from.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormSource)]
pub struct Source {
    pub citation: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Whom the form is meant for. Outside it the form can still be filled;
/// the result says that it was.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormApplies)]
pub struct Applies {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_age_months: Option<i32>,
    /// The first age, in months, that is too old.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below_age_months: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormDefinition)]
pub struct Definition {
    pub code: String,
    pub title: String,
    pub category: Category,
    /// Groups the form in lists: "Gizi", "Kanker".
    pub group: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "is_visit")]
    pub scope: Scope,
    #[serde(default)]
    pub author: Author,
    /// The wording belongs to someone else, so the form takes scores only.
    #[serde(default)]
    pub licensed: bool,
    /// Filled again and again during a visit; the visit shows the records
    /// as one table over time.
    #[serde(default)]
    pub series: bool,
    pub sources: Vec<Source>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applies: Option<Applies>,
    pub sections: Vec<Section>,
    #[serde(default)]
    pub scores: Vec<Score>,
    /// The first rule that holds is the conclusion. Without one, the first
    /// score's band is.
    #[serde(default)]
    pub conclusions: Vec<Rule>,
    /// Every rule that holds is shown.
    #[serde(default)]
    pub alerts: Vec<Rule>,
    /// The text that is printed instead of the questions and answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<Letter>,
    /// Rates over many records, such as compliance or infections per 1,000
    /// device days.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<Measure>,
    /// Who signs besides the author.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signers: Vec<Signer>,
}

fn is_visit(scope: &Scope) -> bool {
    *scope == Scope::Visit
}

/// `count` over `of`, times `per`. A number counts as it is. A question
/// answered yes counts one; in `of` so does one answered no, and one that
/// does not apply counts nowhere.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormMeasure)]
pub struct Measure {
    pub id: String,
    pub label: String,
    pub count: Vec<String>,
    pub of: Vec<String>,
    pub per: u32,
    pub unit: String,
}

/// A letter or a form to agree to, as people read it.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormLetter)]
pub struct Letter {
    /// The code in the number of a letter (`0012/SKS/XII/2026`). Without
    /// one the text has no number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_code: Option<String>,
    pub paragraphs: Vec<Paragraph>,
}

/// Text with `{places}` for answers and for facts such as `{patient.name}`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormParagraph)]
pub struct Paragraph {
    pub text: String,
    /// Left out unless this holds. A paragraph whose answers are all open is
    /// left out as well.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub when: Option<Condition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormSigner)]
pub struct Signer {
    pub id: String,
    /// "Pasien atau keluarga", "Saksi".
    pub label: String,
    #[serde(default)]
    pub optional: bool,
}

impl Definition {
    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.sections.iter().flat_map(|s| &s.items)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormSection)]
pub struct Section {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormItemKind)]
pub enum ItemKind {
    /// Answered `true` or `false`.
    YesNo,
    /// One of `options`.
    Choice,
    /// Any of `options`, as a list.
    Multi,
    Number,
    Text,
    LongText,
    /// A list of phrases, from the facility's own list or typed.
    Phrases,
    Date,
    /// Worked out from other answers by `formula`.
    Calculated,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormOption)]
pub struct Opt {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<i32>,
}

/// Points of a number, yes/no answer or anything a condition can test.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormPoints)]
pub struct Points {
    #[schema(value_type = Object)]
    pub when: Condition,
    pub score: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = FormFormula)]
pub enum Formula {
    /// Weight in kg over height in cm, as kg/m².
    Bmi,
    /// Cigarettes a day over 20, times years smoked.
    PackYears,
    /// Everything given, added up; what is left open counts as nothing.
    Sum,
    /// The first less the second; what is left open counts as nothing.
    Difference,
    /// Mean arterial pressure from systolic and diastolic.
    MeanPressure,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormItem)]
pub struct Item {
    pub id: String,
    pub label: String,
    pub kind: ItemKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Questions may be left open.
    #[serde(default)]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Opt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Digits after the decimal separator; whole numbers by default.
    #[serde(default)]
    pub decimals: u8,
    /// Asked only when this holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub show_if: Option<Condition>,
    /// The first that holds gives the points.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Points>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formula: Option<Formula>,
    /// The answers a formula works on, in its order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    /// The vital sign that fills the answer at first (`weight`, `systolic`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vital: Option<String>,
    /// The facility's list to pick from: phrases for `phrases`, templates
    /// for `long_text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phrases: Option<String>,
    /// In a series: added up for each day.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daily_total: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormScore)]
pub struct Score {
    pub id: String,
    pub label: String,
    /// The items it adds up; every item with points when left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Number answers added as they are, such as the scores of scales.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sum: Vec<String>,
    /// Points that do not come from an answer, such as age.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<Points>,
    /// The patient's age in years is added to the score.
    #[serde(default)]
    pub add_age_years: bool,
    /// The most points of any one item instead of their sum.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub highest: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bands: Vec<Band>,
}

/// What a range of a score means; both ends belong to it.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormBand)]
pub struct Band {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
    pub label: String,
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = FormRule)]
pub struct Rule {
    #[schema(value_type = Object)]
    pub when: Condition,
    pub label: String,
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
}

/// A test on the answers, the scores or the patient. The fields that are
/// given must all hold; an answer that is missing fails every test on it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    /// The item to test with `is`, `any_of`, `gte` or `lt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The score to test with `gte` or `lt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<String>,
    /// Tests the patient's age in months with `gte` or `lt`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub age_months: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<String>,
    /// Equal to this value; for a list of answers, holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub any_of: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gte: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lt: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub all: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub any: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not: Option<Box<Condition>>,
    /// How many of these items were answered yes, tested with `gte` or `lt`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yes_count: Vec<String>,
    /// Always holds: the last rule of a list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub otherwise: bool,
}
