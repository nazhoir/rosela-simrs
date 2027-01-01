// SPDX-License-Identifier: AGPL-3.0-or-later
//! The work on the host. Each step is one verb of a script in the new
//! release's `infra/update/` (`compose.sh` or `native.sh`), so a release
//! brings the knowledge of how to install it. Steps can be repeated: after
//! a power cut the same step simply runs again.

use crate::Settings;
use anyhow::{Context, bail};
use rosela_release::Version;
use rosela_release::agent::{Kind, codes};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// A failed step: a code for the user and the end of its output.
#[derive(Debug, Clone)]
pub struct Failure {
    pub code: String,
    pub detail: Option<String>,
}

impl Failure {
    pub fn new(code: &str, detail: impl std::fmt::Display) -> Self {
        Self {
            code: code.into(),
            detail: Some(detail.to_string()).filter(|d| !d.is_empty()),
        }
    }
}

impl From<rosela_release::Error> for Failure {
    fn from(e: rosela_release::Error) -> Self {
        Self::new(e.code(), &e)
    }
}

impl From<anyhow::Error> for Failure {
    fn from(e: anyhow::Error) -> Self {
        Self::new(codes::STEP_FAILED, format!("{e:#}"))
    }
}

/// A script names a code for the user with a line that starts with this,
/// and a warning with the other.
const ERROR_MARK: &str = "rosela-error: ";
const WARNING_MARK: &str = "rosela-warning: ";

/// Lines of a failed step kept for the update page.
const TAIL: usize = 15;

#[derive(Debug, Clone)]
pub struct Host {
    script: PathBuf,
    env: Vec<(String, String)>,
    log: PathBuf,
}

#[derive(Debug, Default)]
pub struct Output {
    /// What the step printed on its standard output.
    pub text: String,
    pub warnings: Vec<String>,
}

impl Host {
    /// `infra` is the unpacked release's `infra/`.
    pub fn new(
        settings: &Settings,
        infra: &Path,
        from: &Version,
        to: &Version,
        log: PathBuf,
    ) -> Self {
        let name = match settings.kind {
            Kind::Compose => "compose.sh",
            Kind::Native => "native.sh",
        };
        let var = |k: &str, v: &Path| (k.to_owned(), v.display().to_string());
        let mut env = vec![
            var("ROSELA_NEW", infra),
            var("ROSELA_PRISTINE", &settings.work_dir.join("pristine/infra")),
            var("ROSELA_SAVED", &settings.work_dir.join("saved")),
            ("ROSELA_FROM".into(), from.to_string()),
            ("ROSELA_TO".into(), to.to_string()),
        ];
        env.retain(|(_, v)| !v.is_empty());
        Self {
            script: infra.join("update").join(name),
            env,
            log,
        }
    }

    /// Runs one step to its end.
    pub async fn step(
        &self,
        verb: &str,
        args: &[&str],
        limit: Duration,
    ) -> Result<Output, Failure> {
        tracing::info!(step = verb, ?args, "step");
        let mut child = Command::new("/bin/sh")
            .arg(&self.script)
            .arg(verb)
            .args(args)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .with_context(|| format!("running {}", self.script.display()))?;
        let mut log = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)
            .await
            .context("opening the log")?;
        let _ = log.write_all(format!("== {verb}\n").as_bytes()).await;
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            return Err(Failure::new(codes::STEP_FAILED, "no output"));
        };
        let result = tokio::time::timeout(limit, async {
            let (out, err, status) = tokio::join!(
                read(stdout, usize::MAX),
                read(stderr, 4 * TAIL),
                child.wait()
            );
            (out, err, status)
        })
        .await;
        let Ok((out, err, status)) = result else {
            return Err(Failure::new(
                codes::STEP_FAILED,
                format!("{verb} took longer than {} minutes", limit.as_secs() / 60),
            ));
        };
        for line in out.iter().chain(&err) {
            let _ = log.write_all(format!("{line}\n").as_bytes()).await;
        }
        let status = status.context("waiting for the step")?;
        let marked = |mark: &str| -> Vec<String> {
            err.iter()
                .filter_map(|l| l.strip_prefix(mark))
                .map(str::to_owned)
                .collect()
        };
        if status.success() {
            return Ok(Output {
                text: out.into_iter().collect::<Vec<_>>().join("\n"),
                warnings: marked(WARNING_MARK),
            });
        }
        let code = marked(ERROR_MARK)
            .pop()
            .unwrap_or_else(|| codes::STEP_FAILED.into());
        // Docker reports on standard error, pgBackRest on standard output.
        let source = if err.iter().any(|l| !l.starts_with("rosela-")) {
            &err
        } else {
            &out
        };
        let lines: Vec<&str> = source
            .iter()
            .filter(|l| !l.starts_with("rosela-") && !l.trim().is_empty())
            .map(String::as_str)
            .collect();
        let tail = &lines[lines.len().saturating_sub(TAIL)..];
        Err(Failure::new(&code, tail.join("\n")))
    }
}

/// Reads lines to the end, keeping the last `keep`.
async fn read(source: impl AsyncRead + Unpin, keep: usize) -> VecDeque<String> {
    let mut kept = VecDeque::new();
    let mut lines = BufReader::new(source).split(b'\n');
    while let Ok(Some(line)) = lines.next_segment().await {
        if kept.len() >= keep {
            kept.pop_front();
        }
        kept.push_back(String::from_utf8_lossy(&line).trim_end().to_owned());
    }
    kept
}

/// Name of the process that carries out an update: a transient systemd
/// unit, or a container outside the Compose project.
const RUNNER: &str = "rosela-update";

/// The agent's settings for a mirror or a fork, for the runner. Docker and
/// systemd take them in different options.
fn passed_on(option: &str) -> Vec<String> {
    ["ROSELA_UPDATE_FEED", "ROSELA_UPDATE_PUBLIC_KEY"]
        .iter()
        .filter_map(|name| Some(format!("--{option}={name}={}", std::env::var(name).ok()?)))
        .collect()
}

async fn output(program: &str, args: &[&str]) -> anyhow::Result<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .await
        .with_context(|| format!("running {program}"))?;
    if !out.status.success() {
        bail!(
            "{program} {}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Starts `rosela-updater run` so that it survives the restart of the
/// agent, whose own program or image the update replaces.
pub async fn launch_runner(settings: &Settings) -> anyhow::Result<()> {
    match settings.kind {
        Kind::Native => {
            let dir = settings.work_dir.join("runner");
            std::fs::create_dir_all(&dir)?;
            let program = dir.join("rosela-updater");
            let _ = std::fs::remove_file(&program);
            // Not `current_exe`: an update that went back has replaced the
            // file, and this one still runs without a name.
            std::fs::copy("/proc/self/exe", &program).context("copying the runner")?;
            let _ = output("systemctl", &["reset-failed", RUNNER]).await;
            let unit = format!("--unit={RUNNER}");
            let program = program.display().to_string();
            let passed_on = passed_on("setenv");
            let mut args: Vec<&str> = vec![
                &unit,
                "--collect",
                "--quiet",
                "--description=Rosela-SIMRS update",
                "--property=UMask=0022",
            ];
            args.extend(passed_on.iter().map(String::as_str));
            args.extend([&program, "run", "--kind=native"]);
            output("systemd-run", &args).await?;
        }
        Kind::Compose => {
            let own = Container::own().await?;
            let _ = output("docker", &["rm", "--force", RUNNER]).await;
            let args = own.runner_args()?;
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            output("docker", &args).await?;
        }
    }
    Ok(())
}

/// Whether the process that carries out an update is there.
pub async fn runner_alive(settings: &Settings) -> bool {
    match settings.kind {
        Kind::Native => output("systemctl", &["is-active", RUNNER])
            .await
            .is_ok_and(|s| s == "active" || s == "activating"),
        Kind::Compose => output(
            "docker",
            &["inspect", "--format", "{{.State.Running}}", RUNNER],
        )
        .await
        .is_ok_and(|s| s == "true"),
    }
}

/// The agent's own container, as Docker describes it. From it come the
/// Compose project, its folder on the host and the volumes to hand on.
struct Container(serde_json::Value);

impl Container {
    async fn own() -> anyhow::Result<Self> {
        let id =
            std::fs::read_to_string("/etc/hostname").context("reading the container's name")?;
        let text = output("docker", &["inspect", "--type=container", id.trim()]).await?;
        let mut list: Vec<serde_json::Value> = serde_json::from_str(&text)?;
        Ok(Self(
            list.pop().context("the container is not known to Docker")?,
        ))
    }

    fn label(&self, name: &str) -> anyhow::Result<&str> {
        self.0["Config"]["Labels"][format!("com.docker.compose.{name}")]
            .as_str()
            .filter(|v| !v.is_empty())
            .with_context(|| format!("the agent was not started by Docker Compose ({name})"))
    }

    fn mount(&self, destination: &str) -> anyhow::Result<&str> {
        self.0["Mounts"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|m| m["Destination"] == destination)
            .and_then(|m| match m["Type"].as_str() {
                Some("volume") => m["Name"].as_str(),
                _ => m["Source"].as_str(),
            })
            .with_context(|| format!("nothing is mounted at {destination}"))
    }

    /// `docker run ...` for the runner. Compose resolves relative paths in
    /// its files against a folder on the host, so that folder is mounted at
    /// the same path.
    fn runner_args(&self) -> anyhow::Result<Vec<String>> {
        let project = self.label("project")?;
        let dir = self.label("project.working_dir")?;
        let files = self.label("project.config_files")?;
        let env_file = self
            .label("project.environment_file")
            .map_or_else(|_| format!("{dir}/.env"), str::to_owned);
        let image = self.0["Image"].as_str().context("no image")?;
        let socket = self.mount("/var/run/docker.sock")?;
        let state = self.mount("/var/lib/rosela-updater")?;
        let mut args: Vec<String> = ["run", "--detach", "--rm", "--name", RUNNER]
            .map(String::from)
            .to_vec();
        args.push("--network".into());
        args.push(format!("{project}_default"));
        let mut folders = vec![dir.to_owned()];
        for file in files.split(',').chain(env_file.split(',')) {
            let parent = Path::new(file)
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            if !parent.is_empty() && !folders.iter().any(|f| Path::new(&parent).starts_with(f)) {
                folders.push(parent);
            }
        }
        for folder in &folders {
            args.push("--volume".into());
            args.push(format!("{folder}:{folder}"));
        }
        for volume in [
            format!("{socket}:/var/run/docker.sock"),
            format!("{state}:/var/lib/rosela-updater"),
        ] {
            args.push("--volume".into());
            args.push(volume);
        }
        for (key, value) in [
            ("ROSELA_COMPOSE_PROJECT", project),
            ("ROSELA_COMPOSE_DIR", dir),
            ("ROSELA_COMPOSE_FILES", files),
            ("ROSELA_COMPOSE_ENV", &env_file),
        ] {
            args.push("--env".into());
            args.push(format!("{key}={value}"));
        }
        args.extend(passed_on("env"));
        args.push(image.to_owned());
        args.extend(["run".into(), "--kind=compose".into()]);
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_runner_gets_the_projects_folder_at_the_same_path() {
        let own = Container(serde_json::json!({
            "Image": "sha256:abc",
            "Config": { "Labels": {
                "com.docker.compose.project": "rosela",
                "com.docker.compose.project.working_dir": "/srv/rosela/infra",
                "com.docker.compose.project.config_files":
                    "/srv/rosela/infra/compose.yaml,/etc/rosela/extra.yaml",
                "com.docker.compose.project.environment_file": "/srv/rosela/infra/.env",
            }},
            "Mounts": [
                { "Type": "bind", "Source": "/run/user/1000/docker.sock", "Destination": "/var/run/docker.sock" },
                { "Type": "volume", "Name": "rosela_updaterstate", "Source": "/x", "Destination": "/var/lib/rosela-updater" },
            ],
        }));
        let args = own.runner_args().unwrap().join(" ");
        for part in [
            "--network rosela_default",
            "--volume /srv/rosela/infra:/srv/rosela/infra",
            "--volume /etc/rosela:/etc/rosela",
            "--volume /run/user/1000/docker.sock:/var/run/docker.sock",
            "--volume rosela_updaterstate:/var/lib/rosela-updater",
            "sha256:abc run --kind=compose",
        ] {
            assert!(args.contains(part), "{part} in {args}");
        }
        assert!(Container(serde_json::json!({})).runner_args().is_err());
    }
}
