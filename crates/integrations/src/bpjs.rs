// SPDX-License-Identifier: Apache-2.0
//! BPJS Kesehatan bridging (VClaim, Antrean, Aplicares).
//!
//! Phase 2. The request signature and response decryption must follow the
//! official BPJS technical documentation that each hospital receives with
//! its credentials, so no scheme is implemented from second-hand sources.

/// Services that will be bridged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    VClaim,
    Antrean,
    Aplicares,
}
