// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a Rosela release is, for everything that updates itself: the
//! version stamped into this build, where releases are published (the
//! update feed) and the signed manifest that describes one release.
//!
//! The manifest (`latest.json`) is a file in the format of Tauri's updater
//! with one more section, `server`, and is signed as a whole
//! (`latest.json.sig`) with the project's release key. Nothing in it is
//! used before the signature has been checked, so the host of the feed is
//! not trusted: it can withhold an update, but not alter or invent one.

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

pub mod agent;

pub use semver::Version;

/// The version of this build: the release tag without its `v`, stamped by
/// the release workflow, or the workspace version in any other build.
pub const VERSION: &str = match option_env!("ROSELA_RELEASE_VERSION") {
    Some(v) if !v.is_empty() => v,
    _ => env!("CARGO_PKG_VERSION"),
};

/// The public half of the release key, in Tauri's format (the contents of
/// the `.pub` file). A build without it cannot check, or install, updates.
pub const PUBLIC_KEY: Option<&str> = filled(option_env!("ROSELA_UPDATE_PUBLIC_KEY"));

const DEFAULT_FEED: &str = "https://github.com/nazhoir/rosela-simrs/releases";

/// Where this build looks for releases, without a trailing slash.
pub const FEED: &str = match filled(option_env!("ROSELA_UPDATE_FEED")) {
    Some(url) => url,
    None => DEFAULT_FEED,
};

const fn filled(value: Option<&'static str>) -> Option<&'static str> {
    match value {
        Some(v) if !v.is_empty() => Some(v),
        _ => None,
    }
}

pub const MANIFEST: &str = "latest.json";

/// A manifest is a few kilobytes; anything much larger is not one.
const MAX_MANIFEST_BYTES: usize = 256 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// This build carries no release key.
    #[error("this build has no update key")]
    NoKey,
    #[error("the update key is not valid: {0}")]
    BadKey(String),
    #[error("the release server could not be reached: {0}")]
    Network(String),
    /// Nothing is published there (yet).
    #[error("no release was found")]
    NotFound,
    #[error("the release is not signed by Rosela: {0}")]
    BadSignature(String),
    #[error("the release description is not valid: {0}")]
    BadManifest(String),
}

/// Which releases an installation follows. It is not a setting: someone
/// who installed a test build gets the next test build, and everybody else
/// only ever gets stable releases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    pub fn of(version: &Version) -> Self {
        if version.pre.is_empty() {
            Self::Stable
        } else {
            Self::Beta
        }
    }
}

/// The version of this build, parsed.
pub fn current() -> Version {
    parse_version(VERSION).unwrap_or(Version::new(0, 0, 0))
}

/// Reads `0.2.0` or a tag such as `v0.2.0-beta.1`.
pub fn parse_version(text: &str) -> Option<Version> {
    let text = text.trim();
    Version::parse(text.strip_prefix('v').unwrap_or(text)).ok()
}

/// The update feed: static files laid out like the releases of a GitHub
/// repository, which is where they are by default.
#[derive(Debug, Clone)]
pub struct Feed {
    base: String,
}

impl Default for Feed {
    fn default() -> Self {
        Self::new(FEED)
    }
}

impl Feed {
    pub fn new(base: &str) -> Self {
        Self {
            base: base.trim().trim_end_matches('/').to_owned(),
        }
    }

    /// The manifest of the newest release of a channel.
    pub fn newest(&self, channel: Channel) -> String {
        match channel {
            Channel::Stable => format!("{}/latest/download/{MANIFEST}", self.base),
            Channel::Beta => format!("{}/download/channel-beta/{MANIFEST}", self.base),
        }
    }

    /// The manifest of one release.
    pub fn release(&self, version: &Version) -> String {
        format!("{}/download/v{version}/{MANIFEST}", self.base)
    }

    /// The page that describes a release, for people.
    pub fn page(&self, version: &Version) -> String {
        format!("{}/tag/v{version}", self.base)
    }
}

/// A file to download, with what it must be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    pub url: String,
    /// SHA-256 in lower-case hex.
    pub sha256: String,
    pub size: u64,
}

/// A desktop installer, as Tauri's updater reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installer {
    pub url: String,
    pub signature: String,
}

/// What a server needs to move to a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRelease {
    /// The oldest version that can move to this release with the button.
    /// Older ones have steps to do by hand first (see the release notes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_from: Option<Version>,
    /// Digest (`sha256:...`) of each image, by name (`rosela-api`, ...).
    pub images: BTreeMap<String, String>,
    /// The Compose installation's files (`infra/`).
    pub compose: File,
    /// The server package without Docker, by architecture (`x86_64`).
    pub native: BTreeMap<String, File>,
}

/// One release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: Version,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pub_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// Desktop installers, by Tauri target (`windows-x86_64-nsis`, ...).
    #[serde(default)]
    pub platforms: BTreeMap<String, Installer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerRelease>,
}

impl Manifest {
    /// Checks the signature over the exact bytes, then reads them.
    pub fn verify(bytes: &[u8], signature: &str, public_key: &str) -> Result<Self, Error> {
        let key = decode(public_key)
            .and_then(|t| PublicKey::decode(&t).map_err(|e| e.to_string()))
            .map_err(Error::BadKey)?;
        let signature = decode(signature)
            .and_then(|t| Signature::decode(&t).map_err(|e| e.to_string()))
            .map_err(Error::BadSignature)?;
        key.verify(bytes, &signature, false)
            .map_err(|e| Error::BadSignature(e.to_string()))?;
        serde_json::from_slice(bytes).map_err(|e| Error::BadManifest(e.to_string()))
    }

    /// True when an installation at `current` should be offered this
    /// release: it is newer, and not a test build for someone on stable.
    pub fn is_update_for(&self, current: &Version) -> bool {
        self.version > *current
            && (Channel::of(current) == Channel::Beta
                || Channel::of(&self.version) == Channel::Stable)
    }
}

/// Keys and signatures are Base64 of minisign's two or four line text.
fn decode(text: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text.trim())
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// An HTTP client for the feed. The user agent says nothing about the
/// installation, not even its version.
pub fn http_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .user_agent("rosela-simrs")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()
        .map_err(network)
}

/// Downloads a manifest and its signature, and checks them.
pub async fn fetch(http: &reqwest::Client, url: &str, public_key: &str) -> Result<Manifest, Error> {
    let bytes = get(http, url).await?;
    let signature = get(http, &format!("{url}.sig")).await?;
    let signature =
        std::str::from_utf8(&signature).map_err(|e| Error::BadSignature(e.to_string()))?;
    Manifest::verify(&bytes, signature, public_key)
}

async fn get(http: &reqwest::Client, url: &str) -> Result<Vec<u8>, Error> {
    let mut res = http.get(url).send().await.map_err(network)?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(Error::NotFound);
    }
    if !res.status().is_success() {
        return Err(Error::Network(format!("status {}", res.status().as_u16())));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(network)? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(Error::BadManifest("too large".into()));
        }
    }
    Ok(bytes)
}

fn network(e: reqwest::Error) -> Error {
    let e = e.without_url();
    let mut text = e.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        text = format!("{text}: {s}");
        source = s.source();
    }
    Error::Network(text)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Made with `tauri signer` for these tests only; its private half was
    /// not kept.
    const KEY: &str = include_str!("../tests/data/test.pub");
    const BYTES: &[u8] = include_bytes!("../tests/data/latest.json");
    const SIGNATURE: &str = include_str!("../tests/data/latest.json.sig");

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn a_signed_manifest_is_read() {
        let m = Manifest::verify(BYTES, SIGNATURE, KEY).unwrap();
        assert_eq!(m.version, v("0.2.0"));
        let server = m.server.unwrap();
        assert_eq!(server.update_from, Some(v("0.1.0")));
        assert!(server.images["rosela-api"].starts_with("sha256:"));
        assert!(m.platforms.contains_key("windows-x86_64-nsis"));
    }

    #[test]
    fn a_changed_manifest_or_another_key_is_refused() {
        let changed = String::from_utf8(BYTES.to_vec())
            .unwrap()
            .replace("0.2.0", "0.3.0");
        assert!(matches!(
            Manifest::verify(changed.as_bytes(), SIGNATURE, KEY),
            Err(Error::BadSignature(_))
        ));
        let other = include_str!("../tests/data/other.pub");
        assert!(matches!(
            Manifest::verify(BYTES, SIGNATURE, other),
            Err(Error::BadSignature(_))
        ));
        assert!(matches!(
            Manifest::verify(BYTES, "", KEY),
            Err(Error::BadSignature(_))
        ));
        assert!(matches!(
            Manifest::verify(BYTES, SIGNATURE, "nonsense"),
            Err(Error::BadKey(_))
        ));
    }

    #[test]
    fn stable_installations_are_never_offered_a_test_build() {
        let mut m = Manifest::verify(BYTES, SIGNATURE, KEY).unwrap();
        assert!(m.is_update_for(&v("0.1.0")));
        assert!(m.is_update_for(&v("0.2.0-beta.3")));
        assert!(!m.is_update_for(&v("0.2.0")));
        assert!(!m.is_update_for(&v("0.3.0")));
        m.version = v("0.3.0-beta.10");
        assert!(!m.is_update_for(&v("0.2.0")));
        assert!(m.is_update_for(&v("0.3.0-beta.9")));
    }

    #[test]
    fn feed_addresses() {
        let feed = Feed::new("https://example.org/releases/");
        assert_eq!(
            feed.newest(Channel::of(&v("0.2.0"))),
            "https://example.org/releases/latest/download/latest.json"
        );
        assert_eq!(
            feed.newest(Channel::of(&v("0.2.0-rc.1"))),
            "https://example.org/releases/download/channel-beta/latest.json"
        );
        assert_eq!(
            feed.release(&v("0.2.0-rc.1")),
            "https://example.org/releases/download/v0.2.0-rc.1/latest.json"
        );
    }

    #[test]
    fn versions_and_tags() {
        assert_eq!(parse_version(" v0.2.0-beta.1 "), Some(v("0.2.0-beta.1")));
        assert_eq!(parse_version("latest"), None);
        assert!(parse_version(VERSION).is_some());
    }
}
