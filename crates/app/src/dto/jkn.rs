// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the Mobile JKN online queue: its settings in Rosela, and the
//! requests Mobile JKN sends (field names as BPJS defines them).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct AntreanSettings {
    /// False until the VClaim settings are saved.
    pub available: bool,
    pub enabled: bool,
    pub antrean_url: Option<String>,
    pub has_user_key: bool,
    /// The user name Mobile JKN signs in with.
    pub ws_username: Option<String>,
    pub has_ws_password: bool,
    /// The path under which Mobile JKN calls this facility; BPJS needs the
    /// full address (this server's public address and this path).
    pub ws_path: String,
}

/// The user key and the password are kept when left empty.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AntreanSettingsInput {
    pub enabled: bool,
    #[serde(default)]
    pub antrean_url: Option<String>,
    #[serde(default)]
    pub user_key: Option<String>,
    #[serde(default)]
    pub ws_username: Option<String>,
    #[serde(default)]
    pub ws_password: Option<String>,
}

/// `statusantrean`: the queue of a doctor on a day.
#[derive(Debug, Deserialize)]
pub struct JknStatusRequest {
    pub kodepoli: String,
    pub kodedokter: serde_json::Value,
    pub tanggalperiksa: String,
    pub jampraktek: String,
}

/// `ambilantrean`: a patient takes a queue number.
#[derive(Debug, Deserialize)]
pub struct JknBookRequest {
    pub nomorkartu: String,
    pub nik: String,
    #[serde(default)]
    pub nohp: Option<String>,
    pub kodepoli: String,
    #[serde(default)]
    pub norm: Option<String>,
    pub tanggalperiksa: String,
    pub kodedokter: serde_json::Value,
    pub jampraktek: String,
    pub jeniskunjungan: serde_json::Value,
    #[serde(default)]
    pub nomorreferensi: Option<String>,
}

/// `sisaantrean`, `batalantrean` and `checkin` name a booking.
#[derive(Debug, Deserialize)]
pub struct JknBookingRequest {
    pub kodebooking: String,
    #[serde(default)]
    pub keterangan: Option<String>,
    /// Check-in time, milliseconds since the epoch.
    #[serde(default)]
    pub waktu: Option<serde_json::Value>,
}
