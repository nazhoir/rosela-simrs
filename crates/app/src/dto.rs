// SPDX-License-Identifier: AGPL-3.0-or-later
//! Request and response shapes shared with the API's OpenAPI schema. Field
//! names are English; user-facing text lives in `@rosela/i18n`.

use rosela_domain::claim::TariffCategory;
pub use rosela_domain::facility::SupportService;
use rosela_domain::facility::{FacilityKind, FacilityTimeZone, PractitionerKind, UnitKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// For fields that are on unless a request says otherwise.
fn yes() -> bool {
    true
}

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
    /// Native clients only (`X-Rosela-Client: native`); browsers get a
    /// cookie instead and these fields are absent. Send it as
    /// `Authorization: Bearer`. While `status` is `mfa_required` it only
    /// works for `/auth/mfa/verify`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token: Option<String>,
    /// Native clients only, after a completed sign-in. Exchange it at
    /// `/auth/refresh` for a new pair before the access token expires. Each
    /// refresh token works once; using one twice ends the session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    /// Native clients only: seconds until the access token expires.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<i64>,
    /// Native clients only, when the request had no `X-Rosela-Device`
    /// header: a new device ID to store and send from now on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// While `status` is `mfa_required`: the second factors this account
    /// can use, the preferred one first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mfa_methods: Option<Vec<MfaMethod>>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MfaMethod {
    Passkey,
    Totp,
    RecoveryCode,
}

/// Options for `navigator.credentials.create()` or `.get()`, in the WebAuthn
/// JSON form (binary values as base64url).
#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyOptions {
    pub options: serde_json::Value,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyRegisterRequest {
    /// A name the user recognises, for example "Laptop poli".
    pub name: String,
    /// The `PublicKeyCredential` from `navigator.credentials.create()`, as JSON.
    pub credential: serde_json::Value,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasskeyLoginRequest {
    /// The `PublicKeyCredential` from `navigator.credentials.get()`, as JSON.
    pub credential: serde_json::Value,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyInfo {
    pub id: Uuid,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PasskeyAdded {
    pub passkey: PasskeyInfo,
    /// Present when this passkey turned two-step verification on: ten
    /// one-time recovery codes, shown once.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_codes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RefreshRequest {
    pub refresh_token: String,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClientKind {
    Browser,
    Native,
}

/// One signed-in device of the current user.
#[derive(Debug, Serialize, ToSchema)]
pub struct SessionInfo {
    pub id: Uuid,
    pub kind: ClientKind,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    /// The session making this request.
    pub current: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RevokedSessions {
    pub ended: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    /// Someone signed in to this account from a device not seen before.
    NewDeviceLogin,
    /// A refresh token was used twice, so that session was ended.
    RefreshTokenReused,
    /// Too many wrong passwords; sign-in was paused for a while.
    AccountLocked,
    /// The user changed their password; other sessions were ended.
    PasswordChanged,
    /// An admin set a temporary password; every session was ended.
    PasswordReset,
}

impl NotificationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            NotificationKind::NewDeviceLogin => "new_device_login",
            NotificationKind::RefreshTokenReused => "refresh_token_reused",
            NotificationKind::AccountLocked => "account_locked",
            NotificationKind::PasswordChanged => "password_changed",
            NotificationKind::PasswordReset => "password_reset",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "new_device_login" => Some(NotificationKind::NewDeviceLogin),
            "password_changed" => Some(NotificationKind::PasswordChanged),
            "password_reset" => Some(NotificationKind::PasswordReset),
            "refresh_token_reused" => Some(NotificationKind::RefreshTokenReused),
            "account_locked" => Some(NotificationKind::AccountLocked),
            _ => None,
        }
    }
}

/// A security notice for the signed-in user.
#[derive(Debug, Serialize, ToSchema)]
pub struct SecurityNotification {
    pub id: Uuid,
    pub kind: NotificationKind,
    /// `ip` and `user_agent` of the sign-in, where known.
    pub details: serde_json::Value,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub read_at: Option<OffsetDateTime>,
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
    /// The session of this request; `session.ended` events name it.
    pub session_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub mfa_enabled: bool,
    /// An authenticator app is set up (as the only or a fallback factor).
    pub totp_enabled: bool,
    /// The password was set by an admin and must be changed before anything
    /// else; until then the account has no permissions.
    pub must_change_password: bool,
    /// Passkeys are configured on this installation.
    pub passkeys_available: bool,
    pub csrf_token: String,
    pub facilities: Vec<MyFacility>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyFacility {
    pub facility: Facility,
    pub permissions: Vec<String>,
    /// Names of the user's roles here, for display.
    pub roles: Vec<String>,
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
    /// The letterhead of what the facility gives out.
    pub address: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub time_zone: FacilityTimeZone,
    pub is_active: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Name and letterhead of a facility.
#[derive(Debug, Deserialize, ToSchema)]
pub struct FacilityIdentity {
    pub name: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub regency: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NewFacility {
    pub code: String,
    pub name: String,
    pub kind: FacilityKind,
    pub regency: Option<String>,
    pub province: Option<String>,
    /// WIB when left out.
    #[serde(default)]
    pub time_zone: Option<FacilityTimeZone>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FacilityTimeZoneInput {
    pub time_zone: FacilityTimeZone,
}

/// Where the calls of a unit are said out loud.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CallVoice {
    /// By the queue displays that serve the unit.
    #[default]
    Devices,
    /// By the unit's staff computers that have the call voice turned on.
    Workstation,
    /// By both.
    Both,
}

impl CallVoice {
    pub fn as_str(self) -> &'static str {
        match self {
            CallVoice::Devices => "devices",
            CallVoice::Workstation => "workstation",
            CallVoice::Both => "both",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "devices" => Some(CallVoice::Devices),
            "workstation" => Some(CallVoice::Workstation),
            "both" => Some(CallVoice::Both),
            _ => None,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Unit {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: UnitKind,
    /// Prefix of queue numbers (PD gives PD-001). Empty: the letters of the code.
    pub queue_prefix: Option<String>,
    pub call_voice: CallVoice,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UnitCallVoice {
    pub call_voice: CallVoice,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUnit {
    pub code: String,
    pub name: String,
    pub kind: UnitKind,
    /// One to four capital letters.
    #[serde(default)]
    pub queue_prefix: Option<String>,
    #[serde(default)]
    pub call_voice: CallVoice,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Employee {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    /// Set for employees who serve patients (doctors, nurses, pharmacists).
    pub practitioner_kind: Option<PractitionerKind>,
    pub nik: Option<String>,
    /// SATUSEHAT practitioner ID.
    pub ihs_number: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewEmployee {
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    #[serde(default)]
    pub practitioner_kind: Option<PractitionerKind>,
    #[serde(default)]
    pub nik: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct EmployeeUpdate {
    pub full_name: String,
    pub profession: String,
    pub practitioner_kind: Option<PractitionerKind>,
    pub nik: Option<String>,
    pub ihs_number: Option<String>,
    pub is_active: bool,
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
    /// Where it goes in an INA-CBG claim; without one the kind of charge decides.
    pub claim_category: Option<TariffCategory>,
    /// Code in KPTL, the ministry's classification of procedures and services.
    pub kptl_code: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewTariff {
    pub code: String,
    pub name: String,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// Where it goes in an INA-CBG claim; without one the kind of charge decides.
    #[serde(default)]
    pub claim_category: Option<TariffCategory>,
    /// Code in KPTL, the ministry's classification of procedures and services.
    #[serde(default)]
    pub kptl_code: Option<String>,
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

/// The newest release the registry reported (only with the update check on).
#[derive(Debug, Serialize, ToSchema)]
pub struct ReleaseInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_url: Option<String>,
    pub security: bool,
    /// True when `latest_version` is newer than this installation.
    pub newer: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub checked_at: OffsetDateTime,
}

/// The doctor responsible for a supporting service, named on its reports.
#[derive(Debug, Serialize, ToSchema)]
pub struct ServiceLead {
    pub service: SupportService,
    pub employee_id: Uuid,
    pub employee_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServiceLeadInput {
    /// A doctor of the facility; none when left out.
    #[serde(default)]
    pub employee_id: Option<Uuid>,
}

/// Wrapper for list responses, leaving room for a cursor later.
#[derive(Debug, Serialize, ToSchema)]
pub struct List<T: utoipa::ToSchema> {
    pub items: Vec<T>,
}

// ----- users and roles -------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct Permission {
    pub code: String,
    /// English description from the catalogue; clients show their own text.
    pub description: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Role {
    pub id: Uuid,
    /// Stable code of a system role (`system_admin`, `facility_admin`,
    /// `staff`); generated for roles made in a facility.
    pub code: String,
    pub name: String,
    /// System roles exist in every facility and cannot be changed.
    pub is_system: bool,
    pub permissions: Vec<String>,
    /// Users holding this role in the facility.
    pub user_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RoleInput {
    pub name: String,
    pub permissions: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FacilityUser {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub is_active: bool,
    pub mfa_enabled: bool,
    pub must_change_password: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_login_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// Roles held in this facility.
    pub role_ids: Vec<Uuid>,
    /// The employee record this account is in this facility, if any: the
    /// author of notes and the owner of the mobile round list.
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewUser {
    pub username: String,
    pub display_name: String,
    /// Given to the user in person; they must change it at first sign-in.
    pub temporary_password: String,
    pub role_ids: Vec<Uuid>,
    #[serde(default)]
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UserUpdate {
    pub display_name: String,
    /// The user's roles in this facility. Empty removes the user from it.
    pub role_ids: Vec<Uuid>,
    /// The employee record this account is in this facility; empty unlinks.
    #[serde(default)]
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordReset {
    pub temporary_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

// ----- single sign-on ---------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct SsoStatus {
    pub enabled: bool,
    /// Provider name for the sign-in button.
    pub label: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SsoRedirect {
    /// Open this address in the browser to continue at the provider.
    pub authorization_url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SsoIdentity {
    pub issuer: String,
    /// Verified e-mail address from the provider, if it gave one.
    pub email: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub linked_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SsoCallback {
    pub code: Option<String>,
    pub state: Option<String>,
    /// Set by the provider when the user cancelled or it refused.
    pub error: Option<String>,
}

// ----- devices ---------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    /// Self-service kiosk (APM) for registration and queue tickets.
    Kiosk,
    /// Screen that calls queue numbers.
    QueueDisplay,
    /// Where staff scan their card to clock in and out.
    AttendanceStation,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DeviceKind::Kiosk => "kiosk",
            DeviceKind::QueueDisplay => "queue_display",
            DeviceKind::AttendanceStation => "attendance_station",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "kiosk" => Some(DeviceKind::Kiosk),
            "queue_display" => Some(DeviceKind::QueueDisplay),
            "attendance_station" => Some(DeviceKind::AttendanceStation),
            _ => None,
        }
    }
}

/// What a queue display does with a call. A kiosk always uses `display_voice`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DeviceMode {
    /// Shows the calls and says them out loud.
    #[default]
    DisplayVoice,
    /// Shows the calls without sound.
    DisplayOnly,
    /// Says the calls; the screen only shows that the device is listening.
    VoiceOnly,
}

impl DeviceMode {
    pub fn as_str(self) -> &'static str {
        match self {
            DeviceMode::DisplayVoice => "display_voice",
            DeviceMode::DisplayOnly => "display_only",
            DeviceMode::VoiceOnly => "voice_only",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "display_voice" => Some(DeviceMode::DisplayVoice),
            "display_only" => Some(DeviceMode::DisplayOnly),
            "voice_only" => Some(DeviceMode::VoiceOnly),
            _ => None,
        }
    }
}

/// A unit a device serves.
#[derive(Debug, Serialize, ToSchema)]
pub struct DeviceUnit {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Device {
    pub id: Uuid,
    pub name: String,
    pub kind: DeviceKind,
    pub mode: DeviceMode,
    /// The units the device serves. Empty: every unit of the facility.
    pub units: Vec<DeviceUnit>,
    /// `waiting` for a pairing code to be used, `paired`, or `revoked`.
    pub status: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub pairing_expires_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paired_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_seen_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewDevice {
    pub name: String,
    pub kind: DeviceKind,
    #[serde(default)]
    pub mode: DeviceMode,
    /// The units it serves. Empty or left out: every unit.
    #[serde(default)]
    pub unit_ids: Vec<Uuid>,
}

/// Where a device stands and what it does there.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DevicePlacement {
    pub mode: DeviceMode,
    /// The units it serves. Empty: every unit.
    pub unit_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DevicePairing {
    pub device: Device,
    /// Type this code on the device within 15 minutes. Shown once.
    pub pairing_code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PairRequest {
    pub pairing_code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DevicePaired {
    /// Kept by the device and sent as `Authorization: Device <token>`.
    pub device_token: String,
    pub device: DeviceSelf,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DeviceSelf {
    pub id: Uuid,
    pub name: String,
    pub kind: DeviceKind,
    pub mode: DeviceMode,
    /// The units the device serves. Empty: every unit of the facility.
    pub unit_ids: Vec<Uuid>,
    pub facility_id: Uuid,
    pub facility_name: String,
}

impl DeviceSelf {
    /// Whether the device serves a unit.
    pub fn serves(&self, unit_id: Uuid) -> bool {
        self.unit_ids.is_empty() || self.unit_ids.contains(&unit_id)
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MfaMethods {
    /// The second factors of the account waiting to sign in, preferred first.
    pub mfa_methods: Vec<MfaMethod>,
    /// CSRF token of the waiting session, for the second-factor requests of
    /// a browser that arrived by a redirect (single sign-on).
    pub csrf_token: String,
}

mod asset;
mod bank_transfer;
mod billing;
mod blood;
mod bpjs;
mod bpjs_record;
mod cashbook;
mod cashier;
mod checkup;
mod claim;
mod clinical;
mod clock;
mod consultation;
mod drug_claim;
mod emergency;
mod envlab;
mod fee;
mod fhir_api;
mod filing;
mod finance;
mod forms;
mod hr;
mod inhealth;
mod inpatient;
mod jkn;
mod kemkes;
mod lab;
mod lab_study;
mod library;
mod life_event;
mod medication;
mod nutrition;
mod office;
mod outpatient;
mod payable;
mod payments;
mod pcare;
mod personnel;
mod pharmacy;
mod pivot;
mod planning;
mod portal;
mod portal_message;
mod project;
mod quality;
mod radiology;
mod report;
mod rounds;
mod sale;
mod satusehat;
mod shop;
mod sso_provider;
mod stats;
mod stock;
mod store_work;
mod supply;
mod surgery;
mod system;
mod tariff;
mod ticket;
pub use asset::*;
pub use bank_transfer::*;
pub use billing::*;
pub use blood::*;
pub use bpjs::*;
pub use bpjs_record::*;
pub use cashbook::*;
pub use cashier::*;
pub use checkup::*;
pub use claim::*;
pub use clinical::*;
pub use clock::*;
pub use consultation::*;
pub use drug_claim::*;
pub use emergency::*;
pub use envlab::*;
pub use fee::*;
pub use fhir_api::*;
pub use filing::*;
pub use finance::*;
pub use forms::*;
pub use hr::*;
pub use inhealth::*;
pub use inpatient::*;
pub use jkn::*;
pub use kemkes::*;
pub use lab::*;
pub use lab_study::*;
pub use library::*;
pub use life_event::*;
pub use medication::*;
pub use nutrition::*;
pub use office::*;
pub use outpatient::*;
pub use payable::*;
pub use payments::*;
pub use pcare::*;
pub use personnel::*;
pub use pharmacy::*;
pub use pivot::*;
pub use planning::*;
pub use portal::*;
pub use portal_message::*;
pub use project::*;
pub use quality::*;
pub use radiology::*;
pub use report::*;
pub use rounds::*;
pub use sale::*;
pub use satusehat::*;
pub use shop::*;
pub use sso_provider::*;
pub use stats::*;
pub use stock::*;
pub use store_work::*;
pub use supply::*;
pub use surgery::*;
pub use system::*;
pub use tariff::*;
pub use ticket::*;
