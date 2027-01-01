// SPDX-License-Identifier: AGPL-3.0-or-later
//! Updating the app itself (docs/updates.md). Connected to a hospital's
//! server, the app moves to the server's version; in the single-PC mode it
//! moves to the newest release, and the server and database inside it with it.
//!
//! What to install is read from the signed description of a release
//! (`rosela-release`), and Tauri's updater has to come to the same installer
//! and checks the installer's own signature.
//!
//! A single-PC server is stopped and backed up before the installer runs. If
//! the new version cannot start it, the app offers to go back: to the version
//! before, with that backup.

use crate::{config_file, local};
use rosela_release::agent::codes;
use rosela_release::{Error, Feed, Manifest, PUBLIC_KEY, Version};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;

/// Why something was not done: a code with Indonesian text in the web app
/// (`system.update.reason.<code>`) and the details for whoever looks into it.
#[derive(Debug, Clone, Serialize)]
pub struct Refusal {
    code: String,
    detail: Option<String>,
}

impl Refusal {
    fn new(code: &str, detail: impl std::fmt::Display) -> Self {
        Self {
            code: code.into(),
            detail: Some(detail.to_string()).filter(|d| !d.is_empty()),
        }
    }
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Self::new(e.code(), &e)
    }
}

impl From<tauri_plugin_updater::Error> for Refusal {
    fn from(e: tauri_plugin_updater::Error) -> Self {
        use tauri_plugin_updater::Error as E;
        let code = match &e {
            E::Reqwest(_) | E::Network(_) => codes::NETWORK,
            E::Minisign(_)
            | E::Base64(_)
            | E::SignatureUtf8(_)
            | E::MissingSignedVersion
            | E::SignedVersionMismatch { .. } => codes::BAD_RELEASE,
            E::TargetsNotFound(_)
            | E::TargetNotFound(_)
            | E::UnsupportedArch
            | E::UnsupportedOs => codes::NOT_SUPPORTED,
            _ => codes::STEP_FAILED,
        };
        Self::new(code, e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The installer was started; the next start of the app tells the rest.
    Installing,
    /// The old version is being put back.
    GoingBack,
    Done,
    /// The old version is still (or again) the installed one.
    Failed,
    WentBack,
}

/// The last update, kept next to the other settings of this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    from: Version,
    to: Version,
    outcome: Outcome,
    /// The single-PC backup made just before, by file name.
    backup: Option<String>,
    /// Why it failed.
    error: Option<String>,
}

impl Record {
    /// What an unfinished record means now that `current` is running.
    /// `healthy` is false while the single-PC server has not started.
    fn settle(&mut self, current: &Version, healthy: bool) {
        match self.outcome {
            Outcome::Installing if *current == self.to => {
                if healthy {
                    self.outcome = Outcome::Done;
                }
            }
            Outcome::Installing => {
                self.outcome = Outcome::Failed;
                self.error.get_or_insert_with(|| codes::STEP_FAILED.into());
            }
            Outcome::GoingBack if *current == self.to => self.outcome = Outcome::Installing,
            Outcome::GoingBack => self.outcome = Outcome::WentBack,
            Outcome::Done | Outcome::Failed | Outcome::WentBack => {}
        }
    }

    /// Whether the version before can be put back with its data.
    fn can_go_back(&self, current: &Version) -> bool {
        self.outcome == Outcome::Installing && *current == self.to && self.backup.is_some()
    }
}

const RECORD: &str = "update.json";

fn record(app: &AppHandle) -> Option<Record> {
    let bytes = std::fs::read(config_file(app, RECORD).ok()?).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save(app: &AppHandle, record: &Record) -> Result<(), Refusal> {
    let step = |e: String| Refusal::new(codes::STEP_FAILED, e);
    let path = config_file(app, RECORD).map_err(step)?;
    let bytes = serde_json::to_vec_pretty(record).map_err(|e| step(e.to_string()))?;
    std::fs::write(path, bytes).map_err(|e| step(format!("update record: {e}")))
}

/// Called when the app has started, and again when its server has.
pub fn settle(app: &AppHandle, healthy: bool) {
    let Some(mut r) = record(app) else { return };
    let before = r.clone();
    r.settle(&app.package_info().version, healthy);
    if r != before
        && let Err(e) = save(app, &r)
    {
        tracing::error!(detail = ?e.detail, "the end of the update was not saved");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    Downloading,
    BackingUp,
    Installing,
}

/// The update in progress.
#[derive(Default)]
pub struct Progress(Mutex<Option<(Step, Option<u8>)>>);

impl Progress {
    fn set(&self, value: Option<(Step, Option<u8>)>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = value;
    }

    fn get(&self) -> Option<(Step, Option<u8>)> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Takes the turn, unless an update is already running.
    fn begin(&self) -> Result<Turn<'_>, Refusal> {
        let mut now = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if now.is_some() {
            return Err(Refusal::new(codes::BUSY, ""));
        }
        *now = Some((Step::Downloading, Some(0)));
        Ok(Turn(self))
    }
}

struct Turn<'a>(&'a Progress);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.set(None);
    }
}

#[derive(Serialize)]
pub struct Status {
    version: Version,
    /// False in a build that cannot check releases.
    available: bool,
    step: Option<Step>,
    progress: Option<u8>,
    last: Option<Record>,
    can_go_back: bool,
}

#[tauri::command]
pub fn app_update_status(app: AppHandle, progress: State<'_, Progress>) -> Status {
    let version = app.package_info().version.clone();
    let now = progress.get();
    let last = record(&app);
    Status {
        available: PUBLIC_KEY.is_some(),
        step: now.map(|n| n.0),
        progress: now.and_then(|n| n.1),
        can_go_back: last.as_ref().is_some_and(|r| r.can_go_back(&version)),
        last,
        version,
    }
}

#[derive(Serialize)]
pub struct Offer {
    version: Version,
    page: String,
}

/// The description of one release, checked.
async fn release(version: &Version) -> Result<Manifest, Refusal> {
    let key = PUBLIC_KEY.ok_or(Error::NoKey)?;
    let http = rosela_release::http_client()?;
    let m = rosela_release::fetch(&http, &Feed::default().release(version), key).await?;
    if m.version != *version {
        return Err(Refusal::new(
            codes::BAD_RELEASE,
            format!("asked for {version}, got {}", m.version),
        ));
    }
    Ok(m)
}

/// Looks for a version to move to: the server's, when one is given, or the
/// newest. `None` when this app is as new.
#[tauri::command]
pub async fn app_update_check(
    app: AppHandle,
    server_version: Option<String>,
) -> Result<Option<Offer>, Refusal> {
    let current = app.package_info().version.clone();
    let found = match server_version {
        Some(text) => {
            let wanted = rosela_release::parse_version(&text)
                .ok_or_else(|| Refusal::new(codes::NOT_A_RELEASE, &text))?;
            if wanted <= current {
                return Ok(None);
            }
            match release(&wanted).await {
                Ok(m) => m,
                // The server was built from source, or has no release yet.
                Err(e) if e.code == codes::NO_RELEASE => {
                    return Err(Refusal::new(codes::NOT_A_RELEASE, wanted));
                }
                Err(e) => return Err(e),
            }
        }
        None => {
            let key = PUBLIC_KEY.ok_or(Error::NoKey)?;
            let http = rosela_release::http_client()?;
            let url = Feed::default().newest(rosela_release::Channel::of(&current));
            match rosela_release::fetch(&http, &url, key).await {
                Ok(m) if m.is_update_for(&current) => m,
                Ok(_) | Err(Error::NotFound) => return Ok(None),
                Err(e) => return Err(e.into()),
            }
        }
    };
    Ok(Some(Offer {
        page: Feed::default().page(&found.version),
        version: found.version,
    }))
}

/// Downloads the installer of a release for this computer and checks it.
async fn download(
    app: &AppHandle,
    version: &Version,
    progress: &Progress,
) -> Result<(tauri_plugin_updater::Update, Vec<u8>), Refusal> {
    let manifest = release(version).await?;
    let endpoint = Feed::default()
        .release(version)
        .parse()
        .map_err(|e| Refusal::new(codes::STEP_FAILED, e))?;
    let wanted = version.clone();
    let update = app
        .updater_builder()
        .endpoints(vec![endpoint])?
        // Going back is a downgrade; which version is right was decided
        // above, and the installer's signature names its version too.
        .version_comparator(move |_, release| release.version == wanted)
        .build()?
        .check()
        .await?
        .ok_or_else(|| Refusal::new(codes::BAD_RELEASE, "another version was offered"))?;
    // The updater does not check the description's own signature, so its
    // choice has to be one of the installers in the one that was checked.
    let known = manifest
        .platforms
        .values()
        .any(|i| i.url == update.download_url.as_str() && i.signature == update.signature);
    if !known {
        return Err(Refusal::new(
            codes::BAD_RELEASE,
            "the installer is not part of the signed release",
        ));
    }
    let mut received = 0u64;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let percent = total
                    .filter(|t| *t > 0)
                    .and_then(|t| u8::try_from((received * 100 / t).min(100)).ok());
                progress.set(Some((Step::Downloading, percent)));
            },
            || {},
        )
        .await?;
    Ok((update, bytes))
}

/// Runs the installer. On Windows this ends the app at once, and the
/// installer starts the new one; elsewhere the caller starts it again.
async fn install(update: tauri_plugin_updater::Update, bytes: Vec<u8>) -> Result<(), Refusal> {
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|e| Refusal::new(codes::STEP_FAILED, e))?
        .map_err(Into::into)
}

/// Updates the app to `version`, which has to be newer. Ends with a restart
/// of the app, except when nothing was changed.
#[tauri::command]
pub async fn app_update_install(
    app: AppHandle,
    progress: State<'_, Progress>,
    version: Version,
) -> Result<(), Refusal> {
    let current = app.package_info().version.clone();
    if version <= current {
        return Err(Refusal::new(codes::NOT_NEWER, ""));
    }
    let _turn = progress.begin()?;
    let (update, bytes) = download(&app, &version, &progress).await?;

    let mut entry = Record {
        from: current,
        to: version,
        outcome: Outcome::Installing,
        backup: None,
        error: None,
    };
    let single_pc = app.try_state::<local::Local>();
    let mut result = Ok(());
    if let Some(local) = &single_pc {
        progress.set(Some((Step::BackingUp, None)));
        match local.stop_and_back_up().await {
            Ok(backup) => entry.backup = Some(backup.file_name),
            Err(e) => result = Err(Refusal::new(codes::BACKUP_FAILED, e)),
        }
    }
    if result.is_ok() {
        progress.set(Some((Step::Installing, None)));
        result = match save(&app, &entry) {
            Ok(()) => install(update, bytes).await,
            Err(e) => Err(e),
        };
    }
    if let Err(e) = &result {
        tracing::error!(code = e.code, detail = ?e.detail, "the app was not updated");
        entry.outcome = Outcome::Failed;
        entry.error = Some(e.code.clone());
        save(&app, &entry)?;
        if single_pc.is_none() {
            return result;
        }
        // The server was stopped: starting the app again brings it back.
    }
    app.restart()
}

/// After an update whose server does not start: puts the backup and the
/// version before it back.
#[tauri::command]
pub async fn app_update_go_back(
    app: AppHandle,
    progress: State<'_, Progress>,
) -> Result<(), Refusal> {
    let current = app.package_info().version.clone();
    let mut entry = record(&app)
        .filter(|r| r.can_go_back(&current))
        .ok_or_else(|| Refusal::new(codes::TOO_LATE, ""))?;
    let file = entry.backup.clone().unwrap_or_default();
    let _turn = progress.begin()?;
    // First everything that can fail without changing anything.
    let (update, bytes) = download(&app, &entry.from, &progress).await?;
    progress.set(Some((Step::Installing, None)));
    local::restore_backup(&app, &file)
        .await
        .map_err(|e| Refusal::new(codes::STEP_FAILED, e))?;
    entry.outcome = Outcome::GoingBack;
    save(&app, &entry)?;
    install(update, bytes).await?;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(outcome: Outcome) -> Record {
        Record {
            from: Version::new(0, 1, 0),
            to: Version::new(0, 2, 0),
            outcome,
            backup: Some("rosela.tar.gz".into()),
            error: None,
        }
    }

    fn settled(outcome: Outcome, current: Version, healthy: bool) -> Record {
        let mut r = entry(outcome);
        r.settle(&current, healthy);
        r
    }

    #[test]
    fn an_update_is_done_once_the_new_version_works() {
        let new = Version::new(0, 2, 0);
        assert_eq!(
            settled(Outcome::Installing, new.clone(), true).outcome,
            Outcome::Done
        );
        // Until then the version before can be put back, and not after.
        let waiting = settled(Outcome::Installing, new.clone(), false);
        assert!(waiting.can_go_back(&new));
        assert!(!entry(Outcome::Done).can_go_back(&new));
    }

    #[test]
    fn an_installer_that_did_nothing_is_a_failure() {
        let old = Version::new(0, 1, 0);
        let r = settled(Outcome::Installing, old.clone(), true);
        assert_eq!(r.outcome, Outcome::Failed);
        assert_eq!(r.error.as_deref(), Some(codes::STEP_FAILED));
        assert!(!r.can_go_back(&old));
    }

    #[test]
    fn going_back_ends_with_the_old_version() {
        let (old, new) = (Version::new(0, 1, 0), Version::new(0, 2, 0));
        assert_eq!(
            settled(Outcome::GoingBack, old, true).outcome,
            Outcome::WentBack
        );
        // The installer was refused: it can be tried again.
        assert!(settled(Outcome::GoingBack, new.clone(), false).can_go_back(&new));
    }

    #[test]
    fn one_update_at_a_time() {
        let progress = Progress::default();
        let turn = progress.begin();
        assert!(turn.is_ok());
        assert!(progress.begin().is_err());
        drop(turn);
        assert!(progress.begin().is_ok());
    }
}
