// SPDX-License-Identifier: AGPL-3.0-or-later
//! Announcements and conversations of the patient portal.

use super::iso_date;
use rosela_domain::portal::ConversationKind;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// What the facility tells patients.
#[derive(Debug, Serialize, ToSchema)]
pub struct Announcement {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    #[serde(with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
    pub updated_by_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AnnouncementInput {
    pub title: String,
    pub body: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    #[serde(default, with = "iso_date::option")]
    #[schema(value_type = Option<String>, format = Date)]
    pub ends_on: Option<Date>,
}

/// An announcement as patients see it.
#[derive(Debug, Serialize, ToSchema)]
pub struct PortalAnnouncement {
    pub id: Uuid,
    pub title: String,
    pub body: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub starts_on: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PortalMessage {
    pub id: Uuid,
    pub from_patient: bool,
    pub author_name: String,
    pub body: String,
    #[serde(with = "time::serde::rfc3339")]
    pub sent_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub read_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Conversation {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub kind: ConversationKind,
    pub subject: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_at: OffsetDateTime,
    /// The patient waits for an answer.
    pub waiting: bool,
    pub closed: bool,
    /// Messages of the other side that were not opened yet.
    pub unread: i64,
    /// Empty in the list for the staff.
    pub messages: Vec<PortalMessage>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConversationQuery {
    #[serde(default)]
    /// Closed conversations too.
    pub all: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewConversation {
    pub kind: ConversationKind,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MessageInput {
    pub body: String,
}
