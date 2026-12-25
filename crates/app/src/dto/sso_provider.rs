// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes of Rosela as an OpenID Connect provider: registered
//! applications and the protocol's requests and answers.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct SsoClient {
    pub id: Uuid,
    pub client_id: String,
    pub name: String,
    /// True when the application authenticates with a secret.
    pub confidential: bool,
    pub redirect_uris: Vec<String>,
    pub is_active: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SsoClientInput {
    /// Lower-case letters, digits and dashes, 3 to 63 characters.
    pub client_id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
    /// A server-side application gets a secret; a native or single-page
    /// one does not and must use PKCE.
    pub confidential: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SsoClientUpdate {
    pub name: String,
    pub redirect_uris: Vec<String>,
    pub is_active: bool,
}

/// A client with its secret, shown only when it is made.
#[derive(Debug, Serialize, ToSchema)]
pub struct SsoClientSecret {
    pub client: SsoClient,
    pub client_secret: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuthorizeQuery {
    pub response_type: Option<String>,
    pub client_id: Option<String>,
    pub redirect_uri: Option<String>,
    pub scope: Option<String>,
    pub state: Option<String>,
    pub nonce: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    /// `none` asks for no sign-in page: an error comes back instead.
    pub prompt: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TokenRequest {
    pub grant_type: String,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub code_verifier: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub id_token: String,
    pub scope: String,
}

/// An error of the token endpoint, as OAuth 2.0 defines it.
#[derive(Debug, Serialize, ToSchema)]
pub struct TokenError {
    pub error: String,
    pub error_description: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UserInfo {
    pub sub: String,
    pub name: Option<String>,
    pub preferred_username: Option<String>,
}
