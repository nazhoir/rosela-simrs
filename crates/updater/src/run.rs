// SPDX-License-Identifier: AGPL-3.0-or-later
//! Carries out one update, phase by phase. The phase is saved before its
//! work starts and every step can be repeated, so after a power cut the
//! agent starts this again and it goes on where it was.
//!
//! Nobody can use Rosela between `Stopping` and the end of `Finishing`: the
//! web server (Caddy) stays down until the new API and web app answer. That
//! is what makes going back safe. Until then the database holds no work
//! that the backup does not, so restoring it to the moment after the stop
//! loses nothing.

use crate::host::{Failure, Host};
use crate::store::{Record, Store};
use crate::{Settings, blocked, now};
use rosela_release::agent::{Kind, Phase, codes};
use rosela_release::{File, Manifest, ServerRelease, Version};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MINUTE: Duration = Duration::from_secs(60);
/// Most steps take seconds; pulling an image on a slow line does not.
const STEP: Duration = Duration::from_secs(60 * 60);
/// Backing up or restoring a large database.
const LONG: Duration = Duration::from_secs(12 * 60 * 60);

/// Where the new services are asked whether they work.
#[derive(Debug, Clone)]
pub struct Health {
    pub api: String,
    pub web: String,
    pub wait: Duration,
}

impl Health {
    pub fn of(kind: Kind) -> Self {
        let (api, web) = match kind {
            Kind::Compose => ("http://api:8080", "http://web:3000"),
            Kind::Native => ("http://127.0.0.1:8080", "http://127.0.0.1:3000"),
        };
        Self {
            api: api.into(),
            web: web.into(),
            wait: 3 * MINUTE,
        }
    }
}

pub struct Runner {
    settings: Settings,
    store: Store,
    health: Health,
    http: reqwest::Client,
    /// For the local services: never through a proxy.
    local: reqwest::Client,
    record: Record,
}

impl Runner {
    pub fn new(settings: Settings, health: Health) -> anyhow::Result<Self> {
        let store = Store::new(&settings.state_dir)?;
        let record = store
            .record()
            .ok_or_else(|| anyhow::anyhow!("there is no update to carry out"))?;
        Ok(Self {
            http: rosela_release::http_client()?,
            local: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()?,
            settings,
            store,
            health,
            record,
        })
    }

    fn release_dir(&self) -> PathBuf {
        self.settings.work_dir.join("release")
    }

    fn host(&self) -> Host {
        Host::new(
            &self.settings,
            &self.release_dir().join("infra"),
            &self.record.job.from,
            &self.record.job.to,
            self.store.log_file(),
        )
    }

    fn save(&self) -> Result<(), Failure> {
        Ok(self.store.save_record(&self.record)?)
    }

    fn enter(&mut self, phase: Phase) -> Result<(), Failure> {
        tracing::info!(?phase, "update");
        self.record.job.phase = phase;
        self.record.job.progress = None;
        if phase.ended() {
            self.record.job.finished_at = Some(now());
        }
        self.save()
    }

    /// Runs the update to an end and returns how it ended.
    pub async fn run(mut self) -> Phase {
        loop {
            let phase = self.record.job.phase;
            if phase.ended() {
                return phase;
            }
            let result = if phase == Phase::RollingBack {
                self.roll_back().await
            } else {
                self.advance(phase).await
            };
            let next = match result {
                Ok(next) => next,
                Err(failure) => self.after_failure(phase, failure).await,
            };
            if let Err(f) = self.enter(next) {
                // The disk is full or broken. Going on without a record
                // would leave no way to recover, so stop here; the agent
                // tries again when it starts.
                tracing::error!(detail = ?f.detail, "the state could not be saved");
                return phase;
            }
        }
    }

    async fn after_failure(&mut self, phase: Phase, failure: Failure) -> Phase {
        tracing::error!(?phase, code = failure.code, detail = ?failure.detail, "update failed");
        let job = &mut self.record.job;
        if phase == Phase::RollingBack {
            // Keep the first error: it is why the update failed. The log
            // has both.
            if let Some(detail) = failure.detail {
                let first = job.detail.take().unwrap_or_default();
                job.detail = Some(format!("{first}\n{detail}").trim().to_owned());
            }
            return Phase::Broken;
        }
        job.failed_in = Some(phase);
        job.error = Some(failure.code);
        job.detail = failure.detail;
        match phase {
            Phase::Preparing | Phase::Waiting | Phase::BackingUp => Phase::Failed,
            _ => Phase::RollingBack,
        }
    }

    /// The work of one phase; returns the next one.
    async fn advance(&mut self, phase: Phase) -> Result<Phase, Failure> {
        if phase.cancellable() && self.store.cancel_requested() {
            return Ok(Phase::Cancelled);
        }
        let host = self.host();
        match phase {
            Phase::Preparing => {
                self.prepare().await?;
                Ok(Phase::Waiting)
            }
            Phase::Waiting => {
                // The server was off at the planned time: an update must not
                // start by surprise when someone turns it on again.
                if now() > self.record.job.planned_at + 3600 {
                    return Err(Failure::new(codes::EXPIRED, ""));
                }
                while now() < self.record.job.planned_at {
                    if self.store.cancel_requested() {
                        return Ok(Phase::Cancelled);
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
                Ok(Phase::BackingUp)
            }
            Phase::BackingUp => {
                host.step("backup", &[], LONG)
                    .await
                    .map_err(|f| renamed(f, codes::BACKUP_FAILED))?;
                // Last chance to call it off.
                if self.store.cancel_requested() {
                    return Ok(Phase::Cancelled);
                }
                Ok(Phase::Stopping)
            }
            Phase::Stopping => {
                host.step("stop", &[], STEP).await?;
                self.record.schema = Some(host.step("schema", &[], STEP).await?.text);
                self.record.restore_target = Some(host.step("mark", &[], STEP).await?.text);
                Ok(Phase::Installing)
            }
            Phase::Installing => {
                let out = host.step("install", &[], STEP).await?;
                self.warn(out.warnings);
                Ok(Phase::Migrating)
            }
            Phase::Migrating => {
                host.step("migrate", &[], LONG).await?;
                Ok(Phase::Starting)
            }
            Phase::Starting => {
                host.step("start-core", &[], STEP).await?;
                let to = self.record.job.to.clone();
                self.wait_healthy(&to).await?;
                Ok(Phase::Finishing)
            }
            Phase::Finishing => {
                if !self.record.committed {
                    // Saved first: if the power fails right here, users may
                    // already have been let in.
                    host.step("before-open", &[], STEP).await?;
                    self.record.committed = true;
                    self.save()?;
                }
                // From here on there is only forward.
                for verb in ["open", "background"] {
                    if let Err(f) = host.step(verb, &[], STEP).await {
                        tracing::error!(step = verb, detail = ?f.detail, "service did not start");
                        self.warn(vec![codes::BACKGROUND_FAILED.into()]);
                        self.record.job.detail = f.detail;
                    }
                }
                Ok(Phase::Done)
            }
            other => Err(Failure::new(
                codes::STEP_FAILED,
                format!("nothing to do in {other:?}"),
            )),
        }
    }

    fn warn(&mut self, warnings: Vec<String>) {
        for w in warnings {
            if !self.record.job.warnings.contains(&w) {
                self.record.job.warnings.push(w);
            }
        }
    }

    fn progress(&mut self, percent: u64) -> Result<(), Failure> {
        let percent = u8::try_from(percent.min(100)).unwrap_or(100);
        if self.record.job.progress != Some(percent) {
            self.record.job.progress = Some(percent);
            self.save()?;
        }
        Ok(())
    }

    /// Everything that can be done, or can fail, while the server still
    /// runs: downloads, checks of the release, the server and the database.
    async fn prepare(&mut self) -> Result<(), Failure> {
        let (from, to) = (self.record.job.from.clone(), self.record.job.to.clone());
        let release = self.settings.release(&self.http, &to).await?;
        if !release.is_update_for(&from) {
            return Err(Failure::new(codes::NOT_NEWER, ""));
        }
        if let Some(code) = blocked(&release, &from) {
            return Err(Failure::new(code, ""));
        }
        let Some(server) = release.server else {
            return Err(Failure::new(codes::NOT_SUPPORTED, ""));
        };
        let pristine = self.pristine(&from).await?;
        let work = self.settings.work_dir.clone();
        std::fs::create_dir_all(&work).map_err(anyhow::Error::from)?;
        self.fetch_package(&pristine, &work.join("pristine"), false)
            .await?;
        let package = self.package(&server)?;
        self.fetch_package(&package, &self.release_dir(), true)
            .await?;

        let host = self.host();
        let out = host.step("prepare", &[], STEP).await?;
        self.warn(out.warnings);
        if self.settings.kind == Kind::Compose {
            let total = server.images.len() as u64;
            for (i, (name, digest)) in server.images.iter().enumerate() {
                self.progress(i as u64 * 100 / total.max(1))?;
                host.step("pull", &[name, digest], LONG).await?;
                if self.store.cancel_requested() {
                    return Ok(());
                }
            }
            self.progress(100)?;
        }
        host.step("check", &[], LONG)
            .await
            .map_err(|f| renamed(f, codes::CHECK_FAILED))?;
        Ok(())
    }

    /// The files of the installed version as they were released, to tell
    /// whether they were edited on this server.
    async fn pristine(&self, from: &Version) -> Result<File, Failure> {
        match self.settings.release(&self.http, from).await {
            Ok(Manifest {
                server: Some(server),
                ..
            }) => Ok(server.compose),
            Ok(_) | Err(rosela_release::Error::NotFound) => {
                Err(Failure::new(codes::NOT_A_RELEASE, ""))
            }
            Err(e) => Err(e.into()),
        }
    }

    fn package(&self, server: &ServerRelease) -> Result<File, Failure> {
        match self.settings.kind {
            Kind::Compose => Ok(server.compose.clone()),
            Kind::Native => server
                .native
                .get(std::env::consts::ARCH)
                .cloned()
                .ok_or_else(|| Failure::new(codes::NOT_SUPPORTED, std::env::consts::ARCH)),
        }
    }

    /// Downloads a package, checks it and unpacks it into `dir`.
    async fn fetch_package(
        &mut self,
        file: &File,
        dir: &Path,
        show_progress: bool,
    ) -> Result<(), Failure> {
        let archive = dir.with_extension("tar.gz");
        self.download(file, &archive, show_progress).await?;
        let dir = dir.to_owned();
        tokio::task::spawn_blocking(move || unpack(&archive, &dir))
            .await
            .map_err(anyhow::Error::from)??;
        Ok(())
    }

    async fn download(
        &mut self,
        file: &File,
        to: &Path,
        show_progress: bool,
    ) -> Result<(), Failure> {
        let network = |e: reqwest::Error| Failure::new(codes::NETWORK, e.without_url());
        let mut res = self.http.get(&file.url).send().await.map_err(network)?;
        if !res.status().is_success() {
            return Err(Failure::new(
                codes::NETWORK,
                format!("the download answered {}", res.status().as_u16()),
            ));
        }
        let mut out = std::fs::File::create(to).map_err(disk)?;
        let mut hash = Sha256::new();
        let mut size = 0u64;
        while let Some(chunk) = res.chunk().await.map_err(network)? {
            size += chunk.len() as u64;
            if size > file.size {
                break;
            }
            hash.update(&chunk);
            out.write_all(&chunk).map_err(disk)?;
            if show_progress {
                self.progress(size * 100 / file.size.max(1))?;
            }
        }
        if size != file.size || hex::encode(hash.finalize()) != file.sha256 {
            let _ = std::fs::remove_file(to);
            return Err(Failure::new(
                codes::BAD_RELEASE,
                "the downloaded package is not the released one",
            ));
        }
        out.sync_all().map_err(disk)
    }

    /// Waits until the API answers with this version and the web app
    /// answers at all.
    async fn wait_healthy(&self, version: &Version) -> Result<(), Failure> {
        let deadline = tokio::time::Instant::now() + self.health.wait;
        loop {
            let problem = match self.ask(version).await {
                Ok(()) => return Ok(()),
                Err(problem) => problem,
            };
            if tokio::time::Instant::now() >= deadline {
                return Err(Failure::new(codes::NOT_HEALTHY, problem));
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    async fn ask(&self, version: &Version) -> Result<(), String> {
        let get = async |url: String| {
            self.local
                .get(&url)
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| e.to_string())
        };
        let body: serde_json::Value = get(format!("{}/api/v1/health", self.health.api))
            .await?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let running = body["version"].as_str().unwrap_or_default();
        if rosela_release::parse_version(running).as_ref() != Some(version) {
            return Err(format!("the API is version {running}, not {version}"));
        }
        get(format!("{}/login", self.health.web)).await?;
        Ok(())
    }

    /// Puts the old version back and, when the update changed the database,
    /// restores it to the moment after the stop.
    async fn roll_back(&mut self) -> Result<Phase, Failure> {
        let host = self.host();
        if self.record.committed {
            // Cannot happen: failures after the commit are warnings.
            return Err(Failure::new(codes::STEP_FAILED, "users are already in"));
        }
        host.step("stop", &[], STEP).await?;
        host.step("restore-files", &[], STEP).await?;
        host.step("start-database", &[], STEP).await?;
        if let Some(before) = self.record.schema.clone() {
            let current = host.step("schema", &[], STEP).await?.text;
            if current != before {
                let target = self.record.restore_target.clone().ok_or_else(|| {
                    Failure::new(
                        codes::STEP_FAILED,
                        "the moment to restore to was not recorded",
                    )
                })?;
                host.step("restore-database", &[&target], LONG).await?;
                let restored = host.step("schema", &[], STEP).await?.text;
                if restored != before {
                    return Err(Failure::new(
                        codes::STEP_FAILED,
                        format!("the restored database has {restored}, not {before}"),
                    ));
                }
            }
        }
        host.step("start-old", &[], STEP).await?;
        let from = self.record.job.from.clone();
        self.wait_healthy(&from).await?;
        Ok(Phase::RolledBack)
    }
}

fn renamed(mut f: Failure, code: &str) -> Failure {
    if f.code == codes::STEP_FAILED {
        f.code = code.into();
    }
    f
}

fn disk(e: std::io::Error) -> Failure {
    let code = if e.kind() == std::io::ErrorKind::StorageFull {
        codes::DISK_FULL
    } else {
        codes::STEP_FAILED
    };
    Failure::new(code, e)
}

/// Unpacks a checked package. The native package has one top folder named
/// after the release, which is left out.
fn unpack(archive: &Path, dir: &Path) -> Result<(), Failure> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(disk)?;
    let file = std::fs::File::open(archive).map_err(disk)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    tar.set_preserve_permissions(true);
    tar.set_preserve_ownerships(false);
    // `unpack` refuses entries that would land outside `dir`.
    tar.unpack(dir).map_err(disk)?;
    let _ = std::fs::remove_file(archive);
    if !dir.join("infra").is_dir() {
        let only: Vec<_> = std::fs::read_dir(dir)
            .map_err(disk)?
            .flatten()
            .map(|e| e.path())
            .collect();
        let [top] = only.as_slice() else {
            return Err(Failure::new(codes::BAD_RELEASE, "unexpected package"));
        };
        for entry in std::fs::read_dir(top).map_err(disk)?.flatten() {
            std::fs::rename(entry.path(), dir.join(entry.file_name())).map_err(disk)?;
        }
        std::fs::remove_dir(top).map_err(disk)?;
    }
    if dir.join("infra").is_dir() {
        Ok(())
    } else {
        Err(Failure::new(codes::BAD_RELEASE, "unexpected package"))
    }
}
