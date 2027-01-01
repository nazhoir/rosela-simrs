// SPDX-License-Identifier: AGPL-3.0-or-later
//! Updating the installation from the app.

use rosela_release::agent::{Kind, Phase};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

/// How this server is installed.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InstallationKind {
    Compose,
    Native,
}

impl From<Kind> for InstallationKind {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Compose => Self::Compose,
            Kind::Native => Self::Native,
        }
    }
}

/// Where an update is. The server runs as usual up to `backing_up`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePhase {
    Preparing,
    Waiting,
    BackingUp,
    Stopping,
    Installing,
    Migrating,
    Starting,
    Finishing,
    RollingBack,
    Done,
    Cancelled,
    /// It failed before anything changed.
    Failed,
    /// It failed; the old version runs, with its data as it was.
    RolledBack,
    /// It failed and so did going back: someone has to look at the server.
    Broken,
}

impl From<Phase> for UpdatePhase {
    fn from(p: Phase) -> Self {
        match p {
            Phase::Preparing => Self::Preparing,
            Phase::Waiting => Self::Waiting,
            Phase::BackingUp => Self::BackingUp,
            Phase::Stopping => Self::Stopping,
            Phase::Installing => Self::Installing,
            Phase::Migrating => Self::Migrating,
            Phase::Starting => Self::Starting,
            Phase::Finishing => Self::Finishing,
            Phase::RollingBack => Self::RollingBack,
            Phase::Done => Self::Done,
            Phase::Cancelled => Self::Cancelled,
            Phase::Failed => Self::Failed,
            Phase::RolledBack => Self::RolledBack,
            Phase::Broken => Self::Broken,
        }
    }
}

/// The newer release found by the last check.
#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateOffer {
    pub version: String,
    /// The release notes.
    pub page: Option<String>,
    /// When it was released (ISO 8601).
    pub released_at: Option<String>,
    /// Why the button cannot install it here, as a reason code.
    pub blocked: Option<String>,
}

/// The running update, or the last one.
#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateJob {
    pub from: String,
    pub to: String,
    pub phase: UpdatePhase,
    /// True once nothing more will happen.
    pub ended: bool,
    /// True while it can still be called off.
    pub cancellable: bool,
    pub failed_in: Option<UpdatePhase>,
    /// How far the preparation is, 0 to 100.
    pub progress: Option<u8>,
    /// When the server stops, if the preparation is done by then.
    #[serde(with = "time::serde::rfc3339")]
    pub planned_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub finished_at: Option<OffsetDateTime>,
    /// Why it failed, as a reason code.
    pub error: Option<String>,
    /// The end of the failed step's output.
    pub detail: Option<String>,
    /// Things to look at although it went on, as reason codes.
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemUpdate {
    /// The version that answers this request.
    pub version: String,
    /// False when this server has no update agent, or it does not answer.
    pub available: bool,
    pub kind: Option<InstallationKind>,
    pub offer: Option<UpdateOffer>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub checked_at: Option<OffsetDateTime>,
    pub job: Option<UpdateJob>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartUpdate {
    /// The offered version.
    pub version: String,
    /// How long users can go on working first, in minutes (at most 720).
    #[serde(default)]
    #[schema(minimum = 0, maximum = 720)]
    pub delay_minutes: u32,
}

/// What every signed-in user may know: when the server will stop.
#[derive(Debug, Serialize, ToSchema)]
pub struct UpdateNotice {
    pub version: String,
    #[serde(with = "time::serde::rfc3339")]
    pub planned_at: OffsetDateTime,
}
