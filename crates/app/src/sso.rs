// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenID Connect sign-in (authorization code flow with PKCE).
//!
//! Accounts are never created or matched by e-mail here: a user first links
//! their provider account while signed in, and later sign-ins find the
//! account by the provider's issuer and subject. The provider's discovery
//! document is cached for an hour.

use crate::config::OidcConfig;
use openidconnect::core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;

const METADATA_TTL: Duration = Duration::from_secs(3600);

#[derive(Debug, thiserror::Error)]
pub enum SsoError {
    #[error("single sign-on is not configured correctly: {0}")]
    Config(String),
    #[error("the identity provider could not be reached: {0}")]
    Provider(String),
    #[error("the identity provider's answer was refused: {0}")]
    Rejected(String),
}

/// What the browser must keep until the callback (stored server-side).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pending {
    pub state: String,
    pub nonce: String,
    pub pkce_verifier: String,
}

/// The provider account that signed in.
#[derive(Debug, Clone)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    pub email: Option<String>,
    pub name: Option<String>,
}

#[derive(Clone)]
pub struct SsoService {
    config: OidcConfig,
    issuer: IssuerUrl,
    redirect: RedirectUrl,
    client_id: ClientId,
    http: openidconnect::reqwest::Client,
    metadata: Arc<RwLock<Option<(Instant, CoreProviderMetadata)>>>,
}

impl SsoService {
    /// Returns None when no issuer is configured.
    pub fn new(config: &OidcConfig) -> Result<Option<Self>, SsoError> {
        let Some(issuer) = config.issuer.as_deref().filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        let need = |v: &Option<String>, name: &str| {
            v.clone()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| SsoError::Config(format!("{name} is required")))
        };
        let client_id = need(&config.client_id, "ROSELA__OIDC__CLIENT_ID")?;
        let redirect = need(&config.redirect_url, "ROSELA__OIDC__REDIRECT_URL")?;
        let http = openidconnect::reqwest::ClientBuilder::new()
            // Following redirects here would allow server-side request forgery.
            .redirect(openidconnect::reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| SsoError::Config(e.to_string()))?;
        Ok(Some(Self {
            config: config.clone(),
            issuer: IssuerUrl::new(issuer.to_owned())
                .map_err(|e| SsoError::Config(e.to_string()))?,
            redirect: RedirectUrl::new(redirect).map_err(|e| SsoError::Config(e.to_string()))?,
            client_id: ClientId::new(client_id),
            http,
            metadata: Arc::default(),
        }))
    }

    pub fn label(&self) -> &str {
        &self.config.label
    }

    pub fn require_local_mfa(&self) -> bool {
        self.config.require_local_mfa
    }

    pub fn app_url(&self) -> &str {
        &self.config.app_url
    }

    async fn metadata(&self) -> Result<CoreProviderMetadata, SsoError> {
        if let Some((at, m)) = self.metadata.read().await.as_ref()
            && at.elapsed() < METADATA_TTL
        {
            return Ok(m.clone());
        }
        let m = CoreProviderMetadata::discover_async(self.issuer.clone(), &self.http)
            .await
            .map_err(|e| SsoError::Provider(e.to_string()))?;
        *self.metadata.write().await = Some((Instant::now(), m.clone()));
        Ok(m)
    }

    async fn client(
        &self,
    ) -> Result<
        CoreClient<
            openidconnect::EndpointSet,
            openidconnect::EndpointNotSet,
            openidconnect::EndpointNotSet,
            openidconnect::EndpointNotSet,
            openidconnect::EndpointMaybeSet,
            openidconnect::EndpointMaybeSet,
        >,
        SsoError,
    > {
        let metadata = self.metadata().await?;
        Ok(CoreClient::from_provider_metadata(
            metadata,
            self.client_id.clone(),
            self.config.client_secret.clone().map(ClientSecret::new),
        )
        .set_redirect_uri(self.redirect.clone()))
    }

    /// The provider URL to send the browser to, and what to keep for the
    /// callback.
    pub async fn start(&self) -> Result<(String, Pending), SsoError> {
        let client = self.client().await?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, state, nonce) = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("email".into()))
            .add_scope(Scope::new("profile".into()))
            .set_pkce_challenge(challenge)
            .url();
        Ok((
            url.to_string(),
            Pending {
                state: state.secret().clone(),
                nonce: nonce.secret().clone(),
                pkce_verifier: verifier.secret().clone(),
            },
        ))
    }

    /// Exchanges the code and verifies the ID token (signature, issuer,
    /// audience, expiry and nonce).
    pub async fn finish(&self, code: &str, pending: &Pending) -> Result<Identity, SsoError> {
        let client = self.client().await?;
        let token = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .map_err(|e| SsoError::Config(e.to_string()))?
            .set_pkce_verifier(PkceCodeVerifier::new(pending.pkce_verifier.clone()))
            .request_async(&self.http)
            .await
            .map_err(|e| SsoError::Rejected(e.to_string()))?;
        let id_token = token
            .id_token()
            .ok_or_else(|| SsoError::Rejected("no ID token".into()))?;
        let claims = id_token
            .claims(
                &client.id_token_verifier(),
                &Nonce::new(pending.nonce.clone()),
            )
            .map_err(|e| SsoError::Rejected(e.to_string()))?;
        // Only an address the provider has verified is shown and kept.
        let email = claims
            .email()
            .filter(|_| claims.email_verified() == Some(true))
            .map(|e| e.as_str().to_owned());
        let name = claims
            .name()
            .and_then(|n| n.get(None))
            .map(|n| n.as_str().to_owned());
        Ok(Identity {
            issuer: claims.issuer().as_str().to_owned(),
            subject: claims.subject().as_str().to_owned(),
            email,
            name,
        })
    }
}
