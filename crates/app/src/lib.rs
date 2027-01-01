// SPDX-License-Identifier: AGPL-3.0-or-later
//! Use cases of Rosela-SIMRS. Each public function is one action a person
//! can take. It checks permissions, runs in one database transaction and
//! writes its audit event in that same transaction. This crate knows nothing
//! about HTTP; `rosela-api` translates requests into these calls.

pub mod bpjs_record;
pub mod config;
pub mod dto;
pub mod error;
pub mod events;
pub mod fhir;
pub mod fhir_followup;
pub mod maintenance;
pub mod ratelimit;
pub mod sessions;
pub mod sso;
pub mod state;
pub mod usecase;

pub use config::Config;
pub use error::{AppError, AppResult};
pub use state::{App, RequestMeta};

/// Version reported by the API and in update checks.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
