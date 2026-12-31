// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sends outbox messages. Each kind has one handler; a kind this version
//! does not know stays pending for a newer worker. Handlers must be safe to
//! run twice for the same message (a crash after sending but before
//! recording it sends again), so they pass the message id to the other
//! system as their idempotency key where it supports one.
//!
//! Each system has a lane of its own (the part of the kind before the dot):
//! messages to one system go one after the other, in the order they were
//! written, and a system that is slow or down holds up no other.

use rosela_app::usecase::outbox::{self, OutboxRow, Outcome, Waker};
use rosela_app::usecase::{aplicares, finance, jkn, kemkes, payments, satusehat};
use rosela_app::{App, AppResult};
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;
use tokio::task::JoinSet;
use uuid::Uuid;

pub type HandlerFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Sends one message of a kind. An `Err` is retried with backoff.
pub trait Handler: Send + Sync {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a>;
}

fn facility_of(message: &OutboxRow) -> Result<Uuid, String> {
    message
        .facility_id
        .ok_or_else(|| "message without facility".to_owned())
}

fn id_of(message: &OutboxRow, key: &str) -> Result<Uuid, String> {
    message.payload[key]
        .as_str()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("message without {key}"))
}

/// What the outbox records for the end of a use case's send.
fn settled(sent: AppResult<Outcome>) -> Result<(), String> {
    match sent {
        Ok(Outcome::Done) => Ok(()),
        Ok(Outcome::Retry(e)) => Err(e),
        Err(e) => Err(e.to_string()),
    }
}

/// `system.ping`: does nothing. Lets tests and operators check the queue.
pub struct Ping;

impl Handler for Ping {
    fn send<'a>(&'a self, _app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            tracing::debug!(id = %message.id, "outbox ping");
            Ok(())
        })
    }
}

/// `satusehat.encounter`: sends a finished outpatient visit to SATUSEHAT.
/// Problems a person must fix (no NIK, unknown practitioner, rejected
/// data) are recorded on the visit and not retried; network trouble is.
pub struct SatusehatEncounter;

impl Handler for SatusehatEncounter {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            let visit = id_of(message, "visit_id")?;
            settled(satusehat::send(app, facility, visit).await)
        })
    }
}

/// `satusehat.diagnostic_report`: sends a report or another follow-up of a
/// visit that is in SATUSEHAT.
pub struct SatusehatReport;

impl Handler for SatusehatReport {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            let order = id_of(message, "order_id")?;
            let corrected = message.payload["corrected"].as_bool().unwrap_or(false);
            let kind = message.payload["kind"].as_str().unwrap_or_default();
            settled(satusehat::send_report(app, facility, kind, order, corrected).await)
        })
    }
}

/// `bpjs.antrean`: tells the Mobile JKN queue about a JKN visit (added,
/// a step, cancelled). Refusals are recorded on the visit's queue entry.
pub struct BpjsAntrean;

impl Handler for BpjsAntrean {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            settled(jkn::send(app, facility, &message.payload).await)
        })
    }
}

/// Bed availability of one room for BPJS (Aplicares).
pub struct BpjsAplicares;

impl Handler for BpjsAplicares {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            settled(aplicares::send(app, facility, &message.payload).await)
        })
    }
}

/// Beds of one room for SIRS Online.
pub struct SirsRoom;

impl Handler for SirsRoom {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            settled(kemkes::send_room(app, facility, &message.payload).await)
        })
    }
}

/// Confirms a bank payment after the bank's notification.
pub struct PaymentConfirm;

impl Handler for PaymentConfirm {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            settled(payments::confirm_job(app, facility, &message.payload).await)
        })
    }
}

/// Journalises a paid or voided invoice.
pub struct FinancePost;

impl Handler for FinancePost {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = facility_of(message)?;
            settled(finance::post_job(app, facility, &message.payload).await)
        })
    }
}

#[derive(Clone, Default)]
pub struct Handlers(HashMap<String, Arc<dyn Handler>>);

impl Handlers {
    /// The handlers of this version.
    pub fn builtin() -> Self {
        let mut h = Self::default();
        h.add("system.ping", Ping);
        h.add(satusehat::KIND, SatusehatEncounter);
        h.add(satusehat::REPORT_KIND, SatusehatReport);
        h.add(jkn::KIND, BpjsAntrean);
        h.add(aplicares::KIND, BpjsAplicares);
        h.add(kemkes::KIND, SirsRoom);
        h.add(payments::KIND, PaymentConfirm);
        h.add(finance::KIND, FinancePost);
        h
    }

    pub fn add(&mut self, kind: &str, handler: impl Handler + 'static) {
        self.0.insert(kind.to_owned(), Arc::new(handler));
    }

    /// The kinds of each lane.
    fn lanes(&self) -> Vec<Vec<String>> {
        let mut lanes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for kind in self.0.keys() {
            let system = kind.split('.').next().unwrap_or(kind);
            lanes.entry(system).or_default().push(kind.clone());
        }
        lanes.into_values().collect()
    }
}

/// Sends a lane's due messages until none are left; returns how many it
/// handled.
async fn drain_lane(app: &App, handlers: &Handlers, kinds: &[String]) -> anyhow::Result<usize> {
    let mut handled = 0;
    while let Some(row) = outbox::claim(app, kinds).await? {
        let result = match handlers.0.get(&row.kind) {
            Some(h) => h.send(app, &row).await,
            None => Err(format!("no handler for {}", row.kind)),
        };
        if let Err(error) = &result {
            tracing::warn!(id = %row.id, kind = %row.kind, attempts = row.attempts, %error, "outbox send failed");
        }
        outbox::settle(app, &row, result).await?;
        handled += 1;
    }
    Ok(handled)
}

/// Sends every lane's due messages until none are left; returns how many
/// were handled.
pub async fn drain(app: &App, handlers: &Handlers) -> anyhow::Result<usize> {
    let mut lanes = JoinSet::new();
    for kinds in handlers.lanes() {
        let (app, handlers) = (app.clone(), handlers.clone());
        lanes.spawn(async move { drain_lane(&app, &handlers, &kinds).await });
    }
    let mut handled = 0;
    while let Some(lane) = lanes.join_next().await {
        handled += lane??;
    }
    Ok(handled)
}

/// Runs forever: each lane sends its due messages, then waits for a new one
/// (or a minute, for retries that came due).
pub async fn run(app: App, handlers: Handlers) {
    let mut wakers = Vec::new();
    // Dropped, and its lanes with it, when the worker stops this task.
    let mut lanes = JoinSet::new();
    for kinds in handlers.lanes() {
        let wake = Arc::new(Notify::new());
        wakers.push(wake.clone());
        let (app, handlers) = (app.clone(), handlers.clone());
        lanes.spawn(async move {
            loop {
                if let Err(err) = drain_lane(&app, &handlers, &kinds).await {
                    tracing::warn!(error = ?err, ?kinds, "outbox drain failed");
                }
                let _ = tokio::time::timeout(Duration::from_secs(60), wake.notified()).await;
            }
        });
    }
    let mut waker = None;
    loop {
        if waker.is_none() {
            match Waker::connect(&app).await {
                Ok(w) => waker = Some(w),
                Err(err) => tracing::warn!(error = ?err, "outbox listener not connected"),
            }
        }
        match waker.as_mut() {
            Some(w) => {
                if w.wait(Duration::from_secs(60)).await.is_err() {
                    waker = None;
                }
            }
            None => tokio::time::sleep(Duration::from_secs(10)).await,
        }
        // A lane with nothing due goes straight back to waiting.
        wakers.iter().for_each(|w| w.notify_one());
    }
}
