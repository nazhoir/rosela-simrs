// SPDX-License-Identifier: Apache-2.0
//! Clients for Indonesian health integrations: SATUSEHAT (FHIR R4) and BPJS
//! Kesehatan (VClaim, Antrean).
//!
//! This crate is Apache-2.0 so that other SIMRS vendors can use and improve
//! it. It must not depend on any AGPL crate of Rosela-SIMRS; CI enforces this
//! with `scripts/check-licenses.ts`. Domain mapping from Rosela records to
//! FHIR resources therefore lives in the AGPL crates, not here.
//!
//! It holds the shared resilience pieces (retry policy, circuit breaker),
//! the SATUSEHAT client (access token, Patient and Practitioner search by
//! NIK, transaction bundles) and the BPJS client. TLS certificates are
//! always verified.

pub mod bpjs;
pub mod eklaim;
pub mod resilience;
pub mod satusehat;
