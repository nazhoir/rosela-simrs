// SPDX-License-Identifier: AGPL-3.0-or-later
//! One update from the backup on, with a script that writes down what it is
//! asked to do instead of doing it, and a small server in place of the API
//! and the web app. Downloads and real steps are covered by
//! scripts/update-smoke-test.sh.
#![allow(clippy::unwrap_used)]

use axum::{Json, Router, routing::get};
use rosela_release::agent::{Job, Kind, Phase, codes};
use rosela_release::{Feed, Version};
use rosela_updater::Settings;
use rosela_updater::run::{Health, Runner};
use rosela_updater::store::{Record, Store};
use std::path::PathBuf;
use std::time::Duration;

/// Fails on the verb in the file `fail`; "migrate" changes the schema and
/// "restore-database" puts it back.
const SCRIPT: &str = r#"
cd "$(dirname "$ROSELA_NEW")/.." || exit 1
echo "$*" >>calls
if [ "$1" = "$(cat fail 2>/dev/null)" ]; then
	echo "something broke" >&2
	echo "rosela-error: disk_full" >&2
	exit 1
fi
case "$1" in
schema) cat schema ;;
mark) echo "2027-01-01 01:02:03+07" ;;
migrate) echo 2 >schema ;;
restore-database) echo 1 >schema ;;
install) echo "rosela-warning: caddyfile_kept" >&2 ;;
esac
"#;

struct Bench {
    dir: PathBuf,
    settings: Settings,
    store: Store,
    health: Health,
}

impl Bench {
    /// `running` is the version that the API says it is.
    async fn new(name: &str, running: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("rosela-updater-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let scripts = dir.join("release/infra/update");
        std::fs::create_dir_all(&scripts).unwrap();
        std::fs::write(scripts.join("native.sh"), SCRIPT).unwrap();
        std::fs::write(dir.join("schema"), "1\n").unwrap();
        let body = serde_json::json!({ "status": "ok", "version": running });
        let app = Router::new()
            .route("/api/v1/health", get(move || async { Json(body) }))
            .route("/login", get(|| async { "ok" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let settings = Settings {
            kind: Kind::Native,
            state_dir: dir.join("state"),
            work_dir: dir.clone(),
            feed: Feed::new("http://127.0.0.1:1"),
            public_key: None,
            version: Version::new(0, 1, 0),
        };
        Self {
            store: Store::new(&settings.state_dir).unwrap(),
            settings,
            health: Health {
                api: url.clone(),
                web: url,
                wait: Duration::from_millis(100),
            },
            dir,
        }
    }

    fn fail(&self, verb: &str) {
        std::fs::write(self.dir.join("fail"), verb).unwrap();
    }

    async fn run_from(&self, phase: Phase) -> Record {
        let now = rosela_updater::now();
        self.store
            .save_record(&Record {
                job: Job {
                    from: Version::new(0, 1, 0),
                    to: Version::new(0, 2, 0),
                    phase,
                    failed_in: None,
                    progress: None,
                    planned_at: now,
                    started_at: now,
                    finished_at: None,
                    error: None,
                    detail: None,
                    warnings: vec![],
                },
                restore_target: None,
                schema: None,
                committed: false,
            })
            .unwrap();
        let ended = Runner::new(self.settings.clone(), self.health.clone())
            .unwrap()
            .run()
            .await;
        let record = self.store.record().unwrap();
        assert_eq!(record.job.phase, ended);
        assert!(record.job.finished_at.is_some());
        record
    }

    fn calls(&self) -> String {
        let calls = std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default();
        calls.lines().collect::<Vec<_>>().join(" ")
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn users_are_let_in_only_after_the_new_version_answers() {
    let b = Bench::new("good", "0.2.0").await;
    let r = b.run_from(Phase::Waiting).await;
    assert_eq!(r.job.phase, Phase::Done);
    assert!(r.committed);
    assert_eq!(r.job.warnings, [codes::CADDYFILE_KEPT]);
    assert_eq!(
        b.calls(),
        "backup stop schema mark install migrate start-core before-open open background"
    );
}

#[tokio::test]
async fn a_version_that_does_not_answer_is_taken_back_with_its_migrations() {
    // The API still says 0.1.0: for the new version that is a failure, and
    // for the old one, after going back, it is right.
    let b = Bench::new("unhealthy", "0.1.0").await;
    let r = b.run_from(Phase::BackingUp).await;
    assert_eq!(r.job.phase, Phase::RolledBack);
    assert_eq!(r.job.failed_in, Some(Phase::Starting));
    assert_eq!(r.job.error.as_deref(), Some(codes::NOT_HEALTHY));
    assert_eq!(
        b.calls(),
        "backup stop schema mark install migrate start-core \
         stop restore-files start-database schema \
         restore-database 2027-01-01 01:02:03+07 schema start-old"
    );
}

#[tokio::test]
async fn an_unchanged_database_is_not_restored() {
    let b = Bench::new("install", "0.1.0").await;
    b.fail("install");
    let r = b.run_from(Phase::BackingUp).await;
    assert_eq!(r.job.phase, Phase::RolledBack);
    assert_eq!(r.job.error.as_deref(), Some(codes::DISK_FULL));
    assert_eq!(r.job.detail.as_deref(), Some("something broke"));
    assert!(!b.calls().contains("restore-database"), "{}", b.calls());
}

#[tokio::test]
async fn without_a_backup_nothing_is_stopped() {
    let b = Bench::new("backup", "0.1.0").await;
    b.fail("backup");
    let r = b.run_from(Phase::BackingUp).await;
    assert_eq!(r.job.phase, Phase::Failed);
    assert_eq!(b.calls(), "backup");
}

#[tokio::test]
async fn calling_off_works_until_the_stop() {
    let b = Bench::new("cancel", "0.1.0").await;
    b.store.request_cancel().unwrap();
    assert_eq!(
        b.run_from(Phase::BackingUp).await.job.phase,
        Phase::Cancelled
    );
    assert_eq!(b.calls(), "");
}

#[tokio::test]
async fn once_users_are_in_nothing_is_taken_back() {
    let b = Bench::new("open", "0.2.0").await;
    b.fail("background");
    let r = b.run_from(Phase::Starting).await;
    assert_eq!(r.job.phase, Phase::Done);
    assert_eq!(r.job.warnings, [codes::BACKGROUND_FAILED]);
    assert!(!b.calls().contains("restore"), "{}", b.calls());
}

#[tokio::test]
async fn a_failed_way_back_asks_for_help() {
    let b = Bench::new("broken", "0.1.0").await;
    b.fail("restore-database");
    let r = b.run_from(Phase::BackingUp).await;
    assert_eq!(r.job.phase, Phase::Broken);
    // Why the update failed stays the reason.
    assert_eq!(r.job.error.as_deref(), Some(codes::NOT_HEALTHY));
    assert!(r.job.detail.unwrap().contains("something broke"));
}
