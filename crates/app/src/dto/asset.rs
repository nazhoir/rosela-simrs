// SPDX-License-Identifier: AGPL-3.0-or-later
//! Equipment, furniture and buildings, and the work done on them.

use super::iso_date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// What sort of thing it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Medical,
    /// Instruments that are sterilized together.
    InstrumentSet,
    Office,
    Computer,
    Furniture,
    Vehicle,
    Building,
    Other,
}

impl AssetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Medical => "medical",
            Self::InstrumentSet => "instrument_set",
            Self::Office => "office",
            Self::Computer => "computer",
            Self::Furniture => "furniture",
            Self::Vehicle => "vehicle",
            Self::Building => "building",
            Self::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "medical" => Self::Medical,
            "instrument_set" => Self::InstrumentSet,
            "office" => Self::Office,
            "computer" => Self::Computer,
            "furniture" => Self::Furniture,
            "vehicle" => Self::Vehicle,
            "building" => Self::Building,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// How the facility got it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetSource {
    Purchase,
    Grant,
    Other,
}

impl AssetSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Purchase => "purchase",
            Self::Grant => "grant",
            Self::Other => "other",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "purchase" => Self::Purchase,
            "grant" => Self::Grant,
            "other" => Self::Other,
            _ => return None,
        })
    }
}

/// Its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetCondition {
    Good,
    /// Damaged, but still usable.
    MinorDamage,
    Broken,
}

impl AssetCondition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::MinorDamage => "minor_damage",
            Self::Broken => "broken",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "good" => Self::Good,
            "minor_damage" => Self::MinorDamage,
            "broken" => Self::Broken,
            _ => return None,
        })
    }
}

/// Whether it is in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetStatus {
    InUse,
    Stored,
    Lent,
    Retired,
}

impl AssetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InUse => "in_use",
            Self::Stored => "stored",
            Self::Lent => "lent",
            Self::Retired => "retired",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "in_use" => Self::InUse,
            "stored" => Self::Stored,
            "lent" => Self::Lent,
            "retired" => Self::Retired,
            _ => return None,
        })
    }
}

/// What happened to its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetMovementKind {
    Move,
    Lend,
    /// Back from who borrowed it.
    Return,
    /// Sold, given away or thrown out.
    Retire,
}

impl AssetMovementKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Lend => "lend",
            Self::Return => "return",
            Self::Retire => "retire",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "move" => Self::Move,
            "lend" => Self::Lend,
            "return" => Self::Return,
            "retire" => Self::Retire,
            _ => return None,
        })
    }
}

/// Work on a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetWorkKind {
    Repair,
    Maintenance,
    Calibration,
    /// Of an instrument set, by the CSSD.
    Sterilization,
}

impl AssetWorkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Repair => "repair",
            Self::Maintenance => "maintenance",
            Self::Calibration => "calibration",
            Self::Sterilization => "sterilization",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "repair" => Self::Repair,
            "maintenance" => Self::Maintenance,
            "calibration" => Self::Calibration,
            "sterilization" => Self::Sterilization,
            _ => return None,
        })
    }
}

/// Where the work stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssetWorkStatus {
    Requested,
    InProgress,
    Done,
    /// Cannot be repaired.
    NotPossible,
    Cancelled,
}

impl AssetWorkStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Requested => "requested",
            Self::InProgress => "in_progress",
            Self::Done => "done",
            Self::NotPossible => "not_possible",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "requested" => Self::Requested,
            "in_progress" => Self::InProgress,
            "done" => Self::Done,
            "not_possible" => Self::NotPossible,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// The body to add or change a piece.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetInput {
    /// The number on its label.
    pub number: String,
    pub name: String,
    pub kind: AssetKind,
    /// The facility's own grouping.
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub maker: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub serial_no: Option<String>,
    pub source: AssetSource,
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub acquired_on: Option<Date>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub warranty_until: Option<Date>,
    /// Months between two rounds of maintenance.
    #[serde(default)]
    pub maintenance_months: Option<i16>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub maintenance_due: Option<Date>,
    #[serde(default)]
    pub calibration_months: Option<i16>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub calibration_due: Option<Date>,
    /// Days a set stays sterile, for instrument sets.
    #[serde(default)]
    pub sterile_days: Option<i16>,
    pub condition: AssetCondition,
    /// Where it is. Moving it later is a movement.
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub place: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Asset {
    pub id: Uuid,
    pub number: String,
    pub name: String,
    pub kind: AssetKind,
    /// The facility's own grouping.
    pub category: Option<String>,
    pub brand: Option<String>,
    pub maker: Option<String>,
    pub model: Option<String>,
    pub serial_no: Option<String>,
    pub source: AssetSource,
    pub supplier_id: Option<Uuid>,
    pub supplier_name: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub acquired_on: Option<Date>,
    #[schema(value_type = Option<String>)]
    pub price: Option<Decimal>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub warranty_until: Option<Date>,
    /// Months between two rounds of maintenance.
    pub maintenance_months: Option<i16>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub maintenance_due: Option<Date>,
    pub calibration_months: Option<i16>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub calibration_due: Option<Date>,
    /// Days a set stays sterile, for instrument sets.
    pub sterile_days: Option<i16>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub sterile_until: Option<Date>,
    pub status: AssetStatus,
    pub condition: AssetCondition,
    /// Where it is. Moving it later is a movement.
    pub unit_id: Option<Uuid>,
    pub unit_name: Option<String>,
    pub place: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetMovementInput {
    pub kind: AssetMovementKind,
    /// The new unit for a move, or where it is put back.
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub place: Option<String>,
    /// Needed when it is lent.
    #[serde(default)]
    pub borrower: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_back: Option<Date>,
    /// Needed when it is retired.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetMovement {
    pub kind: AssetMovementKind,
    pub unit_name: Option<String>,
    pub place: Option<String>,
    pub borrower: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub due_back: Option<Date>,
    pub note: Option<String>,
    pub recorded_by: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetDetail {
    #[serde(flatten)]
    pub asset: Asset,
    pub movements: Vec<AssetMovement>,
    pub work: Vec<AssetWork>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetWorkInput {
    pub kind: AssetWorkKind,
    /// The piece, or `subject` for work without one.
    #[serde(default)]
    pub asset_id: Option<Uuid>,
    /// What needs work when it is not registered, such as a leaking roof.
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    #[serde(default)]
    pub urgent: bool,
    pub description: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AssetWork {
    pub id: Uuid,
    pub number: String,
    pub kind: AssetWorkKind,
    pub asset_id: Option<Uuid>,
    pub asset_number: Option<String>,
    /// The name of the piece, or what was named instead.
    pub subject: String,
    pub unit_name: Option<String>,
    pub urgent: bool,
    pub description: String,
    pub status: AssetWorkStatus,
    pub requested_by_name: String,
    #[serde(with = "time::serde::rfc3339")]
    pub requested_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub finished_at: Option<OffsetDateTime>,
    pub outside: Option<bool>,
    pub done_by: Option<String>,
    #[schema(value_type = Option<String>)]
    pub cost: Option<Decimal>,
    pub result: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AssetWorkQuery {
    pub kind: Option<AssetWorkKind>,
    pub status: Option<AssetWorkStatus>,
}

/// The next step of work. Finishing it needs who did it and the result.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AssetWorkUpdate {
    pub status: AssetWorkStatus,
    #[serde(default)]
    pub outside: bool,
    #[serde(default)]
    pub done_by: Option<String>,
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub cost: Option<Decimal>,
    #[serde(default)]
    pub result: Option<String>,
    /// The state of the piece after the work.
    #[serde(default)]
    pub condition: Option<AssetCondition>,
}
