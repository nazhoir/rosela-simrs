// SPDX-License-Identifier: AGPL-3.0-or-later
//! Secrets of the single-PC installation, generated on first start and kept
//! in a file that only the user can read. Backups carry this file: without
//! the data key, secrets stored in the database cannot be decrypted.

use crate::postgres::write_private;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Secrets {
    pub owner_password: String,
    pub runtime_password: String,
    /// `security.data_key`: encrypts secrets stored in the database.
    pub data_key: String,
    /// Token of the first-run wizard; the app fills it in by itself.
    pub setup_token: String,
}

impl Secrets {
    fn generate() -> Self {
        let token = rosela_auth::token::random_token;
        Self {
            owner_password: token(24),
            runtime_password: token(24),
            data_key: rosela_auth::crypto::DataCipher::generate_key(),
            setup_token: token(18),
        }
    }

    /// Reads the file, or creates it on first start.
    pub fn load_or_create(path: &Path) -> anyhow::Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("reading {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let secrets = Self::generate();
                let bytes = serde_json::to_vec_pretty(&secrets)?;
                write_private(path, &bytes)
                    .with_context(|| format!("writing {}", path.display()))?;
                Ok(secrets)
            }
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }
}
