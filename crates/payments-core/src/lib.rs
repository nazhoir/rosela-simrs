// SPDX-License-Identifier: Apache-2.0
//! Payment provider interface for virtual accounts, dynamic QRIS, bank
//! host-to-host payments and statement reconciliation (phase 3).
//!
//! Apache-2.0 so that banks and payment providers can write adapters
//! (`rosela-payments-<provider>`) without AGPL obligations. Must not depend
//! on AGPL crates. Rosela never stores or processes card data; card
//! payments stay on the bank's EDC terminal.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An amount in Rupiah, stored as hundredths (sen) to match PostgreSQL
/// `numeric(18,2)`. Floating point is never used for money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rupiah(pub i64);

impl Rupiah {
    pub const fn from_whole(rupiah: i64) -> Self {
        Self(rupiah * 100)
    }

    pub fn whole_part(self) -> i64 {
        self.0 / 100
    }
}

/// Bank Indonesia's per-transaction limit for QRIS, as published on the
/// BI QRIS page (Rp10.000.000). Larger bills go through a virtual account.
pub const QRIS_MAX_PER_TRANSACTION: Rupiah = Rupiah::from_whole(10_000_000);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    VirtualAccount,
    QrisDynamic,
    HostToHost,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PaymentError {
    #[error("amount must be positive")]
    NonPositiveAmount,
    #[error("amount exceeds the QRIS per-transaction limit")]
    AboveQrisLimit,
    #[error("provider error: {0}")]
    Provider(String),
}

/// Checks whether `method` can be offered for `amount`.
pub fn check_amount(method: Method, amount: Rupiah) -> Result<(), PaymentError> {
    if amount.0 <= 0 {
        return Err(PaymentError::NonPositiveAmount);
    }
    if method == Method::QrisDynamic && amount > QRIS_MAX_PER_TRANSACTION {
        return Err(PaymentError::AboveQrisLimit);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRequest {
    /// Rosela's own reference, unique per bill or deposit.
    pub reference: String,
    pub amount: Rupiah,
    pub method: Method,
    pub payer_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Pending,
    Paid,
    Expired,
    Cancelled,
}

/// Implemented by each bank or provider adapter. A notification is never
/// trusted on its own: callers confirm with `status` before marking a bill
/// paid, and treat the provider's transaction ID as the idempotency key.
#[allow(async_fn_in_trait)]
pub trait PaymentProvider {
    async fn create(&self, request: &PaymentRequest) -> Result<String, PaymentError>;
    async fn status(&self, provider_reference: &str) -> Result<PaymentStatus, PaymentError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qris_limit() {
        assert!(check_amount(Method::QrisDynamic, Rupiah::from_whole(10_000_000)).is_ok());
        assert_eq!(
            check_amount(Method::QrisDynamic, Rupiah(1_000_000_001)),
            Err(PaymentError::AboveQrisLimit)
        );
        assert!(check_amount(Method::VirtualAccount, Rupiah::from_whole(50_000_000)).is_ok());
        assert_eq!(
            check_amount(Method::VirtualAccount, Rupiah(0)),
            Err(PaymentError::NonPositiveAmount)
        );
    }
}
