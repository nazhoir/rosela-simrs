// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the patient portal: access managed by staff, signing in, and
//! what a patient reads of their own record.

use super::iso_date;
use rosela_domain::billing::InvoiceStatus;
use rosela_domain::portal::PortalStatus;
use rosela_domain::visit::{Payer, VisitStatus};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalAccess {
    /// Empty when the patient was never invited.
    pub status: Option<PortalStatus>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub invited_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub code_expires_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub activated_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_login_at: Option<OffsetDateTime>,
}

/// The activation code, shown once to hand over to the patient.
#[derive(Debug, Serialize, ToSchema)]
pub struct PortalInvite {
    pub code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    pub mrn: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalFacility {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PortalActivateInput {
    pub facility_id: Uuid,
    /// Medical record number, as on the patient card.
    pub mrn: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub birth_date: Date,
    pub code: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PortalLoginInput {
    pub facility_id: Uuid,
    pub mrn: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalSessionInfo {
    /// Sent back in the CSRF header on requests that change data.
    pub csrf_token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalProfile {
    pub mrn: String,
    pub full_name: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub birth_date: Date,
    pub sex: String,
    pub phone: Option<String>,
    pub facility_name: String,
    pub csrf_token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalVisit {
    pub id: Uuid,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub status: VisitStatus,
    pub payer: Payer,
    /// ICD-10 code and name, the primary diagnosis first.
    pub diagnoses: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalLabItem {
    pub test_name: String,
    pub value: Option<String>,
    pub unit: Option<String>,
    pub reference: Option<String>,
    /// normal, low, high, critical_low, critical_high or abnormal.
    pub flag: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalLabOrder {
    pub number: String,
    #[serde(with = "time::serde::rfc3339")]
    pub validated_at: OffsetDateTime,
    pub conclusion: Option<String>,
    pub items: Vec<PortalLabItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalRadiologyReport {
    pub number: String,
    pub exam_name: String,
    pub modality: String,
    pub findings: String,
    pub impression: String,
    #[serde(with = "time::serde::rfc3339")]
    pub reported_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalInvoice {
    pub number: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub visit_date: Date,
    pub unit_name: String,
    pub status: InvoiceStatus,
    #[schema(value_type = String)]
    pub total: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paid_at: Option<OffsetDateTime>,
}
