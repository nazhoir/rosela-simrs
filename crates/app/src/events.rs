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
    pub const NAMES: [&'static str; 8] = [
        "notification",
        "session.ended",
        "queue.changed",
        "queue.called",
        "device.changed",
        "pharmacy.changed",
        "billing.changed",
        "system.update",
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

    /// A queue ticket of a service unit (cashier, pharmacy, laboratory) was
    /// given or moved; screens reload that unit.
    pub fn ticket_changed(unit_id: Uuid, ticket_id: Uuid, status: &str) -> Self {
        Self {
            name: "queue.changed",
            data: serde_json::json!({ "unit_id": unit_id, "ticket_id": ticket_id, "status": status }),
        }
    }

    /// A patient is called. Public screens get the number and initials
    /// only, never the full name. `call_voice` says who says the call out
    /// loud: the unit's queue displays (`devices`), its staff computers
    /// (`workstation`), or `both`.
    pub fn queue_called(
        unit_id: Uuid,
        unit_name: &str,
        queue_code: &str,
        initials: &str,
        call_voice: &str,
    ) -> Self {
        Self {
            name: "queue.called",
            data: serde_json::json!({
                "unit_id": unit_id,
                "unit_name": unit_name,
                "queue_code": queue_code,
                "initials": initials,
                "call_voice": call_voice,
            }),
        }
    }
}

impl Event {
    /// An admin moved a device or changed its mode; that device reloads
    /// its settings.
    pub fn device_changed(device_id: Uuid) -> Self {
        Self {
            name: "device.changed",
            data: serde_json::json!({ "device_id": device_id }),
        }
    }
}

impl Event {
    /// A prescription arrived at, or moved through, the pharmacy.
    pub fn pharmacy_changed(prescription_id: Uuid, status: &str) -> Self {
        Self {
            name: "pharmacy.changed",
            data: serde_json::json!({ "prescription_id": prescription_id, "status": status }),
        }
    }
}

impl Event {
    /// What the cashier can charge for a visit changed: it finished, its
    /// drugs were handed over, or it was paid or voided.
    pub fn billing_changed(visit_id: Uuid) -> Self {
        Self {
            name: "billing.changed",
            data: serde_json::json!({ "visit_id": visit_id }),
        }
    }
}

impl Event {
    /// An update of the server was planned or called off; clients ask when
    /// the server will stop.
    pub fn system_update() -> Self {
        Self {
            name: "system.update",
            data: serde_json::json!({}),
        }
    }
}

/// A facility-wide channel. Queue displays only ever hear [`Topic::Queue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Queue,
    Pharmacy,
    Billing,
}

impl Topic {
    fn as_str(self) -> &'static str {
        match self {
            Topic::Queue => "queue",
            Topic::Pharmacy => "pharmacy",
            Topic::Billing => "billing",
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
        self.publish(self.user_channel(user_id), &event).await;
    }

    fn everyone_channel(&self) -> String {
        format!("{}events:everyone", self.prefix)
    }

    /// Sends an event to every signed-in user of the installation.
    pub async fn to_everyone(&self, event: Event) {
        self.publish(self.everyone_channel(), &event).await;
    }

    fn facility_channel(&self, facility_id: Uuid, topic: Topic) -> String {
        format!(
            "{}events:facility:{facility_id}:{}",
            self.prefix,
            topic.as_str()
        )
    }

    /// Sends an event to every screen of a facility that follows `topic`.
    /// Best effort, like [`EventBus::to_user`].
    pub async fn to_facility(&self, facility_id: Uuid, topic: Topic, event: Event) {
        self.publish(self.facility_channel(facility_id, topic), &event)
            .await;
    }

    /// Best effort: a lost event only delays a screen until its next load.
    async fn publish(&self, channel: String, event: &Event) {
        let Ok(payload) = serde_json::to_string(event) else {
            return;
        };
        let mut conn = self.redis.clone();
        let res: redis::RedisResult<()> = redis::cmd("PUBLISH")
            .arg(channel)
            .arg(payload)
            .query_async(&mut conn)
            .await;
        if let Err(err) = res {
            tracing::warn!(error = ?err, "event not published");
        }
    }

    /// Sends a queue event to every staff screen and queue display of a
    /// facility.
    pub async fn to_facility_queue(&self, facility_id: Uuid, event: Event) {
        self.to_facility(facility_id, Topic::Queue, event).await;
    }

    /// Tells the cashier's screens that a visit's bill changed.
    pub async fn billing_changed(&self, facility_id: Uuid, visit_id: Uuid) {
        self.to_facility(
            facility_id,
            Topic::Billing,
            Event::billing_changed(visit_id),
        )
        .await;
    }

    /// Opens a subscription to one topic of a facility.
    pub async fn subscribe_facility(
        &self,
        facility_id: Uuid,
        topic: Topic,
    ) -> redis::RedisResult<Subscription> {
        let mut pubsub = self.client.get_async_pubsub().await?;
        pubsub
            .subscribe(self.facility_channel(facility_id, topic))
            .await?;
        Ok(Subscription(pubsub))
    }

    /// Opens a subscription to a facility's queue events.
    pub async fn subscribe_facility_queue(
        &self,
        facility_id: Uuid,
    ) -> redis::RedisResult<Subscription> {
        self.subscribe_facility(facility_id, Topic::Queue).await
    }

    /// Opens a subscription to a user's events and those for everyone. Each
    /// stream gets its own Redis connection.
    pub async fn subscribe_user(&self, user_id: Uuid) -> redis::RedisResult<Subscription> {
        let mut pubsub = self.client.get_async_pubsub().await?;
        pubsub.subscribe(self.user_channel(user_id)).await?;
        pubsub.subscribe(self.everyone_channel()).await?;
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
