// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the agent refuses before it starts anything.
#![allow(clippy::unwrap_used)]

use rosela_release::agent::{Kind, MAX_DELAY_MINUTES, Reply, Request, codes};
use rosela_release::{Feed, Version};
use rosela_updater::Settings;
use rosela_updater::serve::Agent;

fn agent(name: &str, key: bool) -> Agent {
    let dir = std::env::temp_dir().join(format!("rosela-agent-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Agent::new(Settings {
        kind: Kind::Native,
        state_dir: dir.join("state"),
        work_dir: dir.join("work"),
        // Nothing listens there.
        feed: Feed::new("http://127.0.0.1:1"),
        public_key: key.then(|| "key".into()),
        version: Version::new(0, 2, 0),
    })
    .unwrap()
}

async fn refusal(agent: &Agent, request: Request) -> String {
    match agent.answer(request).await {
        Reply::Refused { code, .. } => code,
        Reply::Status(s) => panic!("not refused: {s:?}"),
    }
}

fn start(version: &str, delay_minutes: u32) -> Request {
    Request::Start {
        version: Version::parse(version).unwrap(),
        delay_minutes,
    }
}

#[tokio::test]
async fn only_a_newer_version_can_be_asked_for() {
    let a = agent("versions", true);
    assert_eq!(refusal(&a, start("0.2.0", 0)).await, codes::NOT_NEWER);
    assert_eq!(refusal(&a, start("0.1.9", 0)).await, codes::NOT_NEWER);
    assert_eq!(
        refusal(&a, start("0.3.0", MAX_DELAY_MINUTES + 1)).await,
        codes::BAD_DELAY
    );
    // Newer, but not what the agent itself has found.
    assert_eq!(refusal(&a, start("0.3.0", 0)).await, codes::NOT_OFFERED);
    assert_eq!(refusal(&a, Request::Cancel {}).await, codes::TOO_LATE);
    assert!(matches!(a.answer(Request::Status {}).await, Reply::Status(s) if s.job.is_none()));
}

#[tokio::test]
async fn a_build_without_the_release_key_installs_nothing() {
    let a = agent("no-key", false);
    assert_eq!(refusal(&a, start("0.3.0", 0)).await, codes::NO_KEY);
    assert_eq!(refusal(&a, Request::Check {}).await, codes::NO_KEY);
}

#[tokio::test]
async fn an_unreachable_feed_is_said_so() {
    let a = agent("offline", true);
    assert_eq!(refusal(&a, Request::Check {}).await, codes::NETWORK);
}
