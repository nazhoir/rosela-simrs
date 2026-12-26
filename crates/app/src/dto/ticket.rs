// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes for the queue numbers of service units (cashier, pharmacy,
//! laboratory).

use super::iso_date;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TicketStatus {
    Waiting,
    Called,
    Served,
    /// Called but nobody came; can be called again.
    Skipped,
}

impl TicketStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TicketStatus::Waiting => "waiting",
            TicketStatus::Called => "called",
            TicketStatus::Served => "served",
            TicketStatus::Skipped => "skipped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "waiting" => Some(TicketStatus::Waiting),
            "called" => Some(TicketStatus::Called),
            "served" => Some(TicketStatus::Served),
            "skipped" => Some(TicketStatus::Skipped),
            _ => None,
        }
    }
}

/// A queue number of a service unit, as staff see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ServiceTicket {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub unit_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub ticket_date: Date,
    pub number: i32,
    /// K-007 for the cashier's seventh number of the day.
    pub queue_code: String,
    pub status: TicketStatus,
    /// The counter it was called to, for example "2" (Loket 2).
    pub counter: Option<String>,
    pub call_count: i32,
    /// `kiosk` or `staff`.
    pub source: String,
    pub visit_id: Option<Uuid>,
    /// The visit's patient, when the ticket belongs to a visit.
    pub patient_name: Option<String>,
    pub mrn: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub issued_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub called_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub served_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewServiceTicket {
    pub unit_id: Uuid,
    /// The visit the patient came for, when known.
    #[serde(default)]
    pub visit_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TicketCallNext {
    pub unit_id: Uuid,
    /// The counter calling, for example "2"; said and shown with the call.
    #[serde(default)]
    pub counter: Option<String>,
}

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct TicketCall {
    /// The counter calling; left out keeps the one of the last call.
    #[serde(default)]
    pub counter: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TicketQuery {
    pub unit_id: Uuid,
}

/// What a kiosk offers on its start screen.
#[derive(Debug, Serialize, ToSchema)]
pub struct KioskMenu {
    /// Whether it registers returning patients at polyclinics.
    pub outpatient: bool,
    /// Service units it gives queue numbers for.
    pub ticket_units: Vec<KioskTicketUnit>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KioskTicketUnit {
    pub unit_id: Uuid,
    pub unit_name: String,
    /// Numbers waiting now.
    pub waiting: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct KioskTicketRequest {
    pub unit_id: Uuid,
}

/// The number printed at a kiosk; nothing about the patient.
#[derive(Debug, Serialize, ToSchema)]
pub struct KioskServiceTicket {
    pub queue_code: String,
    pub unit_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub ticket_date: Date,
    /// Numbers ahead at the time of printing.
    pub ahead: i64,
}
