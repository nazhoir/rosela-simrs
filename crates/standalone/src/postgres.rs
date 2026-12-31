// SPDX-License-Identifier: AGPL-3.0-or-later
//! The PostgreSQL server of the single-PC mode: the binaries that ship with
//! the desktop app (`initdb`, `pg_ctl`, `postgres`), a data directory in the
//! user's own profile, and a loopback port chosen at each start.

use anyhow::{Context, bail};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The schema owner, a superuser of this private cluster only.
pub const OWNER: &str = "rosela_owner";
/// The login role the API and worker use (see `ensure_runtime_login`).
pub const RUNTIME: &str = "rosela_app";
pub const DATABASE: &str = "rosela";

/// Settings written at each start, included from `postgresql.conf`.
const SETTINGS_FILE: &str = "rosela.conf";

#[derive(Debug, Clone)]
pub struct Postgres {
    bin_dir: PathBuf,
    data_dir: PathBuf,
    log_file: PathBuf,
}

/// A port on 127.0.0.1 that was free a moment ago.
pub fn free_port() -> std::io::Result<u16> {
    let listener = TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))?;
    Ok(listener.local_addr()?.port())
}

/// The path without the Windows `\\?\` (verbatim) prefix where it is not
/// needed. Tauri's resource folder comes with it, and PostgreSQL cannot use
/// such paths: initdb then does not find `postgres.exe` next to itself.
/// Other systems' paths are returned unchanged.
fn plain_path(path: PathBuf) -> PathBuf {
    dunce::simplified(&path).to_path_buf()
}

fn exe(dir: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{name}.exe"))
    } else {
        dir.join(name)
    }
}

fn command(program: PathBuf) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    cmd.stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window pops up over the app.
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

fn describe(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout);
    if text.is_empty() {
        text = stdout.trim().to_string();
    }
    text
}

impl Postgres {
    pub fn new(bin_dir: PathBuf, data_dir: PathBuf, log_file: PathBuf) -> Self {
        Self {
            bin_dir: plain_path(bin_dir),
            data_dir: plain_path(data_dir),
            log_file: plain_path(log_file),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// True when the data directory holds a cluster.
    pub fn initialized(&self) -> bool {
        self.data_dir.join("PG_VERSION").is_file()
    }

    /// Checks that the bundled binaries are there.
    pub fn check_binaries(&self) -> anyhow::Result<()> {
        for name in ["initdb", "pg_ctl", "postgres"] {
            let path = exe(&self.bin_dir, name);
            if !path.is_file() {
                bail!(
                    "PostgreSQL binary {} is missing; the app was built without the bundled PostgreSQL",
                    path.display()
                );
            }
        }
        Ok(())
    }

    /// Creates the cluster with the owner's password. Sorting follows the
    /// ICU root locale where the binaries have ICU, otherwise C.UTF-8.
    pub fn init(&self, owner_password: &str) -> anyhow::Result<()> {
        self.check_binaries()?;
        if self.initialized() {
            return Ok(());
        }
        let parent = self
            .data_dir
            .parent()
            .context("data directory has no parent")?;
        std::fs::create_dir_all(parent)?;
        let pwfile = parent.join(".initdb-password");
        write_private(&pwfile, owner_password.as_bytes())?;
        let attempts: [&[&str]; 3] = [
            &["--locale-provider=icu", "--icu-locale=und", "--locale=C"],
            &[
                "--locale-provider=builtin",
                "--builtin-locale=C.UTF-8",
                "--locale=C",
            ],
            &["--no-locale"],
        ];
        let mut last_error = String::new();
        let mut done = false;
        for locale in attempts {
            // initdb refuses a directory that is not empty.
            let _ = std::fs::remove_dir_all(&self.data_dir);
            let output = command(exe(&self.bin_dir, "initdb"))
                .arg("-D")
                .arg(&self.data_dir)
                .arg("-U")
                .arg(OWNER)
                .arg(format!("--pwfile={}", pwfile.display()))
                .args(["--auth=scram-sha-256", "--encoding=UTF8"])
                .args(locale)
                .output()
                .context("running initdb")?;
            if output.status.success() {
                done = true;
                break;
            }
            last_error = describe(&output);
            tracing::warn!(?locale, error = %last_error, "initdb failed; trying the next locale");
        }
        let _ = std::fs::remove_file(&pwfile);
        if !done {
            let _ = std::fs::remove_dir_all(&self.data_dir);
            bail!("initdb failed: {last_error}");
        }
        let conf = self.data_dir.join("postgresql.conf");
        let mut text = std::fs::read_to_string(&conf).context("reading postgresql.conf")?;
        text.push_str(&format!(
            "\n# Rosela-SIMRS single-PC mode: rewritten at each start.\ninclude_if_exists = '{SETTINGS_FILE}'\n"
        ));
        std::fs::write(&conf, text).context("writing postgresql.conf")?;
        tracing::info!(dir = %self.data_dir.display(), "PostgreSQL cluster created");
        Ok(())
    }

    fn write_settings(&self, port: u16) -> anyhow::Result<()> {
        // Only this computer may connect; no Unix socket, so nothing depends
        // on a socket directory that the user may not be able to write.
        let text = format!(
            "listen_addresses = '127.0.0.1'\n\
             port = {port}\n\
             unix_socket_directories = ''\n\
             max_connections = 40\n\
             shared_buffers = '128MB'\n\
             password_encryption = 'scram-sha-256'\n\
             log_min_messages = warning\n"
        );
        std::fs::write(self.data_dir.join(SETTINGS_FILE), text).context("writing rosela.conf")
    }

    fn pg_ctl(&self) -> Command {
        let mut cmd = command(exe(&self.bin_dir, "pg_ctl"));
        cmd.arg("-D").arg(&self.data_dir);
        cmd
    }

    /// True when a server runs on this data directory (also one left over
    /// by an app that did not close cleanly).
    pub fn running(&self) -> bool {
        self.pg_ctl()
            .arg("status")
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// Starts the server on `port` and waits until it accepts connections.
    pub fn start(&self, port: u16) -> anyhow::Result<()> {
        if self.running() {
            // Left over from a run that ended without stopping it.
            tracing::warn!(
                "a PostgreSQL server is still running on the data directory; restarting it"
            );
            self.stop()?;
        }
        self.write_settings(port)?;
        if let Some(dir) = self.log_file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // pg_ctl's own messages go to a file, not to a pipe: on Windows the
        // server it starts inherits pg_ctl's handles, so a pipe would stay
        // open as long as PostgreSQL runs and reading it would never end.
        let messages = self.log_file.with_file_name("pg_ctl-start.log");
        let file = std::fs::File::create(&messages).context("creating pg_ctl-start.log")?;
        let status = self
            .pg_ctl()
            .arg("-l")
            .arg(&self.log_file)
            .args(["-w", "-t", "90", "start"])
            .stdout(file.try_clone()?)
            .stderr(file)
            .status()
            .context("running pg_ctl start")?;
        if !status.success() {
            bail!(
                "PostgreSQL did not start: {}\n{}",
                tail(&messages, 20),
                tail(&self.log_file, 20)
            );
        }
        tracing::info!(port, "PostgreSQL started");
        Ok(())
    }

    /// Stops the server, letting running statements finish quickly.
    pub fn stop(&self) -> anyhow::Result<()> {
        if !self.running() {
            return Ok(());
        }
        let output = self
            .pg_ctl()
            .args(["-m", "fast", "-w", "-t", "60", "stop"])
            .output()
            .context("running pg_ctl stop")?;
        if !output.status.success() {
            bail!("PostgreSQL did not stop: {}", describe(&output));
        }
        tracing::info!("PostgreSQL stopped");
        Ok(())
    }
}

/// The last lines of a log file, for error messages.
pub fn tail(path: &Path, lines: usize) -> String {
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// Writes a file that only the current user may read.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }
    #[cfg(not(unix))]
    {
        // The user's profile folder is private to the user on Windows.
        std::fs::write(path, bytes)
    }
}
