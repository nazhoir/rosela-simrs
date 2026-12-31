// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::config::Config;
use crate::ratelimit::RateLimiter;
use crate::sessions::SessionStore;
use anyhow::Context;
use rosela_auth::crypto::DataCipher;
use rosela_auth::passkey::{PasskeyService, RelyingParty};
use rosela_auth::password::{
    BreachedPasswordCheck, BuiltinBreachedList, HashCost, PasswordHasherService,
};
use rosela_db::sqlx::PgPool;
use std::sync::Arc;

/// Shared state for every use case. Cheap to clone.
#[derive(Clone)]
pub struct App {
    pub db: PgPool,
    redis: redis::aio::ConnectionManager,
    pub sessions: SessionStore,
    pub events: crate::events::EventBus,
    pub limiter: RateLimiter,
    pub hasher: Arc<PasswordHasherService>,
    pub breached: Arc<dyn BreachedPasswordCheck>,
    pub cipher: DataCipher,
    /// None when passkeys are not configured.
    pub passkeys: Option<PasskeyService>,
    /// None when single sign-on is not configured.
    pub sso: Option<crate::sso::SsoService>,
    pub config: Arc<Config>,
    /// SATUSEHAT clients by facility.
    pub(crate) satusehat: crate::usecase::satusehat::Clients,
    /// Token the first-run wizard must present.
    pub setup_token: Arc<String>,
}

/// Facts about the request that go into audit events.
#[derive(Debug, Clone, Default)]
pub struct RequestMeta {
    pub ip: Option<String>,
    pub request_id: Option<String>,
    /// First 200 characters of the User-Agent header.
    pub user_agent: Option<String>,
    /// Random device ID from the device cookie or `X-Rosela-Device`.
    pub device_id: Option<String>,
}

pub type Tx = rosela_db::Transaction<'static, rosela_db::Postgres>;

impl App {
    /// A Redis connection for small use-case state (idempotency keys).
    pub(crate) fn sessions_redis(&self) -> redis::aio::ConnectionManager {
        self.redis.clone()
    }

    /// Starts a transaction that may see one facility's rows (row level
    /// security). Use after the permission check for that facility.
    pub async fn facility_tx(&self, facility_id: uuid::Uuid) -> crate::AppResult<Tx> {
        let mut tx = self.db.begin().await?;
        rosela_db::scope_to_facility(&mut tx, facility_id).await?;
        Ok(tx)
    }

    /// Starts a transaction that may see every facility's rows. Only for
    /// work that spans facilities, after its own authorization.
    pub async fn system_tx(&self) -> crate::AppResult<Tx> {
        let mut tx = self.db.begin().await?;
        rosela_db::scope_to_system(&mut tx).await?;
        Ok(tx)
    }

    pub async fn from_config(config: Config) -> anyhow::Result<Self> {
        let db = rosela_db::connect(&config.database.url, config.database.max_connections)
            .await
            .context("connecting to PostgreSQL")?;
        let redis = redis::Client::open(config.redis.url.as_str()).context("parsing Redis URL")?;
        // The default of 500 ms is too short for a server on a slow disk.
        let timeouts = redis::aio::ConnectionManagerConfig::new()
            .set_response_timeout(Some(std::time::Duration::from_secs(5)));
        let manager = redis::aio::ConnectionManager::new_with_config(redis, timeouts)
            .await
            .context("connecting to Redis")?;
        Self::new(config, db, manager)
    }

    pub fn new(
        config: Config,
        db: PgPool,
        redis: redis::aio::ConnectionManager,
    ) -> anyhow::Result<Self> {
        let cipher = DataCipher::from_base64(&config.security.data_key).context(
            "ROSELA__SECURITY__DATA_KEY must be 32 bytes in base64 (run `roselactl gen-key`)",
        )?;
        let hasher = PasswordHasherService::new(HashCost {
            memory_kib: config.security.argon2_memory_kib,
            iterations: config.security.argon2_iterations,
            parallelism: 1,
        })
        .map_err(|e| anyhow::anyhow!("invalid Argon2 settings: {e}"))?;
        let setup_token = config
            .security
            .setup_token
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| rosela_auth::token::random_token(18));
        let passkeys = match (&config.passkey.rp_id, &config.passkey.origin) {
            (Some(id), Some(origin)) if !id.is_empty() && !origin.is_empty() => Some(
                PasskeyService::new(&RelyingParty {
                    id: id.clone(),
                    name: "Rosela-SIMRS".into(),
                    origin: origin.clone(),
                    extra_origins: config.passkey.extra_origins.clone(),
                })
                .context("passkey.rp_id and passkey.origin must match, for example localhost and http://localhost:5173")?,
            ),
            _ => None,
        };
        let sso = crate::sso::SsoService::new(&config.oidc).context("oidc settings")?;
        let prefix = config.redis.key_prefix.clone();
        let redis_client =
            redis::Client::open(config.redis.url.as_str()).context("parsing Redis URL")?;
        Ok(Self {
            redis: redis.clone(),
            events: crate::events::EventBus::new(redis_client, redis.clone(), prefix.clone()),
            db,
            sessions: SessionStore::new(redis.clone(), prefix.clone(), &config.session),
            limiter: RateLimiter::new(redis, prefix),
            hasher: Arc::new(hasher),
            breached: Arc::new(BuiltinBreachedList),
            cipher,
            passkeys,
            sso,
            config: Arc::new(config),
            satusehat: Default::default(),
            setup_token: Arc::new(setup_token),
        })
    }
}
