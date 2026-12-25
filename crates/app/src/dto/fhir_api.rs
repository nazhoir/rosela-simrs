// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of the FHIR API's administration: the outside parties a facility
//! lets read its records, and the OAuth 2.0 token exchange they use.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct FhirClient {
    pub id: Uuid,
    pub client_id: String,
    pub name: String,
    pub purpose: String,
    /// The FHIR resource types the party may read.
    pub resource_types: Vec<String>,
    /// Whether Patient carries the patient's telephone and address.
    pub include_contact: bool,
    pub is_active: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FhirClientInput {
    pub client_id: String,
    pub name: String,
    pub purpose: String,
    pub resource_types: Vec<String>,
    #[serde(default)]
    pub include_contact: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FhirClientUpdate {
    pub name: String,
    pub purpose: String,
    pub resource_types: Vec<String>,
    #[serde(default)]
    pub include_contact: bool,
    pub is_active: bool,
}

/// A client with its secret, which is shown only in this answer.
#[derive(Debug, Serialize, ToSchema)]
pub struct FhirClientSecret {
    pub client: FhirClient,
    pub client_secret: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct FhirTokenRequest {
    pub grant_type: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub scope: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FhirTokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    /// What the token may read, as SMART system scopes.
    pub scope: String,
}
