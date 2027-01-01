// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the API and the update agent (`rosela-updater`) say to each other
//! over the agent's Unix socket: one JSON line each way per connection.
//!
//! The API has no rights on the host and the agent has all of them, so this
//! is the whole of what the API can ask for. It can name a version; where a
//! release comes from, whether it is genuine and how it is installed is for
//! the agent alone to decide.

use crate::Version;
use serde::{Deserialize, Serialize};

/// Where the agent listens unless it is told otherwise.
pub const SOCKET: &str = "/run/rosela-updater/updater.sock";

/// Longest wait between pressing the button and the restart.
pub const MAX_DELAY_MINUTES: u32 = 12 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status {},
    /// Look for a newer release.
    Check {},
    /// Update to `version`, letting users work for `delay_minutes` more.
    Start {
        version: Version,
        delay_minutes: u32,
    },
    /// Call off an update that has not stopped the server yet.
    Cancel {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Reply {
    Status(Box<Status>),
    /// A refusal, by code (see [`codes`]).
    Refused {
        code: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Compose,
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub kind: Kind,
    /// The version the agent came with, which is the installed one.
    pub version: Version,
    /// The newer release found by the last check.
    pub offer: Option<Offer>,
    /// When the last check was made, in seconds since 1970.
    pub checked_at: Option<i64>,
    /// The running update, or the last one.
    pub job: Option<Job>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub version: Version,
    pub pub_date: Option<String>,
    pub page: String,
    /// Why this server cannot take it with the button (see [`codes`]).
    pub blocked: Option<String>,
}

/// Where an update is. Up to and including `BackingUp` the server runs as
/// usual and nothing has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Preparing,
    Waiting,
    BackingUp,
    Stopping,
    Installing,
    Migrating,
    Starting,
    Finishing,
    RollingBack,
    /// Ended: the new version runs.
    Done,
    /// Ended: called off before anything changed.
    Cancelled,
    /// Ended: it failed before anything changed.
    Failed,
    /// Ended: it failed, and the old version runs with its data as it was.
    RolledBack,
    /// Ended: it failed and going back failed too. Needs someone at the server.
    Broken,
}

impl Phase {
    pub fn ended(self) -> bool {
        matches!(
            self,
            Self::Done | Self::Cancelled | Self::Failed | Self::RolledBack | Self::Broken
        )
    }

    /// Whether the update can still be called off.
    pub fn cancellable(self) -> bool {
        matches!(self, Self::Preparing | Self::Waiting | Self::BackingUp)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub from: Version,
    pub to: Version,
    pub phase: Phase,
    /// The step that failed, when one did.
    #[serde(default)]
    pub failed_in: Option<Phase>,
    /// How far the preparation is, 0 to 100.
    #[serde(default)]
    pub progress: Option<u8>,
    /// When the server stops, in seconds since 1970.
    pub planned_at: i64,
    pub started_at: i64,
    #[serde(default)]
    pub finished_at: Option<i64>,
    /// Why it failed (see [`codes`]).
    #[serde(default)]
    pub error: Option<String>,
    /// The end of the failed step's output, for whoever looks into it.
    #[serde(default)]
    pub detail: Option<String>,
    /// Things to look at although the update went on (see [`codes`]).
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// Codes of refusals, failures and warnings. The update page has Indonesian
/// text for each (`system.update.reason.<code>`).
pub mod codes {
    /// The agent is not installed or does not answer.
    pub const UNAVAILABLE: &str = "unavailable";
    /// Built without the release key.
    pub const NO_KEY: &str = "no_key";
    pub const NETWORK: &str = "network";
    pub const NO_RELEASE: &str = "no_release";
    pub const BAD_RELEASE: &str = "bad_release";
    pub const NOT_NEWER: &str = "not_newer";
    /// Only the version that the agent found itself can be installed.
    pub const NOT_OFFERED: &str = "not_offered";
    /// The installed version was built from source, not released.
    pub const NOT_A_RELEASE: &str = "not_a_release";
    /// The release has steps to do by hand from this version.
    pub const TOO_OLD: &str = "too_old";
    pub const NOT_SUPPORTED: &str = "not_supported";
    pub const BUSY: &str = "busy";
    pub const BAD_DELAY: &str = "bad_delay";
    pub const TOO_LATE: &str = "too_late";
    pub const EXPIRED: &str = "expired";
    pub const DISK_FULL: &str = "disk_full";
    /// `compose.yaml` was edited on this server.
    pub const COMPOSE_CHANGED: &str = "compose_changed";
    /// The new release needs a setting that `.env` does not have.
    pub const ENV_INCOMPLETE: &str = "env_incomplete";
    /// Another application keeps its database on the same PostgreSQL server.
    pub const SHARED_DATABASE: &str = "shared_database";
    pub const CHECK_FAILED: &str = "check_failed";
    pub const BACKUP_FAILED: &str = "backup_failed";
    pub const NOT_HEALTHY: &str = "not_healthy";
    /// Any other failure; the phase says where.
    pub const STEP_FAILED: &str = "step_failed";
    /// Warning: the edited Caddyfile was kept.
    pub const CADDYFILE_KEPT: &str = "caddyfile_kept";
    /// Warning: not every background service came back.
    pub const BACKGROUND_FAILED: &str = "background_failed";

    pub const ALL: &[&str] = &[
        UNAVAILABLE,
        NO_KEY,
        NETWORK,
        NO_RELEASE,
        BAD_RELEASE,
        NOT_NEWER,
        NOT_OFFERED,
        NOT_A_RELEASE,
        TOO_OLD,
        NOT_SUPPORTED,
        BUSY,
        BAD_DELAY,
        TOO_LATE,
        EXPIRED,
        DISK_FULL,
        COMPOSE_CHANGED,
        ENV_INCOMPLETE,
        SHARED_DATABASE,
        CHECK_FAILED,
        BACKUP_FAILED,
        NOT_HEALTHY,
        STEP_FAILED,
        CADDYFILE_KEPT,
        BACKGROUND_FAILED,
    ];
}

impl crate::Error {
    /// The code clients show for this error.
    pub fn code(&self) -> &'static str {
        match self {
            crate::Error::NoKey | crate::Error::BadKey(_) => codes::NO_KEY,
            crate::Error::Network(_) => codes::NETWORK,
            crate::Error::NotFound => codes::NO_RELEASE,
            crate::Error::BadSignature(_) | crate::Error::BadManifest(_) => codes::BAD_RELEASE,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn requests_are_small_json_and_nothing_else_is_understood() {
        let start: Request =
            serde_json::from_str(r#"{"action":"start","version":"0.2.0","delay_minutes":5}"#)
                .unwrap();
        assert_eq!(
            start,
            Request::Start {
                version: Version::new(0, 2, 0),
                delay_minutes: 5
            }
        );
        assert_eq!(
            serde_json::to_string(&Request::Status {}).unwrap(),
            r#"{"action":"status"}"#
        );
        for bad in [
            r#"{"action":"start","version":"0.2.0","delay_minutes":5,"url":"http://x"}"#,
            r#"{"action":"start","version":"../../etc","delay_minutes":5}"#,
            r#"{"action":"run","command":"id"}"#,
        ] {
            assert!(serde_json::from_str::<Request>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_update_can_be_called_off_until_the_server_stops() {
        assert!(Phase::BackingUp.cancellable());
        assert!(!Phase::Stopping.cancellable());
        assert!(!Phase::RollingBack.ended());
        assert!(Phase::RolledBack.ended());
    }
}
