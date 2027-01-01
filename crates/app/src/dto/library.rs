// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library of the facility.

use super::iso_date;
use rosela_domain::billing::MoneyMethod;
use rosela_domain::library::{
    LibraryCondition, LibraryFineReason, LibraryKind, LibraryMemberKind, LibrarySource,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LibrarySetting {
    pub loan_days: i32,
    /// What one member may have at home at once.
    pub max_loans: i32,
    /// For each day that something is late.
    #[schema(value_type = String)]
    pub daily_fine: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryTitle {
    pub id: Uuid,
    pub code: String,
    pub kind: LibraryKind,
    pub name: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub category: Option<String>,
    pub published_in: Option<i32>,
    pub isbn: Option<String>,
    pub pages: Option<i32>,
    pub note: Option<String>,
    pub is_active: bool,
    pub has_file: bool,
    pub copies: i64,
    /// In good order and not lent.
    pub available: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryTitleInput {
    pub code: String,
    pub kind: LibraryKind,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub published_in: Option<i32>,
    #[serde(default)]
    pub isbn: Option<String>,
    #[serde(default)]
    pub pages: Option<i32>,
    #[serde(default)]
    pub note: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryFile {
    /// A PDF or a picture, in Base64.
    pub content: String,
}

/// Words used before, offered while typing.
#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryWords {
    pub author: Vec<String>,
    pub publisher: Vec<String>,
    pub category: Vec<String>,
    pub room: Vec<String>,
    pub shelf: Vec<String>,
    pub box_no: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryCopy {
    pub id: Uuid,
    pub title_id: Uuid,
    pub title_name: String,
    /// The inventory number on the label.
    pub number: String,
    pub source: LibrarySource,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub acquired_on: Option<Date>,
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
    pub condition: LibraryCondition,
    pub room: Option<String>,
    pub shelf: Option<String>,
    pub box_no: Option<String>,
    /// Who has it now.
    pub lent_to: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryCopyInput {
    /// The inventory number on the label.
    pub number: String,
    pub source: LibrarySource,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub acquired_on: Option<Date>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
    pub condition: LibraryCondition,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(default)]
    pub shelf: Option<String>,
    #[serde(default)]
    pub box_no: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryMember {
    pub id: Uuid,
    pub code: String,
    pub kind: LibraryMemberKind,
    pub name: String,
    /// Of the card the member showed.
    pub identity_no: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub joined_on: Date,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub valid_until: Option<Date>,
    /// What the member has at home.
    pub loans: i64,
    #[schema(value_type = String)]
    pub fines_due: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryMemberInput {
    pub code: String,
    pub kind: LibraryMemberKind,
    pub name: String,
    /// Of the card the member showed.
    #[serde(default)]
    pub identity_no: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub joined_on: Date,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub valid_until: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryLoan {
    pub id: Uuid,
    pub copy_id: Uuid,
    pub copy_number: String,
    /// What the copy cost, to go by when it is lost.
    #[schema(value_type = Option<String>)]
    pub copy_price: Option<Decimal>,
    pub title_name: String,
    pub member_id: Uuid,
    pub member_code: String,
    pub member_name: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub lent_on: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub due_on: Date,
    /// Until it came back, or until today.
    pub days_late: i64,
    /// What being late costs so far.
    #[schema(value_type = String)]
    pub late_fine: Decimal,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub returned_on: Option<Date>,
    pub return_condition: Option<LibraryCondition>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryLoanInput {
    pub member_id: Uuid,
    /// The inventory number of the copy.
    pub copy_number: String,
    /// Left out, the usual number of days.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_on: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryExtension {
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub due_on: Date,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryReturnInput {
    pub condition: LibraryCondition,
    /// For what was damaged or lost; being late is worked out.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub fine: Option<Decimal>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryFine {
    pub id: Uuid,
    pub number: String,
    pub loan_id: Uuid,
    pub member_code: String,
    pub member_name: String,
    pub title_name: String,
    pub reason: LibraryFineReason,
    #[schema(value_type = String)]
    pub amount: Decimal,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub created_on: Date,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paid_at: Option<OffsetDateTime>,
    pub paid_by_name: Option<String>,
    pub method: Option<MoneyMethod>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub waived_at: Option<OffsetDateTime>,
    pub waive_reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryFinePayment {
    pub method: MoneyMethod,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LibraryFineWaiver {
    pub reason: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LibraryReturn {
    pub loan: LibraryLoan,
    /// What the member now owes for it.
    pub fines: Vec<LibraryFine>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LibraryTitleQuery {
    /// In name, author, code, ISBN, category or publisher.
    pub q: Option<String>,
    pub kind: Option<LibraryKind>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LibraryMemberQuery {
    pub q: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LibraryLoanQuery {
    /// Not back yet, whenever it was lent.
    pub open: Option<bool>,
    pub member_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LibraryFineQuery {
    /// Neither paid nor let off, whenever it began.
    pub due: Option<bool>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}
