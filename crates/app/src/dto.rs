// SPDX-License-Identifier: AGPL-3.0-or-later
//! Request and response shapes shared with the API's OpenAPI schema. Field
//! names are English; user-facing text lives in `@rosela/i18n`.

use rosela_domain::facility::{FacilityKind, UnitKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    pub status: String,
    pub version: String,
}

// ----- setup -----------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct SetupStatus {
    /// True until the first administrator exists.
    pub needs_setup: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetupRequest {
    /// Printed in the API log on first start, or set in configuration.
    pub setup_token: String,
    pub facility: NewFacility,
    pub admin: NewAdmin,
    pub telemetry: TelemetrySettingsInput,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewAdmin {
    pub username: String,
    pub display_name: String,
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TelemetryPreviewRequest {
    pub setup_token: String,
    pub facility: NewFacility,
    pub telemetry: TelemetrySettingsInput,
}

// ----- auth ------------------------------------------------------------------

#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoginStatus {
    /// Signed in.
    Ok,
    /// Password accepted; call `/auth/mfa/verify` with a TOTP or recovery code.
    MfaRequired,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LoginResponse {
    pub status: LoginStatus,
    /// Send this value in the `X-CSRF-Token` header on every request that
    /// changes data while using the session cookie.
    pub csrf_token: String,
    /// Only for native clients (`X-Rosela-Client: native`); browsers get a
    /// cookie instead and this field is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MfaVerifyRequest {
    /// Six-digit TOTP code or a recovery code (`xxxx-xxxx-xxxx`).
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TotpSetupResponse {
    pub secret_base32: String,
    pub otpauth_uri: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TotpConfirmRequest {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecoveryCodes {
    /// Shown once. Each code works one time.
    pub codes: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Me {
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub mfa_enabled: bool,
    pub csrf_token: String,
    pub facilities: Vec<MyFacility>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyFacility {
    pub facility: Facility,
    pub permissions: Vec<String>,
}

// ----- core ------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Facility {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: FacilityKind,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub is_active: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewFacility {
    pub code: String,
    pub name: String,
    pub kind: FacilityKind,
    pub regency: Option<String>,
    pub province: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Unit {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: UnitKind,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUnit {
    pub code: String,
    pub name: String,
    pub kind: UnitKind,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Employee {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewEmployee {
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Tariff {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    /// Rupiah as a decimal string with two places, for example "150000.00".
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTariff {
    pub code: String,
    pub name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
}

// ----- terminology -----------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct Icd10Code {
    pub code: String,
    pub display: String,
}

// ----- audit -----------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditEvent {
    pub seq: i64,
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    pub actor_user_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub outcome: String,
    pub ip: Option<String>,
    pub request_id: Option<String>,
    pub reason: Option<String>,
    pub details: serde_json::Value,
}

// ----- telemetry -------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize, Serialize, ToSchema)]
pub struct TelemetrySettingsInput {
    pub update_check: bool,
    pub register_facility: bool,
    pub public_listing: bool,
    pub basic_stats: bool,
    pub contact_email: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TelemetrySettingsView {
    pub update_check: bool,
    pub register_facility: bool,
    pub public_listing: bool,
    pub basic_stats: bool,
    pub contact_email: Option<String>,
    /// True when `ROSELA_TELEMETRY=off` blocks every transmission.
    pub kill_switch_active: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub updated_at: Option<OffsetDateTime>,
}

pub use rosela_telemetry::TelemetryPreview;

/// Wrapper for list responses, leaving room for a cursor later.
#[derive(Debug, Serialize, ToSchema)]
pub struct List<T: utoipa::ToSchema> {
    pub items: Vec<T>,
}
