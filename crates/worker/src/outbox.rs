// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sends outbox messages. Each kind has one handler; a kind this version
//! does not know stays pending for a newer worker. Handlers must be safe to
//! run twice for the same message (a crash after sending but before
//! recording it sends again), so they pass the message id to the other
//! system as their idempotency key where it supports one.

use rosela_app::App;
use rosela_app::usecase::outbox::{self, OutboxRow, Waker};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

pub type HandlerFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

/// Sends one message of a kind. An `Err` is retried with backoff.
pub trait Handler: Send + Sync {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a>;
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
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            let visit: uuid::Uuid = message.payload["visit_id"]
                .as_str()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| "message without visit_id".to_owned())?;
            match rosela_app::usecase::satusehat::send(app, facility, visit).await {
                Ok(rosela_app::usecase::satusehat::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::satusehat::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        })
    }
}

/// `satusehat.diagnostic_report`: sends a validated laboratory order or a
/// reported radiology study once its visit is in SATUSEHAT.
pub struct SatusehatReport;

impl Handler for SatusehatReport {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            let order: uuid::Uuid = message.payload["order_id"]
                .as_str()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| "message without order_id".to_owned())?;
            let corrected = message.payload["corrected"].as_bool().unwrap_or(false);
            match rosela_app::usecase::satusehat::send_report(app, facility, order, corrected).await
            {
                Ok(rosela_app::usecase::satusehat::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::satusehat::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        })
    }
}

/// `bpjs.antrean`: tells the Mobile JKN queue about a JKN visit (added,
/// a step, cancelled). Refusals are recorded on the visit's queue entry.
pub struct BpjsAntrean;

impl Handler for BpjsAntrean {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            match rosela_app::usecase::jkn::send(app, facility, &message.payload).await {
                Ok(rosela_app::usecase::jkn::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::jkn::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        })
    }
}

/// Bed availability of one room for BPJS (Aplicares).
pub struct BpjsAplicares;

impl Handler for BpjsAplicares {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            match rosela_app::usecase::aplicares::send(app, facility, &message.payload).await {
                Ok(rosela_app::usecase::jkn::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::jkn::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        })
    }
}

/// Confirms a bank payment after the bank's notification.
pub struct PaymentConfirm;

impl Handler for PaymentConfirm {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            match rosela_app::usecase::payments::confirm_job(app, facility, &message.payload).await
            {
                Ok(rosela_app::usecase::jkn::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::jkn::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
        })
    }
}

/// Journalises a paid or voided invoice.
pub struct FinancePost;

impl Handler for FinancePost {
    fn send<'a>(&'a self, app: &'a App, message: &'a OutboxRow) -> HandlerFuture<'a> {
        Box::pin(async move {
            let facility = message
                .facility_id
                .ok_or_else(|| "message without facility".to_owned())?;
            match rosela_app::usecase::finance::post_job(app, facility, &message.payload).await {
                Ok(rosela_app::usecase::jkn::Outcome::Done) => Ok(()),
                Ok(rosela_app::usecase::jkn::Outcome::Retry(e)) => Err(e),
                Err(e) => Err(e.to_string()),
            }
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
        h.add(rosela_app::usecase::satusehat::KIND, SatusehatEncounter);
        h.add(rosela_app::usecase::satusehat::REPORT_KIND, SatusehatReport);
        h.add(rosela_app::usecase::jkn::KIND, BpjsAntrean);
        h.add(rosela_app::usecase::aplicares::KIND, BpjsAplicares);
        h.add(rosela_app::usecase::payments::KIND, PaymentConfirm);
        h.add(rosela_app::usecase::finance::KIND, FinancePost);
        h
    }

    pub fn add(&mut self, kind: &str, handler: impl Handler + 'static) {
        self.0.insert(kind.to_owned(), Arc::new(handler));
    }

    fn kinds(&self) -> Vec<String> {
        self.0.keys().cloned().collect()
    }
}

/// Sends due messages until none are left; returns how many it handled.
pub async fn drain(app: &App, handlers: &Handlers) -> anyhow::Result<usize> {
    let kinds = handlers.kinds();
    let mut handled = 0;
    loop {
        let batch = outbox::claim(app, &kinds, 16).await?;
        if batch.is_empty() {
            return Ok(handled);
        }
        for row in &batch {
            let result = match handlers.0.get(&row.kind) {
                Some(h) => h.send(app, row).await,
                None => Err(format!("no handler for {}", row.kind)),
            };
            if let Err(error) = &result {
                tracing::warn!(id = %row.id, kind = %row.kind, attempts = row.attempts, %error, "outbox send failed");
            }
            outbox::settle(app, row, result).await?;
            handled += 1;
        }
    }
}

/// Runs forever: sends due messages, then waits for a new one (or a
/// minute, for retries that came due).
pub async fn run(app: App, handlers: Handlers) {
    let mut waker = None;
    loop {
        if let Err(err) = drain(&app, &handlers).await {
            tracing::warn!(error = ?err, "outbox drain failed");
        }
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
    }
}
