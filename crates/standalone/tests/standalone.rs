// SPDX-License-Identifier: AGPL-3.0-or-later
//! Backups without a server, and the whole single-PC server when a
//! PostgreSQL 17 build is available (`ROSELA_TEST_POSTGRES_BIN`, the folder
//! with initdb, pg_ctl and postgres; PostgreSQL refuses to run as root).
#![allow(clippy::unwrap_used)]

use rosela_standalone::{Installation, Options, Server, backup};
use std::path::PathBuf;

#[test]
fn backup_and_restore_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("postgres");
    std::fs::create_dir_all(data.join("base/1")).unwrap();
    std::fs::write(data.join("PG_VERSION"), "17\n").unwrap();
    std::fs::write(data.join("base/1/table"), b"rows").unwrap();
    let secrets = dir.path().join("secrets.json");
    std::fs::write(&secrets, b"{\"k\":1}").unwrap();
    let backups = dir.path().join("backups");

    let first = backup::create(&data, &secrets, &backups, 2).unwrap();
    assert!(first.size_bytes > 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // The backup carries the secrets: other users of the computer must
        // not be able to read it, whatever the umask.
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&first.path), 0o600);
        assert_eq!(mode(&backups), 0o700);
    }
    // A running server's lock file makes a cold copy impossible.
    std::fs::write(data.join("postmaster.pid"), b"1").unwrap();
    assert!(backup::create(&data, &secrets, &backups, 2).is_err());
    std::fs::remove_file(data.join("postmaster.pid")).unwrap();

    // Only the newest `keep` backups stay.
    backup::create(&data, &secrets, &backups, 2).unwrap();
    backup::create(&data, &secrets, &backups, 2).unwrap();
    assert_eq!(backup::list(&backups).unwrap().len(), 2);
    let newest = backup::list(&backups).unwrap().remove(0);

    std::fs::write(data.join("base/1/table"), b"changed").unwrap();
    std::fs::write(&secrets, b"{\"k\":2}").unwrap();
    backup::restore(&newest.path, &data, &secrets).unwrap();
    assert_eq!(std::fs::read(data.join("base/1/table")).unwrap(), b"rows");
    assert_eq!(std::fs::read(&secrets).unwrap(), b"{\"k\":1}");
    // The replaced data is kept aside.
    assert_eq!(
        std::fs::read(dir.path().join("postgres.before-restore/base/1/table")).unwrap(),
        b"changed"
    );
}

#[test]
fn restore_refuses_a_file_that_is_not_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("rosela-backup-x.tar.gz");
    std::fs::write(&file, b"not an archive").unwrap();
    let data = dir.path().join("postgres");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("PG_VERSION"), "17\n").unwrap();
    let secrets = dir.path().join("secrets.json");
    std::fs::write(&secrets, b"{}").unwrap();
    assert!(backup::restore(&file, &data, &secrets).is_err());
    // Nothing was touched.
    assert!(data.join("PG_VERSION").is_file());
}

#[tokio::test]
async fn server_starts_migrates_and_backs_up() {
    let Ok(bin) = std::env::var("ROSELA_TEST_POSTGRES_BIN") else {
        eprintln!("ROSELA_TEST_POSTGRES_BIN not set: skipped");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let options = || Options {
        data_dir: dir.path().to_path_buf(),
        postgres_bin: PathBuf::from(&bin),
        allowed_origins: vec!["tauri://localhost".into()],
        api_listener: None,
    };
    let server = Server::start(options()).await.unwrap();
    assert!(server.needs_setup().await);
    assert!(!server.setup_token().is_empty());
    let info = server.backup_now().await.unwrap();
    assert!(info.size_bytes > 0);
    // The API answers after PostgreSQL restarted for the backup.
    assert!(server.needs_setup().await);
    let installation: Installation = server.stop().await.unwrap();
    assert!(!installation.postgres.running());

    // A second start reuses the cluster and its secrets.
    let again = Server::start(options()).await.unwrap();
    assert!(again.needs_setup().await);
    again.stop().await.unwrap();
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// As installed on Windows: PostgreSQL under a folder with spaces, given as
/// a canonical path, which on Windows carries the `\\?\` prefix the way
/// Tauri's resource folder does, and a data folder with spaces too.
#[tokio::test]
async fn server_starts_from_folders_with_spaces() {
    let Ok(bin) = std::env::var("ROSELA_TEST_POSTGRES_BIN") else {
        eprintln!("ROSELA_TEST_POSTGRES_BIN not set: skipped");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let bundle = PathBuf::from(&bin).parent().unwrap().to_path_buf();
    let installed = dir
        .path()
        .join("Program Files")
        .join("Rosela-SIMRS")
        .join("postgres");
    copy_dir(&bundle, &installed);
    let postgres_bin = std::fs::canonicalize(installed.join("bin")).unwrap();
    let data_dir = dir.path().join("App Data").join("Rosela SIMRS");
    std::fs::create_dir_all(&data_dir).unwrap();
    let data_dir = std::fs::canonicalize(data_dir).unwrap();

    let server = Server::start(Options {
        data_dir,
        postgres_bin,
        allowed_origins: vec!["tauri://localhost".into()],
        api_listener: None,
    })
    .await
    .unwrap();
    assert!(server.needs_setup().await);
    let installation: Installation = server.stop().await.unwrap();
    assert!(!installation.postgres.running());
}
