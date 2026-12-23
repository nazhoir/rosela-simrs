// SPDX-License-Identifier: Apache-2.0
//! SATUSEHAT platform (FHIR R4). Base URLs and credentials come from
//! configuration per facility; nothing is hard-coded, because the Ministry
//! of Health publishes them per environment in its own documentation.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    Development,
    Staging,
    Production,
}

/// Connection settings for one facility. Secrets are held by the caller and
/// are never logged; `Debug` hides them.
#[derive(Clone, Serialize, Deserialize)]
pub struct SatusehatConfig {
    pub environment: Environment,
    pub auth_url: String,
    pub base_url: String,
    pub organization_id: String,
    pub client_id: String,
    pub client_secret: String,
}

impl std::fmt::Debug for SatusehatConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SatusehatConfig")
            .field("environment", &self.environment)
            .field("base_url", &self.base_url)
            .field("organization_id", &self.organization_id)
            .field("client_id", &"***")
            .field("client_secret", &"***")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_secrets() {
        let c = SatusehatConfig {
            environment: Environment::Development,
            auth_url: "https://auth.example".into(),
            base_url: "https://fhir.example".into(),
            organization_id: "org".into(),
            client_id: "id-123".into(),
            client_secret: "secret-456".into(),
        };
        let text = format!("{c:?}");
        assert!(!text.contains("id-123") && !text.contains("secret-456"));
    }
}
