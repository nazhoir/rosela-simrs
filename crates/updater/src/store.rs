// SPDX-License-Identifier: AGPL-3.0-or-later
//! The agent's files: the running or last update, the last check and a
//! log. Only root can read or write the folder.

use anyhow::Context;
use rosela_release::agent::{Job, Offer};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// An update with what only the agent needs to finish it or take it back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub job: Job,
    /// The moment after the last user change, in PostgreSQL's words. Going
    /// back restores the database to it.
    #[serde(default)]
    pub restore_target: Option<String>,
    /// The applied migrations before this update.
    #[serde(default)]
    pub schema: Option<String>,
    /// Users have been let in on the new version: no way back from here,
    /// because it would lose what they did.
    #[serde(default)]
    pub committed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checked {
    pub offer: Option<Offer>,
    pub at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: &Path) -> anyhow::Result<Self> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .with_context(|| format!("creating {}", dir.display()))?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        Ok(Self { dir: dir.into() })
    }

    fn read<T: for<'de> Deserialize<'de>>(&self, name: &str) -> Option<T> {
        let bytes = std::fs::read(self.dir.join(name)).ok()?;
        match serde_json::from_slice(&bytes) {
            Ok(v) => Some(v),
            Err(err) => {
                tracing::error!(error = %err, file = name, "unreadable state file");
                None
            }
        }
    }

    /// Replaces a file in one step: a reader, or a restart after a power
    /// cut, sees the old one or the new one.
    fn write<T: Serialize>(&self, name: &str, value: &T) -> anyhow::Result<()> {
        let path = self.dir.join(name);
        let partial = self.dir.join(format!("{name}.partial"));
        let mut file = std::fs::File::create(&partial)?;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.sync_all()?;
        std::fs::rename(&partial, &path)?;
        std::fs::File::open(&self.dir)?.sync_all()?;
        Ok(())
    }

    pub fn record(&self) -> Option<Record> {
        self.read("update.json")
    }

    pub fn save_record(&self, record: &Record) -> anyhow::Result<()> {
        self.write("update.json", record)
            .context("saving the state")
    }

    pub fn checked(&self) -> Checked {
        self.read("check.json").unwrap_or_default()
    }

    pub fn save_checked(&self, checked: &Checked) -> anyhow::Result<()> {
        self.write("check.json", checked)
    }

    fn cancel_file(&self) -> PathBuf {
        self.dir.join("cancel")
    }

    pub fn request_cancel(&self) -> std::io::Result<()> {
        std::fs::write(self.cancel_file(), b"")
    }

    pub fn cancel_requested(&self) -> bool {
        self.cancel_file().exists()
    }

    pub fn clear_cancel(&self) {
        let _ = std::fs::remove_file(self.cancel_file());
    }

    /// The log of the running or last update.
    pub fn log_file(&self) -> PathBuf {
        self.dir.join("update.log")
    }
}
