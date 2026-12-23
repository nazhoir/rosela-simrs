// SPDX-License-Identifier: Apache-2.0
//! Clients for Indonesian health integrations: SATUSEHAT (FHIR R4) and BPJS
//! Kesehatan (VClaim, Antrean, Aplicares).
//!
//! This crate is Apache-2.0 so that other SIMRS vendors can use and improve
//! it. It must not depend on any AGPL crate of Rosela-SIMRS; CI enforces this
//! with `scripts/check-licenses.ts`. Domain mapping from Rosela records to
//! FHIR resources therefore lives in the AGPL crates, not here.
//!
//! Phase 0 provides the shared resilience pieces (retry policy, circuit
//! breaker) and configuration types. The HTTP clients arrive in phase 1
//! (SATUSEHAT outpatient) and phase 2 (BPJS), built from the official
//! specifications. TLS certificates are always verified.

pub mod bpjs;
pub mod resilience;
pub mod satusehat;
