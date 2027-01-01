// SPDX-License-Identifier: AGPL-3.0-or-later
//! Domain types for Rosela-SIMRS.
//!
//! This crate holds entities, value objects and business rules. It must not
//! depend on the database, HTTP or any network client; the CI layer check in
//! `scripts/check-boundaries.ts` enforces that.

pub mod billing;
pub mod blood;
pub mod bpjs;
pub mod bpjs_lookup;
pub mod claim;
pub mod clock;
mod code_enum;
pub mod consultation;
pub mod emergency;
pub mod emr;
pub mod envlab;
pub mod error;
pub mod facility;
pub mod fee;
pub mod filing;
pub mod finance;
pub mod hr;
pub mod ids;
pub mod inhealth;
pub mod inpatient;
pub mod integration;
pub mod jkn;
pub mod kemkes;
pub mod lab;
pub mod lab_study;
pub mod library;
pub mod life_event;
pub mod medication;
pub mod nik;
pub mod nutrition;
pub mod office;
pub mod patient;
pub mod pcare;
pub mod permission;
pub mod portal;
pub mod quality;
pub mod radiology;
pub mod report;
pub mod stock;
pub mod surgery;
pub mod visit;

pub use error::DomainError;
