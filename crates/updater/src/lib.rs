// SPDX-License-Identifier: AGPL-3.0-or-later
//! The update agent of a server. It is the only part of Rosela with rights
//! on the host (root, or the Docker socket), so it is small, listens on no
//! network, and trusts nobody but the release key:
//!
//! - [`serve`] answers the API on a Unix socket. The API can ask for the
//!   state, for a check, and for an update to a version it names.
//! - [`run`] carries one update out, as a process of its own that outlives
//!   the restart of everything else, the agent included.
//! - The work on the host is done by the scripts in `infra/update/` of the
//!   new release, which are part of its signed package.

pub mod host;
pub mod run;
pub mod serve;
pub mod store;

use rosela_release::{Error, Feed, Manifest, Version};
use std::path::PathBuf;

/// How the agent was started.
#[derive(Debug, Clone)]
pub struct Settings {
    pub kind: rosela_release::agent::Kind,
    pub state_dir: PathBuf,
    /// Where releases are unpacked. Scripts and programs run from here.
    pub work_dir: PathBuf,
    pub feed: Feed,
    /// None in a build without a release key: it can only say so.
    pub public_key: Option<String>,
    /// The installed version.
    pub version: Version,
}

impl Settings {
    fn key(&self) -> Result<&str, Error> {
        self.public_key.as_deref().ok_or(Error::NoKey)
    }

    /// The signed description of one release.
    pub async fn release(
        &self,
        http: &reqwest::Client,
        version: &Version,
    ) -> Result<Manifest, Error> {
        let m = rosela_release::fetch(http, &self.feed.release(version), self.key()?).await?;
        if m.version == *version {
            Ok(m)
        } else {
            // A genuine release, but served under another one's address.
            Err(Error::BadManifest(format!("it is version {}", m.version)))
        }
    }

    /// The newest release this installation follows.
    pub async fn newest(&self, http: &reqwest::Client) -> Result<Manifest, Error> {
        let channel = rosela_release::Channel::of(&self.version);
        rosela_release::fetch(http, &self.feed.newest(channel), self.key()?).await
    }
}

/// Why this installation cannot take a release with the button, if so.
pub fn blocked(release: &Manifest, installed: &Version) -> Option<&'static str> {
    use rosela_release::agent::codes;
    match &release.server {
        None => Some(codes::NOT_SUPPORTED),
        Some(s) if s.update_from.as_ref().is_some_and(|v| installed < v) => Some(codes::TOO_OLD),
        Some(_) => None,
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}
