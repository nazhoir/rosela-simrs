// SPDX-License-Identifier: Apache-2.0
//! Clients for Indonesian health integrations: SATUSEHAT (FHIR R4), BPJS
//! Kesehatan (VClaim, Antrean), Sisrute and SIRS Online of the Ministry of
//! Health, and Mandiri Inhealth.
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
pub mod inhealth;
pub mod kemkes;
pub mod resilience;
pub mod satusehat;

/// Parses a base URL: HTTPS, except a loopback address for tests and local
/// mock servers. The error says what is wrong.
fn https_url(value: &str) -> Result<url::Url, String> {
    let u = url::Url::parse(value.trim()).map_err(|e| e.to_string())?;
    let loopback = matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if u.scheme() == "https" || (u.scheme() == "http" && loopback) {
        Ok(u)
    } else {
        Err("URL must use https".into())
    }
}
