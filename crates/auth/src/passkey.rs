// SPDX-License-Identifier: AGPL-3.0-or-later
//! Passkeys (WebAuthn) as the main second factor, on top of `webauthn-rs`.
//!
//! A ceremony has two requests: `start_*` returns options for the browser's
//! `navigator.credentials` call and a state to keep on the server, and
//! `finish_*` checks the browser's answer against that state. Everything
//! crossing this module's boundary is JSON, so the layers above never depend
//! on WebAuthn types. A stored passkey is the JSON of `webauthn_rs::Passkey`
//! (public key, credential ID and signature counter; nothing secret).

use serde_json::Value;
use url::Url;
use uuid::Uuid;
use webauthn_rs::prelude::{
    Passkey, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Webauthn, WebauthnBuilder,
};

#[derive(Debug, thiserror::Error)]
pub enum PasskeyError {
    #[error("invalid passkey configuration: {0}")]
    Config(String),
    /// The browser's answer did not match the ceremony, or was malformed.
    #[error("passkey verification failed: {0}")]
    Rejected(String),
    #[error("stored passkey data is unreadable: {0}")]
    Stored(String),
}

/// Relying party settings: the site's domain and the exact origins the
/// browser may report.
#[derive(Debug, Clone)]
pub struct RelyingParty {
    /// The domain only, for example `simrs.rs.example` (or `localhost`).
    pub id: String,
    pub name: String,
    /// For example `https://simrs.rs.example`.
    pub origin: String,
    /// More origins on the same domain, such as the kiosk on another port.
    pub extra_origins: Vec<String>,
}

#[derive(Clone)]
pub struct PasskeyService {
    webauthn: std::sync::Arc<Webauthn>,
}

/// A started ceremony: options for the client, state for the server.
pub struct Ceremony {
    pub options: Value,
    pub state: String,
}

/// A verified passkey sign-in.
pub struct Verified {
    pub credential_id: Vec<u8>,
    /// The stored passkey with its new signature counter, when it changed.
    pub updated: Option<Value>,
}

fn rejected(e: impl std::fmt::Display) -> PasskeyError {
    PasskeyError::Rejected(e.to_string())
}

fn stored(e: impl std::fmt::Display) -> PasskeyError {
    PasskeyError::Stored(e.to_string())
}

impl PasskeyService {
    pub fn new(rp: &RelyingParty) -> Result<Self, PasskeyError> {
        let origin = Url::parse(&rp.origin).map_err(|e| PasskeyError::Config(e.to_string()))?;
        let mut builder = WebauthnBuilder::new(&rp.id, &origin)
            .map_err(|e| PasskeyError::Config(e.to_string()))?
            .rp_name(&rp.name);
        for extra in &rp.extra_origins {
            let url = Url::parse(extra).map_err(|e| PasskeyError::Config(e.to_string()))?;
            builder = builder.append_allowed_origin(&url);
        }
        let webauthn = builder
            .build()
            .map_err(|e| PasskeyError::Config(e.to_string()))?;
        Ok(Self {
            webauthn: std::sync::Arc::new(webauthn),
        })
    }

    /// Starts adding a passkey. `existing` are the user's stored passkeys,
    /// so the same authenticator is not registered twice.
    pub fn start_registration(
        &self,
        user_id: Uuid,
        username: &str,
        display_name: &str,
        existing: &[Value],
    ) -> Result<Ceremony, PasskeyError> {
        let exclude: Vec<_> = existing
            .iter()
            .map(|v| parse_passkey(v).map(|p| p.cred_id().clone()))
            .collect::<Result<_, _>>()?;
        let (options, state) = self
            .webauthn
            .start_passkey_registration(user_id, username, display_name, Some(exclude))
            .map_err(rejected)?;
        Ok(Ceremony {
            options: serde_json::to_value(options).map_err(stored)?,
            state: serde_json::to_string(&state).map_err(stored)?,
        })
    }

    /// Checks the browser's new credential. Returns the passkey to store and
    /// its credential ID.
    pub fn finish_registration(
        &self,
        credential: &Value,
        state: &str,
    ) -> Result<(Vec<u8>, Value), PasskeyError> {
        let credential: RegisterPublicKeyCredential =
            serde_json::from_value(credential.clone()).map_err(rejected)?;
        let state: PasskeyRegistration = serde_json::from_str(state).map_err(stored)?;
        let passkey = self
            .webauthn
            .finish_passkey_registration(&credential, &state)
            .map_err(rejected)?;
        Ok((
            passkey.cred_id().as_ref().to_vec(),
            serde_json::to_value(&passkey).map_err(stored)?,
        ))
    }

    /// Starts a passkey sign-in limited to the user's own passkeys.
    pub fn start_authentication(&self, passkeys: &[Value]) -> Result<Ceremony, PasskeyError> {
        let keys: Vec<Passkey> = passkeys
            .iter()
            .map(parse_passkey)
            .collect::<Result<_, _>>()?;
        let (options, state) = self
            .webauthn
            .start_passkey_authentication(&keys)
            .map_err(rejected)?;
        Ok(Ceremony {
            options: serde_json::to_value(options).map_err(stored)?,
            state: serde_json::to_string(&state).map_err(stored)?,
        })
    }

    /// Checks the browser's signature. `stored_passkey` must be the passkey
    /// whose credential ID the answer names (see `credential_id_of`).
    pub fn finish_authentication(
        &self,
        credential: &Value,
        state: &str,
        stored_passkey: &Value,
    ) -> Result<Verified, PasskeyError> {
        let credential: PublicKeyCredential =
            serde_json::from_value(credential.clone()).map_err(rejected)?;
        let state: PasskeyAuthentication = serde_json::from_str(state).map_err(stored)?;
        let result = self
            .webauthn
            .finish_passkey_authentication(&credential, &state)
            .map_err(rejected)?;
        let mut passkey = parse_passkey(stored_passkey)?;
        if passkey.cred_id() != result.cred_id() {
            return Err(PasskeyError::Rejected("credential does not match".into()));
        }
        let updated = match passkey.update_credential(&result) {
            Some(true) => Some(serde_json::to_value(&passkey).map_err(stored)?),
            _ => None,
        };
        Ok(Verified {
            credential_id: result.cred_id().as_ref().to_vec(),
            updated,
        })
    }
}

/// The credential ID that a browser's sign-in answer names, to look up the
/// stored passkey before verifying it.
pub fn credential_id_of(credential: &Value) -> Result<Vec<u8>, PasskeyError> {
    let credential: PublicKeyCredential =
        serde_json::from_value(credential.clone()).map_err(rejected)?;
    Ok(credential.raw_id.as_ref().to_vec())
}

fn parse_passkey(value: &Value) -> Result<Passkey, PasskeyError> {
    serde_json::from_value(value.clone()).map_err(stored)
}
