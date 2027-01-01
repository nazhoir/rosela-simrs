// SPDX-License-Identifier: AGPL-3.0-or-later
//! The archive of letters, and the car park.

use super::iso_date;
use rosela_domain::office::{
    LetterDirection, LetterSecrecy, LetterStatus, LetterUrgency, ParkingUnit,
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct Letter {
    pub id: Uuid,
    /// In the register of the facility.
    pub number: String,
    pub direction: LetterDirection,
    /// The number on the letter itself.
    pub letter_no: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub letter_on: Date,
    /// When it came in or was sent.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub handled_on: Date,
    pub sender: String,
    pub recipient: String,
    pub subject: String,
    pub classification: Option<String>,
    pub secrecy: LetterSecrecy,
    pub urgency: LetterUrgency,
    pub attachments: Option<String>,
    pub copies_to: Option<String>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub reply_by: Option<Date>,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub replied_on: Option<Date>,
    /// The letter in the archive that answers this one.
    pub reply_id: Option<Uuid>,
    pub room: Option<String>,
    pub cabinet: Option<String>,
    pub shelf: Option<String>,
    pub folder: Option<String>,
    pub status: LetterStatus,
    pub note: Option<String>,
    pub reply_number: Option<String>,
    /// Of the scan; none without one.
    pub media_type: Option<String>,
    pub created_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LetterInput {
    pub direction: LetterDirection,
    /// The number on the letter itself.
    pub letter_no: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub letter_on: Date,
    /// When it came in or was sent.
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub handled_on: Date,
    pub sender: String,
    pub recipient: String,
    pub subject: String,
    #[serde(default)]
    pub classification: Option<String>,
    pub secrecy: LetterSecrecy,
    pub urgency: LetterUrgency,
    #[serde(default)]
    pub attachments: Option<String>,
    #[serde(default)]
    pub copies_to: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub reply_by: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub replied_on: Option<Date>,
    /// The letter in the archive that answers this one.
    #[serde(default)]
    pub reply_id: Option<Uuid>,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(default)]
    pub cabinet: Option<String>,
    #[serde(default)]
    pub shelf: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    pub status: LetterStatus,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LetterQuery {
    pub direction: Option<LetterDirection>,
    /// In numbers, names, subject or classification, over all years.
    pub q: Option<String>,
    /// An answer is owed.
    pub unanswered: Option<bool>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

/// Words used before for how letters are filed and where they are kept.
#[derive(Debug, Serialize, ToSchema)]
pub struct LetterWords {
    pub classification: Vec<String>,
    pub room: Vec<String>,
    pub cabinet: Vec<String>,
    pub shelf: Vec<String>,
    pub folder: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LetterRemoval {
    pub reason: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct LetterScan {
    /// A PDF or a picture in Base64.
    pub content: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ParkingRate {
    pub id: Uuid,
    pub name: String,
    pub unit: ParkingUnit,
    /// For each hour or day that began.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ParkingRateInput {
    pub name: String,
    pub unit: ParkingUnit,
    /// For each hour or day that began.
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ParkingCard {
    pub id: Uuid,
    pub number: String,
    pub barcode: String,
    pub is_active: bool,
    pub in_use: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ParkingCardInput {
    pub number: String,
    /// The number, unless the card says something else.
    #[serde(default)]
    pub barcode: Option<String>,
    #[serde(default = "crate::dto::yes")]
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ParkingStay {
    pub id: Uuid,
    pub number: String,
    pub card_number: Option<String>,
    pub plate: String,
    pub rate: String,
    pub unit: ParkingUnit,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub entered_at: OffsetDateTime,
    pub entered_by_name: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub left_at: Option<OffsetDateTime>,
    pub left_by_name: Option<String>,
    /// Hours or days that count, up to now for a vehicle inside.
    pub units: i64,
    #[schema(value_type = String, example = "150000.00")]
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ParkingEntry {
    pub plate: String,
    pub rate_id: Uuid,
    /// Number or barcode of the card handed out.
    #[serde(default)]
    pub card: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParkingQuery {
    /// Vehicles that are still there; the period is then left out.
    pub inside: Option<bool>,
    /// Ticket, card, barcode or plate.
    pub code: Option<String>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}
