// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files of employees and the monthly payroll.

use super::iso_date;
use rosela_domain::finance::PayMethod;
use rosela_domain::hr::{
    CareerKind, EducationLevel, Employment, PayKind, PayrollStatus, TaxStatus,
};
use rosela_domain::patient::Sex;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

/// One employee with what head counts go by.
#[derive(Debug, Serialize, ToSchema)]
pub struct PersonnelMember {
    pub id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    pub is_active: bool,
    pub sex: Option<Sex>,
    pub education: Option<EducationLevel>,
    pub unit_name: Option<String>,
    pub division: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub position_level: Option<String>,
    pub employment: Option<Employment>,
    pub tax_status: Option<TaxStatus>,
    pub risk_group: Option<String>,
    pub emergency_group: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub joined_on: Option<Date>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub left_on: Option<Date>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub registration_until: Option<Date>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub licence_until: Option<Date>,
    /// Required papers that are not in the file.
    pub missing_documents: i64,
}

/// What is kept of an employee besides the name.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct EmployeeProfile {
    #[serde(default)]
    pub birth_place: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub birth_date: Option<Date>,
    #[serde(default)]
    pub sex: Option<Sex>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub education: Option<EducationLevel>,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    /// The part of the facility, such as nursing or finance.
    #[serde(default)]
    pub division: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub position_group: Option<String>,
    #[serde(default)]
    pub position_level: Option<String>,
    #[serde(default)]
    pub employment: Option<Employment>,
    #[serde(default)]
    pub tax_status: Option<TaxStatus>,
    /// The occupational risk the work carries.
    #[serde(default)]
    pub risk_group: Option<String>,
    /// What the employee does in an emergency.
    #[serde(default)]
    pub emergency_group: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub joined_on: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub left_on: Option<Date>,
    /// The professional registration (STR).
    #[serde(default)]
    pub registration_no: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub registration_until: Option<Date>,
    /// The licence to practise (SIP).
    #[serde(default)]
    pub licence_no: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub licence_until: Option<Date>,
    #[serde(default)]
    pub note: Option<String>,
}

/// An employee's file.
#[derive(Debug, Serialize, ToSchema)]
pub struct Personnel {
    pub id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    pub is_active: bool,
    pub profile: EmployeeProfile,
    pub career: Vec<CareerEntry>,
    pub documents: Vec<EmployeeDocument>,
}

/// A step in the career: a position, a training, an award or a warning.
#[derive(Debug, Serialize, ToSchema)]
pub struct CareerEntry {
    pub id: Uuid,
    pub kind: CareerKind,
    pub title: String,
    pub given_by: Option<String>,
    pub letter_no: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub amount: Option<Decimal>,
    pub note: Option<String>,
    pub recorded_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CareerInput {
    pub kind: CareerKind,
    pub title: String,
    /// The school, the organiser, or who signed the letter.
    #[serde(default)]
    pub given_by: Option<String>,
    #[serde(default)]
    pub letter_no: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
    /// The new pay, for a raise.
    #[schema(value_type = Option<String>, example = "150000.00")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub amount: Option<Decimal>,
    #[serde(default)]
    pub note: Option<String>,
}

/// A paper the facility keeps of its employees.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentKind {
    pub id: Uuid,
    pub name: String,
    pub is_required: bool,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DocumentKindInput {
    pub name: String,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeDocument {
    pub id: Uuid,
    pub kind_id: Option<Uuid>,
    pub kind_name: Option<String>,
    pub title: String,
    pub media_type: String,
    pub size: i32,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub valid_until: Option<Date>,
    #[serde(with = "time::serde::rfc3339")]
    pub uploaded_at: OffsetDateTime,
    pub uploaded_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EmployeeDocumentInput {
    #[serde(default)]
    pub kind_id: Option<Uuid>,
    pub title: String,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub valid_until: Option<Date>,
    /// The document in Base64: a PDF, JPEG, PNG or WebP of at most 10 MB.
    pub content: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PersonnelRemoval {
    pub reason: String,
}

/// Something earned or kept back.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PayLine {
    pub kind: PayKind,
    pub name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

/// What an employee gets every month.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayItemsInput {
    #[serde(default)]
    pub items: Vec<PayLine>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Payroll {
    pub id: Uuid,
    pub number: String,
    /// The first day of the month it is for.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub month: Date,
    pub title: String,
    pub status: PayrollStatus,
    pub created_by_name: String,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub paid_by_name: Option<String>,
    pub method: Option<PayMethod>,
    pub account_name: Option<String>,
    pub reference: Option<String>,
    pub void_reason: Option<String>,
    pub employees: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub earnings: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub deductions: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub net: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PayrollInput {
    /// Any day of the month it is for.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub month: Date,
    pub title: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Payslip {
    pub id: Uuid,
    pub payroll_id: Uuid,
    pub employee_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub position: Option<String>,
    pub number: String,
    pub title: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub month: Date,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub lines: Vec<PayLine>,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub earnings: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub deductions: Decimal,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub net: Decimal,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PayrollDetail {
    pub payroll: Payroll,
    pub payslips: Vec<Payslip>,
}

/// The new lines of a payslip; without any the employee is taken out.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PayslipInput {
    #[serde(default)]
    pub lines: Vec<PayLine>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PayrollPayment {
    /// Today by default.
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub paid_on: Option<Date>,
    pub method: PayMethod,
    /// The cash account it goes through; the method's by default.
    #[serde(default)]
    pub account_id: Option<Uuid>,
    #[serde(default)]
    pub reference: Option<String>,
    /// The total on the screen, so that a late change is noticed.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub expected_net: Decimal,
}
