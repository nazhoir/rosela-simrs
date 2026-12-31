// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mandiri Inhealth.

use super::iso_date;
use rosela_domain::inhealth::{InhealthAccident, InhealthCare, InhealthKind, InhealthList};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthSettings {
    pub configured: bool,
    pub enabled: bool,
    pub base_url: String,
    pub provider_code: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InhealthSettingsInput {
    pub enabled: bool,
    pub base_url: String,
    pub provider_code: String,
    /// Blank keeps the stored one.
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InhealthListQuery {
    pub list: InhealthList,
    pub q: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InhealthCodeQuery {
    #[param(inline)]
    pub kind: InhealthKind,
    /// Part of the name, or the code.
    #[serde(default)]
    pub q: Option<String>,
}

/// Something of the facility and its code at Inhealth.
#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthCode {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
    pub code_name: Option<String>,
    /// Agreed with the insurer; the facility's own when there is none.
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
    /// The facility's tariff.
    #[schema(value_type = Option<String>)]
    pub own_price: Option<Decimal>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InhealthCodeInput {
    pub kind: InhealthKind,
    /// Empty removes the code.
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InhealthMemberQuery {
    pub card_number: String,
    pub care: InhealthCare,
    pub polyclinic_code: String,
}

/// A member as Inhealth knows them today.
#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthMember {
    pub card_number: String,
    pub name: String,
    pub birth_date: Option<String>,
    pub product: Option<String>,
    pub class_code: Option<String>,
    pub class_name: Option<String>,
    pub company: Option<String>,
    pub provider_code: Option<String>,
    pub provider_name: Option<String>,
    pub bpjs_card: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InhealthLetterInput {
    pub card_number: String,
    pub care: InhealthCare,
    pub polyclinic_code: String,
    #[serde(default)]
    pub referral_number: Option<String>,
    #[serde(default)]
    pub referral_provider: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub referred_on: Option<Date>,
    pub diagnosis_code: String,
    #[serde(default)]
    pub second_diagnosis: Option<String>,
    /// Three digits, such as `000` for outpatients.
    pub class_code: String,
    #[serde(default)]
    pub room_service_code: Option<String>,
    pub accident: InhealthAccident,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthLetter {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub number: String,
    pub care: InhealthCare,
    pub card_number: String,
    pub member_name: String,
    pub mrn: String,
    pub patient_name: String,
    pub unit_name: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub served_on: Date,
    pub polyclinic_code: String,
    pub referral_number: Option<String>,
    pub referral_provider: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub referred_on: Option<Date>,
    pub diagnosis_code: String,
    pub second_diagnosis: Option<String>,
    pub class_code: String,
    pub room_service_code: Option<String>,
    pub accident: InhealthAccident,
    pub note: Option<String>,
    pub plan: Option<String>,
    pub company: Option<String>,
    pub created_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// The Inhealth side of a visit.
#[derive(Debug, Serialize, ToSchema)]
pub struct VisitInhealth {
    /// Off: there is nothing to show.
    pub enabled: bool,
    pub letter: Option<InhealthLetter>,
    /// To start a letter with.
    pub polyclinic_code: Option<String>,
    pub diagnosis_code: Option<String>,
    pub inpatient: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InhealthDeleteInput {
    pub reason: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InhealthLetterQuery {
    #[serde(with = "iso_date")]
    #[param(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[param(value_type = String, format = Date)]
    pub to: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthBillLine {
    pub description: String,
    /// Missing: this has no code at Inhealth yet.
    pub code: Option<String>,
    pub code_name: Option<String>,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = String)]
    pub price: Decimal,
    #[schema(value_type = String)]
    pub amount: Decimal,
}

/// The charges of a visit with the codes and prices of Inhealth.
#[derive(Debug, Serialize, ToSchema)]
pub struct InhealthBill {
    pub letter: InhealthLetter,
    pub lines: Vec<InhealthBillLine>,
    #[schema(value_type = String)]
    pub total: Decimal,
}
