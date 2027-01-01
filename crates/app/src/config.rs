// SPDX-License-Identifier: AGPL-3.0-or-later
//! Configuration from `rosela.toml` (optional) and `ROSELA__*` environment
//! variables, for example `ROSELA__DATABASE__URL`. Secrets come from the
//! environment or a secret file, never from the repository.

use figment::Figment;
use figment::providers::{Env, Format, Serialized, Toml};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub security: SecurityConfig,
    pub session: SessionConfig,
    /// Passkeys. Off until `rp_id` and `origin` are set.
    pub passkey: PasskeyConfig,
    /// Single sign-on with OpenID Connect. Off until `issuer` is set.
    pub oidc: OidcConfig,
    /// Where the opt-in registry messages go.
    #[serde(default)]
    pub telemetry: TelemetryConfig,
    /// Rosela as an OpenID Connect provider for the hospital's other
    /// applications. Off until `issuer` is set.
    #[serde(default)]
    pub sso_provider: SsoProviderConfig,
    #[serde(default)]
    pub fhir: FhirConfig,
    #[serde(default)]
    pub update: UpdateConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateConfig {
    /// Socket of the update agent (`rosela-updater`). Without one, or while
    /// nothing answers there, the server cannot be updated from the app.
    pub socket: Option<String>,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            socket: Some(rosela_release::agent::SOCKET.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FhirConfig {
    /// Public base of the FHIR API, without a trailing slash, for example
    /// `https://simrs.rs.example/fhir/r4`. The API is off while it is empty.
    pub base_url: Option<String>,
    /// Lifetime of access tokens.
    pub token_minutes: i64,
    /// Requests each client may make per minute.
    pub requests_per_minute: u64,
}

impl Default for FhirConfig {
    fn default() -> Self {
        Self {
            base_url: None,
            token_minutes: 15,
            requests_per_minute: 300,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SsoProviderConfig {
    /// The address staff open Rosela at, without a trailing slash, for
    /// example `https://simrs.rs.example`. Discovery is served at
    /// `<issuer>/.well-known/openid-configuration`.
    pub issuer: Option<String>,
    /// Lifetime of access tokens and ID tokens.
    pub token_minutes: i64,
    /// The web app's sign-in page, where the browser goes when no one is
    /// signed in; it comes back to the authorization request afterwards.
    pub login_path: String,
}

impl Default for SsoProviderConfig {
    fn default() -> Self {
        Self {
            issuer: None,
            token_minutes: 60,
            login_path: "/login".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryConfig {
    /// Base URL of the Rosela registry, for example `https://registry.example`.
    /// Nothing is sent while it is empty, whatever the facilities chose.
    pub registry_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OidcConfig {
    /// Issuer URL of the identity provider, for example
    /// `https://accounts.google.com` or a Keycloak realm.
    pub issuer: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    /// This API's callback, registered at the provider:
    /// `https://<domain>/api/v1/auth/oidc/callback`.
    pub redirect_url: Option<String>,
    /// Name of the provider on the sign-in button, for example "Google Workspace".
    pub label: String,
    /// Ask for the account's own passkey or code after the provider sign-in.
    pub require_local_mfa: bool,
    /// Where the browser goes after the callback (the web app).
    pub app_url: String,
}

impl Default for OidcConfig {
    fn default() -> Self {
        Self {
            issuer: None,
            client_id: None,
            client_secret: None,
            redirect_url: None,
            label: "SSO".into(),
            require_local_mfa: true,
            app_url: "/".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PasskeyConfig {
    /// The domain users open, for example `simrs.rs.example` or `localhost`.
    pub rp_id: Option<String>,
    /// The exact origin, for example `https://simrs.rs.example`.
    pub origin: Option<String>,
    /// More origins on the same domain (kiosk on another port).
    pub extra_origins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub bind: String,
    /// Trust `X-Forwarded-For` from the reverse proxy (Caddy). Only enable
    /// when the API is not reachable except through that proxy.
    pub trust_proxy_headers: bool,
    /// Browser origins allowed to call the API with credentials (web and
    /// kiosk on another origin, Tauri). Same-origin needs no entry.
    pub allowed_origins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    /// What the API and worker connect with: the runtime login role, which
    /// can read and write data but not change the schema.
    pub url: String,
    pub max_connections: u32,
    /// What `migrate` connects with: the schema owner. Falls back to `url`.
    pub migration_url: Option<String>,
    /// Login role that `migrate` creates or updates for `url`, as a member
    /// of `rosela_runtime`. Leave empty to manage the role yourself.
    pub runtime_role: Option<String>,
    /// Password for `runtime_role`, at least 16 characters.
    pub runtime_password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedisConfig {
    pub url: String,
    /// Key prefix, so several installations or tests can share one Redis.
    pub key_prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    /// Base64 of 32 random bytes; encrypts secrets stored in the database.
    /// Generate with `roselactl gen-key`.
    pub data_key: String,
    /// Mark cookies `Secure` and use the `__Host-` prefix. Only turn off
    /// for local development over plain HTTP.
    pub cookie_secure: bool,
    /// Token required by the first-run setup wizard. When empty, a random
    /// one is generated and written to the log at start-up.
    pub setup_token: Option<String>,
    pub argon2_memory_kib: u32,
    pub argon2_iterations: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Browser sessions end after this much inactivity...
    pub idle_minutes: u64,
    /// ...and at the latest this long after sign-in.
    pub absolute_minutes: u64,
    /// Lifetime of a native client's access token.
    pub native_access_minutes: u64,
    /// A native session ends when it is not refreshed for this long...
    pub native_idle_days: u64,
    /// ...and at the latest this long after sign-in.
    pub native_absolute_days: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                bind: "0.0.0.0:8080".into(),
                trust_proxy_headers: false,
                allowed_origins: Vec::new(),
            },
            database: DatabaseConfig {
                url: "postgres://rosela:rosela@localhost:5432/rosela".into(),
                max_connections: 20,
                migration_url: None,
                runtime_role: None,
                runtime_password: None,
            },
            redis: RedisConfig {
                url: "redis://localhost:6379".into(),
                key_prefix: "rosela:".into(),
            },
            security: SecurityConfig {
                data_key: String::new(),
                cookie_secure: true,
                setup_token: None,
                argon2_memory_kib: 64 * 1024,
                argon2_iterations: 3,
            },
            session: SessionConfig {
                idle_minutes: 8 * 60,
                absolute_minutes: 12 * 60,
                native_access_minutes: 15,
                native_idle_days: 14,
                native_absolute_days: 30,
            },
            passkey: PasskeyConfig::default(),
            oidc: OidcConfig::default(),
            telemetry: TelemetryConfig::default(),
            sso_provider: SsoProviderConfig::default(),
            fhir: FhirConfig::default(),
            update: UpdateConfig::default(),
        }
    }
}

impl Config {
    /// Loads defaults, then `ROSELA_CONFIG` (or `rosela.toml`), then env.
    pub fn load() -> Result<Self, Box<figment::Error>> {
        let file = std::env::var("ROSELA_CONFIG").unwrap_or_else(|_| "rosela.toml".into());
        Figment::from(Serialized::defaults(Config::default()))
            .merge(Toml::file(file))
            .merge(Env::prefixed("ROSELA__").split("__"))
            .extract()
            .map_err(Box::new)
    }

    /// Name of the session cookie.
    pub fn cookie_name(&self) -> &'static str {
        if self.security.cookie_secure {
            "__Host-rosela_session"
        } else {
            "rosela_session"
        }
    }
}

impl Config {
    /// Name of the long-lived cookie that identifies a browser (for the
    /// new-device notice). It holds a random ID, nothing about the user.
    pub fn device_cookie_name(&self) -> &'static str {
        if self.security.cookie_secure {
            "__Host-rosela_device"
        } else {
            "rosela_device"
        }
    }
}

/// True when the kill switch `ROSELA_TELEMETRY=off` is set.
pub fn telemetry_kill_switch() -> bool {
    rosela_telemetry::kill_switch_active(
        std::env::var(rosela_telemetry::KILL_SWITCH_ENV)
            .ok()
            .as_deref(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    // figment::Jail's closure must return figment::Error, which is large.
    #[allow(clippy::result_large_err)]
    fn allowed_origins_parse_from_a_list_in_the_environment() {
        figment::Jail::expect_with(|jail| {
            jail.set_env(
                "ROSELA__SERVER__ALLOWED_ORIGINS",
                "[tauri://localhost, http://tauri.localhost]",
            );
            let config = Config::load().expect("config");
            assert_eq!(
                config.server.allowed_origins,
                ["tauri://localhost", "http://tauri.localhost"]
            );
            Ok(())
        });
    }
}
