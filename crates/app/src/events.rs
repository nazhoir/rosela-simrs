// SPDX-License-Identifier: AGPL-3.0-or-later
//! Live events for signed-in users, through Redis publish/subscribe. The
//! API streams them to the browser as server-sent events (`GET /events`).
//! Delivery is best effort: an event published while nobody listens is
//! gone, so clients reload state after they reconnect.

use redis::aio::ConnectionManager;
use serde::Serialize;
use uuid::Uuid;

/// One event, as the client receives it: an SSE `event:` name and JSON data.
#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub name: &'static str,
    pub data: serde_json::Value,
}

impl Event {
    pub const NAMES: [&'static str; 4] = [
        "notification",
        "session.ended",
        "queue.changed",
        "queue.called",
    ];

    /// A new security notice for the user.
    pub fn notification() -> Self {
        Self {
            name: "notification",
            data: serde_json::json!({}),
        }
    }

    /// Sessions of the user that were ended; a client in one of them should
    /// show the sign-in page.
    pub fn sessions_ended(ids: &[Uuid]) -> Self {
        Self {
            name: "session.ended",
            data: serde_json::json!({ "session_ids": ids }),
        }
    }
}

impl Event {
    /// A visit moved in the polyclinic queue; screens reload that unit.
    pub fn queue_changed(unit_id: Uuid, visit_id: Uuid, status: &str) -> Self {
        Self {
            name: "queue.changed",
            data: serde_json::json!({ "unit_id": unit_id, "visit_id": visit_id, "status": status }),
        }
    }

    /// A patient is called. Public screens get the number and initials
    /// only, never the full name.
    pub fn queue_called(unit_id: Uuid, unit_name: &str, queue_code: &str, initials: &str) -> Self {
        Self {
            name: "queue.called",
            data: serde_json::json!({
                "unit_id": unit_id,
                "unit_name": unit_name,
                "queue_code": queue_code,
                "initials": initials,
            }),
        }
    }
}

#[derive(Clone)]
pub struct EventBus {
    client: redis::Client,
    redis: ConnectionManager,
    prefix: String,
}

impl EventBus {
    pub fn new(client: redis::Client, redis: ConnectionManager, prefix: String) -> Self {
        Self {
            client,
            redis,
            prefix,
        }
    }

    fn user_channel(&self, user_id: Uuid) -> String {
        format!("{}events:user:{user_id}", self.prefix)
    }

    /// Sends an event to every open stream of a user. Never fails the caller:
    /// a lost event only means the client refreshes later.
    pub async fn to_user(&self, user_id: Uuid, event: Event) {
        let Ok(payload) = serde_json::to_string(&event) else {
            return;
        };
        let mut conn = self.redis.clone();
        let res: redis::RedisResult<()> = redis::cmd("PUBLISH")
            .arg(self.user_channel(user_id))
            .arg(payload)
            .query_async(&mut conn)
            .await;
        if let Err(err) = res {
            tracing::warn!(error = ?err, "event not published");
        }
    }

    fn queue_channel(&self, facility_id: Uuid) -> String {
        format!("{}events:facility:{facility_id}:queue", self.prefix)
    }

    /// Sends a queue event to every staff screen and queue display of a
    /// facility. Best effort, like [`EventBus::to_user`].
    pub async fn to_facility_queue(&self, facility_id: Uuid, event: Event) {
        let Ok(payload) = serde_json::to_string(&event) else {
            return;
        };
        let mut conn = self.redis.clone();
        let res: redis::RedisResult<()> = redis::cmd("PUBLISH")
            .arg(self.queue_channel(facility_id))
            .arg(payload)
            .query_async(&mut conn)
            .await;
        if let Err(err) = res {
            tracing::warn!(error = ?err, "queue event not published");
        }
    }

    /// Opens a subscription to a facility's queue events.
    pub async fn subscribe_facility_queue(
        &self,
        facility_id: Uuid,
    ) -> redis::RedisResult<Subscription> {
        let mut pubsub = self.client.get_async_pubsub().await?;
        pubsub.subscribe(self.queue_channel(facility_id)).await?;
        Ok(Subscription(pubsub))
    }

    /// Opens a subscription to a user's events. Each stream gets its own
    /// Redis connection.
    pub async fn subscribe_user(&self, user_id: Uuid) -> redis::RedisResult<Subscription> {
        let mut pubsub = self.client.get_async_pubsub().await?;
        pubsub.subscribe(self.user_channel(user_id)).await?;
        Ok(Subscription(pubsub))
    }
}

pub struct Subscription(redis::aio::PubSub);

impl Subscription {
    /// The next event, or None when the connection closed.
    pub async fn next(&mut self) -> Option<Event> {
        use futures_util::StreamExt;
        loop {
            let msg = self.0.on_message().next().await?;
            let Ok(text) = msg.get_payload::<String>() else {
                continue;
            };
            #[derive(serde::Deserialize)]
            struct Raw {
                name: String,
                data: serde_json::Value,
            }
            let Ok(raw) = serde_json::from_str::<Raw>(&text) else {
                continue;
            };
            // Only names this version knows; anything else is skipped.
            let Some(name) = Event::NAMES.into_iter().find(|n| *n == raw.name) else {
                continue;
            };
            return Some(Event {
                name,
                data: raw.data,
            });
        }
    }
}
