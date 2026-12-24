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

impl Rupiah {
    /// `150000.00`, as payment APIs write amounts.
    pub fn to_decimal_string(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let v = self.0.unsigned_abs();
        format!("{sign}{}.{:02}", v / 100, v % 100)
    }

    /// Reads `150000.00`, `150000.5` or `150000`.
    pub fn parse_decimal(value: &str) -> Option<Self> {
        let value = value.trim();
        let (negative, digits) = match value.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, value),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        if whole.is_empty()
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || fraction.len() > 2
            || !fraction.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let whole: i64 = whole.parse().ok()?;
        let cents: i64 = match fraction.len() {
            0 => 0,
            1 => fraction.parse::<i64>().ok()? * 10,
            _ => fraction.parse().ok()?,
        };
        let total = whole.checked_mul(100)?.checked_add(cents)?;
        Some(Rupiah(if negative { -total } else { total }))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRequest {
    /// Rosela's own reference, unique per bill or deposit. Digits only, so
    /// that it can also be the customer number of a virtual account.
    pub reference: String,
    pub amount: Rupiah,
    pub method: Method,
    pub payer_name: String,
    /// When the bank stops accepting the payment, as RFC 3339.
    pub expires_at: String,
}

/// What the provider gave back for a new payment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedPayment {
    /// The provider's own reference, used for status inquiries.
    pub provider_reference: String,
    /// The number the payer transfers to, for a virtual account.
    pub virtual_account_no: Option<String>,
    /// The QRIS payload to show as a QR code, for dynamic QRIS.
    pub qr_content: Option<String>,
}

/// A line of a bank account statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatementLine {
    /// The bank's own reference for the line, unique within the account.
    pub bank_reference: String,
    /// When the bank booked it, as the bank wrote it (RFC 3339).
    pub booked_at: String,
    /// Positive for money in, negative for money out.
    pub amount: Rupiah,
    pub description: String,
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
    async fn create(&self, request: &PaymentRequest) -> Result<CreatedPayment, PaymentError>;
    /// The status of a payment, by Rosela's reference and the provider's.
    async fn status(
        &self,
        method: Method,
        reference: &str,
        provider_reference: &str,
    ) -> Result<PaymentStatus, PaymentError>;
    /// The account statement between two moments (RFC 3339), for
    /// reconciliation.
    async fn statement(&self, from: &str, to: &str) -> Result<Vec<StatementLine>, PaymentError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_amounts() {
        assert_eq!(Rupiah::from_whole(150_000).to_decimal_string(), "150000.00");
        assert_eq!(Rupiah(-5).to_decimal_string(), "-0.05");
        assert_eq!(Rupiah::parse_decimal("150000.5"), Some(Rupiah(15_000_050)));
        assert_eq!(Rupiah::parse_decimal("150000"), Some(Rupiah(15_000_000)));
        assert_eq!(Rupiah::parse_decimal("-10.00"), Some(Rupiah(-1000)));
        assert_eq!(Rupiah::parse_decimal("1.234"), None);
        assert_eq!(Rupiah::parse_decimal("abc"), None);
        assert_eq!(Rupiah::parse_decimal(""), None);
    }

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
