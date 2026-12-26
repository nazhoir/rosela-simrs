// SPDX-License-Identifier: AGPL-3.0-or-later
//! Backups of the single-PC installation. The bundled PostgreSQL has no
//! `pg_dump`, so a backup is a copy of the stopped data directory (a "cold"
//! backup, always consistent) together with the secrets file, in one
//! `.tar.gz`. The app takes one before starting the server when the last
//! is older than a day, and on request with a short restart.

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use time::OffsetDateTime;
use time::macros::format_description;

const PREFIX: &str = "rosela-backup-";
const SUFFIX: &str = ".tar.gz";
const MANIFEST: &str = "manifest.json";
const FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub file_name: String,
    pub path: PathBuf,
    /// Seconds since 1970 (UTC).
    pub created_at: i64,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    format: u32,
    app_version: String,
    created_at: i64,
    postgres_major: String,
}

/// Files of a data directory that belong to a running server only.
fn skip(relative: &Path) -> bool {
    matches!(
        relative.to_str(),
        Some("postmaster.pid" | "postmaster.opts")
    )
}

fn add_dir(
    builder: &mut tar::Builder<flate2::write::GzEncoder<File>>,
    root: &Path,
    dir: &Path,
    prefix: &Path,
) -> anyhow::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let relative = path.strip_prefix(root)?;
        if skip(relative) {
            continue;
        }
        let name = prefix.join(relative);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            builder.append_dir(&name, &path)?;
            add_dir(builder, root, &path, prefix)?;
        } else if kind.is_file() {
            builder.append_path_with_name(&path, &name)?;
        }
    }
    Ok(())
}

/// Creates the backup folder (and missing parents) readable by the user
/// only. A folder that already exists, such as one the user picked on a USB
/// disk, keeps its permissions; the backup file itself is private anyway.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// Creates a backup file that only the user can read: it carries the
/// secrets file (database passwords, data key) and every patient record.
fn create_private_file(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    // On Windows the file takes the folder's permissions; the default
    // folder is in the user's own profile.
    options.open(path)
}

fn stamp(at: OffsetDateTime) -> String {
    at.format(format_description!(
        "[year][month][day]-[hour][minute][second]Z"
    ))
    .unwrap_or_else(|_| at.unix_timestamp().to_string())
}

/// Archives the stopped data directory and the secrets file into
/// `backup_dir`, then keeps only the newest `keep` backups.
pub fn create(
    data_dir: &Path,
    secrets_file: &Path,
    backup_dir: &Path,
    keep: usize,
) -> anyhow::Result<BackupInfo> {
    if data_dir.join("postmaster.pid").exists() {
        bail!("PostgreSQL must be stopped before a backup");
    }
    create_private_dir(backup_dir).with_context(|| format!("creating {}", backup_dir.display()))?;
    let now = OffsetDateTime::now_utc();
    let mut file_name = format!("{PREFIX}{}{SUFFIX}", stamp(now));
    let mut n = 1;
    while backup_dir.join(&file_name).exists() {
        n += 1;
        file_name = format!("{PREFIX}{}-{n}{SUFFIX}", stamp(now));
    }
    let final_path = backup_dir.join(&file_name);
    let partial = backup_dir.join(format!("{file_name}.partial"));
    let result = (|| -> anyhow::Result<()> {
        let file = create_private_file(&partial)?;
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut builder = tar::Builder::new(gz);
        builder.follow_symlinks(false);
        let manifest = Manifest {
            format: FORMAT,
            app_version: rosela_app::VERSION.to_string(),
            created_at: now.unix_timestamp(),
            postgres_major: std::fs::read_to_string(data_dir.join("PG_VERSION"))
                .unwrap_or_default()
                .trim()
                .to_string(),
        };
        let bytes = serde_json::to_vec_pretty(&manifest)?;
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o600);
        header.set_mtime(now.unix_timestamp().max(0) as u64);
        header.set_cksum();
        builder.append_data(&mut header, MANIFEST, bytes.as_slice())?;
        builder.append_path_with_name(secrets_file, "secrets.json")?;
        builder.append_dir("postgres", data_dir)?;
        add_dir(&mut builder, data_dir, data_dir, Path::new("postgres"))?;
        let gz = builder.into_inner()?;
        let file = gz.finish()?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = std::fs::remove_file(&partial);
        return Err(err.context("writing the backup"));
    }
    std::fs::rename(&partial, &final_path)?;
    prune(backup_dir, keep)?;
    let size_bytes = std::fs::metadata(&final_path)?.len();
    tracing::info!(path = %final_path.display(), size_bytes, "backup created");
    Ok(BackupInfo {
        file_name,
        path: final_path,
        created_at: now.unix_timestamp(),
        size_bytes,
    })
}

/// Backups in `dir`, newest first.
pub fn list(dir: &Path) -> anyhow::Result<Vec<BackupInfo>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry?;
        let file_name = entry.file_name().to_string_lossy().to_string();
        if !(file_name.starts_with(PREFIX) && file_name.ends_with(SUFFIX)) {
            continue;
        }
        let meta = entry.metadata()?;
        if !meta.is_file() {
            continue;
        }
        let created_at = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        out.push(BackupInfo {
            file_name,
            path: entry.path(),
            created_at,
            size_bytes: meta.len(),
        });
    }
    // Names carry the UTC time, so they sort like the creation time.
    out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    Ok(out)
}

/// How long ago the newest backup in `dir` was made.
pub fn newest_age(dir: &Path) -> Option<Duration> {
    let newest = list(dir).ok()?.into_iter().next()?;
    let made = SystemTime::UNIX_EPOCH + Duration::from_secs(newest.created_at.max(0) as u64);
    Some(SystemTime::now().duration_since(made).unwrap_or_default())
}

fn prune(dir: &Path, keep: usize) -> anyhow::Result<()> {
    for old in list(dir)?.into_iter().skip(keep.max(1)) {
        std::fs::remove_file(&old.path)
            .with_context(|| format!("removing old backup {}", old.path.display()))?;
        tracing::info!(path = %old.path.display(), "old backup removed");
    }
    Ok(())
}

/// Replaces the stopped data directory and the secrets file with those of
/// `archive`. The replaced ones are kept next to them, named
/// `*.before-restore`, until the next restore.
pub fn restore(archive: &Path, data_dir: &Path, secrets_file: &Path) -> anyhow::Result<()> {
    if data_dir.join("postmaster.pid").exists() {
        bail!("PostgreSQL must be stopped before a restore");
    }
    let parent = data_dir.parent().context("data directory has no parent")?;
    let staging = parent.join("restore.staging");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;
    let unpacked = (|| -> anyhow::Result<()> {
        let file = File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        tar.set_preserve_permissions(true);
        // `unpack` refuses entries that would land outside `staging`.
        tar.unpack(&staging).context("unpacking the backup")?;
        let manifest: Manifest = serde_json::from_slice(
            &std::fs::read(staging.join(MANIFEST)).context("the file is not a Rosela backup")?,
        )
        .context("the backup's manifest is not readable")?;
        if manifest.format != FORMAT {
            bail!("backup format {} is not supported", manifest.format);
        }
        if !staging.join("postgres").join("PG_VERSION").is_file()
            || !staging.join("secrets.json").is_file()
        {
            bail!("the backup is incomplete");
        }
        Ok(())
    })();
    if let Err(err) = unpacked {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(err);
    }
    let old_data = with_suffix(data_dir, ".before-restore");
    let old_secrets = with_suffix(secrets_file, ".before-restore");
    let _ = std::fs::remove_dir_all(&old_data);
    let _ = std::fs::remove_file(&old_secrets);
    if data_dir.exists() {
        std::fs::rename(data_dir, &old_data).context("moving the current data aside")?;
    }
    if secrets_file.exists() {
        std::fs::rename(secrets_file, &old_secrets).context("moving the current secrets aside")?;
    }
    std::fs::rename(staging.join("postgres"), data_dir)
        .context("putting the restored data in place")?;
    std::fs::rename(staging.join("secrets.json"), secrets_file)
        .context("putting the restored secrets in place")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // PostgreSQL refuses a data directory that others can read.
        std::fs::set_permissions(data_dir, std::fs::Permissions::from_mode(0o700))?;
        std::fs::set_permissions(secrets_file, std::fs::Permissions::from_mode(0o600))?;
    }
    let _ = std::fs::remove_dir_all(&staging);
    tracing::info!(archive = %archive.display(), "backup restored");
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}
