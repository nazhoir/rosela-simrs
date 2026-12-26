// SPDX-License-Identifier: AGPL-3.0-or-later
//! The store through the Redis client the API uses.
#![allow(clippy::unwrap_used)]

use futures_util::StreamExt;
use redis::AsyncCommands;
use rosela_local_kv::LocalKv;
use std::time::Duration;

async fn start(password: Option<&str>) -> (LocalKv, redis::Client) {
    let kv = LocalKv::start("127.0.0.1:0".parse().unwrap(), password.map(Into::into))
        .await
        .unwrap();
    let client = redis::Client::open(kv.url()).unwrap();
    (kv, client)
}

#[tokio::test]
async fn needs_the_password() {
    let (kv, _) = start(Some("s3cr3t/with:chars")).await;
    let wrong = redis::Client::open(format!("redis://{}/", kv.addr())).unwrap();
    let mut conn = wrong.get_multiplexed_async_connection().await.unwrap();
    let res: redis::RedisResult<Option<String>> = conn.get("k").await;
    assert_eq!(res.unwrap_err().code(), Some("NOAUTH"));

    let right = redis::Client::open(kv.url()).unwrap();
    let mut conn = redis::aio::ConnectionManager::new(right).await.unwrap();
    let _: () = conn.set("k", "v").await.unwrap();
    let v: Option<String> = conn.get("k").await.unwrap();
    assert_eq!(v.as_deref(), Some("v"));
}

#[tokio::test]
async fn atomic_pipeline_returns_results() {
    let (_kv, client) = start(Some("pw")).await;
    let mut conn = redis::aio::ConnectionManager::new(client).await.unwrap();
    let (count,): (u64,) = redis::pipe()
        .atomic()
        .incr("rl", 1u64)
        .expire("rl", 60)
        .arg("NX")
        .ignore()
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(count, 1);
    let ttl: i64 = conn.ttl("rl").await.unwrap();
    assert_eq!(ttl, 60);

    redis::pipe()
        .atomic()
        .hset_multiple("h", &[("a", "1"), ("b", "2")])
        .ignore()
        .sadd("s", "x")
        .ignore()
        .set_ex("t", "v", 30)
        .ignore()
        .query_async::<()>(&mut conn)
        .await
        .unwrap();
    let map: std::collections::HashMap<String, String> = conn.hgetall("h").await.unwrap();
    assert_eq!(map.len(), 2);
    let n: i64 = conn.hincr("h", "a", 4).await.unwrap();
    assert_eq!(n, 5);
    let members: Vec<String> = conn.smembers("s").await.unwrap();
    assert_eq!(members, ["x"]);
    let taken: Option<String> = redis::cmd("GETDEL")
        .arg("t")
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(taken.as_deref(), Some("v"));
    let gone: bool = conn.exists("t").await.unwrap();
    assert!(!gone);
}

#[tokio::test]
async fn publish_reaches_subscribers() {
    let (_kv, client) = start(Some("pw")).await;
    let mut pubsub = client.get_async_pubsub().await.unwrap();
    pubsub.subscribe("room").await.unwrap();
    let mut conn = redis::aio::ConnectionManager::new(client.clone())
        .await
        .unwrap();
    let receivers: i64 = conn.publish("room", "hello").await.unwrap();
    assert_eq!(receivers, 1);
    let mut stream = pubsub.on_message();
    let msg = tokio::time::timeout(Duration::from_secs(2), stream.next())
        .await
        .unwrap()
        .unwrap();
    let payload: String = msg.get_payload().unwrap();
    assert_eq!(payload, "hello");
}

#[tokio::test]
async fn blocked_group_read_wakes_on_new_job() {
    let (_kv, client) = start(None).await;
    let mut reader = redis::aio::ConnectionManager::new(client.clone())
        .await
        .unwrap();
    let _: () = redis::cmd("XGROUP")
        .arg("CREATE")
        .arg("jobs")
        .arg("g")
        .arg("$")
        .arg("MKSTREAM")
        .query_async(&mut reader)
        .await
        .unwrap();
    let opts = redis::streams::StreamReadOptions::default()
        .group("g", "c")
        .count(16)
        .block(5_000);
    let read = tokio::spawn(async move {
        let reply: Option<redis::streams::StreamReadReply> = reader
            .xread_options(&["jobs"], &[">"], &opts)
            .await
            .unwrap();
        reply
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut writer = redis::aio::ConnectionManager::new(client).await.unwrap();
    let _: String = writer.xadd("jobs", "*", &[("kind", "ping")]).await.unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(2), read)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let kind: Option<String> = reply.keys[0].ids[0].get("kind");
    assert_eq!(kind.as_deref(), Some("ping"));

    // Nothing new: the read times out with no reply.
    let mut conn = writer.clone();
    let opts = redis::streams::StreamReadOptions::default()
        .group("g", "c")
        .block(50);
    let none: Option<redis::streams::StreamReadReply> =
        conn.xread_options(&["jobs"], &[">"], &opts).await.unwrap();
    assert!(none.is_none());
}
