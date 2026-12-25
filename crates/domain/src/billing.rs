// SPDX-License-Identifier: AGPL-3.0-or-later
//! Invoices and payments of the outpatient cashier.

use crate::DomainError;
use crate::code_enum;
use rust_decimal::Decimal;

code_enum! {
    pub enum InvoiceStatus {
        /// Prepared; refreshed while the visit still adds charges.
        Open => "open",
        Paid => "paid",
        /// Cancelled after payment, with a reason. The money goes back
        /// outside the system.
        Void => "void",
    }
}

code_enum! {
    pub enum LineKind {
        Registration => "registration",
        Consultation => "consultation",
        Procedure => "procedure",
        Drug => "drug",
        Laboratory => "laboratory",
        Radiology => "radiology",
        /// Days in a bed of a care class.
        Room => "room",
        /// A doctor's daily visit to an inpatient (visite).
        DoctorVisit => "doctor_visit",
        /// An operation, at the fee of its booking.
        Surgery => "surgery",
    }
}

code_enum! {
    pub enum PaymentMethod {
        Cash => "cash",
        /// A card on the facility's EDC terminal.
        Edc => "edc",
        /// Guaranteed by BPJS under the visit's SEP; claimed later.
        Bpjs => "bpjs",
        /// Transferred to a closed-amount virtual account (SNAP BI).
        VirtualAccount => "virtual_account",
        /// Paid by scanning a dynamic QRIS code (SNAP BI).
        Qris => "qris",
    }
}

code_enum! {
    /// What a visit still waits for before the cashier can take payment.
    pub enum BillingWait {
        /// The examination has not finished.
        Examination => "examination",
        /// The prescription has not been handed over yet.
        Pharmacy => "pharmacy",
    }
}

/// `INV-2612-00381`: the year and month of the facility's calendar and a
/// number that starts again every month.
pub fn invoice_number(year: i32, month: u8, n: i32) -> String {
    format!("INV-{:02}{month:02}-{n:05}", year.rem_euclid(100))
}

/// Checks an EDC approval code. It is the short code the terminal prints
/// (letters and digits, 4 to 20), never a card number: a long run of digits
/// is refused so card numbers are not stored by mistake.
pub fn check_edc_reference(value: &str) -> Result<String, DomainError> {
    let v: String = value.trim().to_uppercase();
    let ok =
        (4..=20).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let digits = v.bytes().filter(u8::is_ascii_digit).count();
    if !ok {
        return Err(DomainError::InvalidValue {
            field: "edc_reference",
            code: "billing.edc_reference_invalid",
        });
    }
    if digits >= 13 {
        return Err(DomainError::InvalidValue {
            field: "edc_reference",
            code: "billing.card_number_refused",
        });
    }
    Ok(v)
}

/// The change for a cash payment, or an error when too little was given.
pub fn cash_change(total: Decimal, tendered: Decimal) -> Result<Decimal, DomainError> {
    if tendered.is_sign_negative() || tendered.scale() > 2 {
        return Err(DomainError::InvalidValue {
            field: "tendered",
            code: "billing.amount_invalid",
        });
    }
    if tendered < total {
        return Err(DomainError::InvalidValue {
            field: "tendered",
            code: "billing.tendered_too_little",
        });
    }
    Ok(tendered - total)
}

code_enum! {
    /// How a self-paying patient pays through the bank.
    pub enum BankMethod {
        VirtualAccount => "virtual_account",
        Qris => "qris",
    }
}

code_enum! {
    pub enum BankPaymentStatus {
        /// Waiting for the payer.
        Pending => "pending",
        /// Confirmed by the bank's status inquiry.
        Paid => "paid",
        Expired => "expired",
        Cancelled => "cancelled",
    }
}

impl BankMethod {
    pub fn payment_method(self) -> PaymentMethod {
        match self {
            BankMethod::VirtualAccount => PaymentMethod::VirtualAccount,
            BankMethod::Qris => PaymentMethod::Qris,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn numbers() {
        assert_eq!(invoice_number(2026, 12, 381), "INV-2612-00381");
        assert_eq!(invoice_number(2027, 1, 1), "INV-2701-00001");
    }

    #[test]
    fn edc_references() {
        assert_eq!(check_edc_reference(" a1b2c3 ").unwrap(), "A1B2C3");
        assert!(check_edc_reference("12").is_err());
        assert!(check_edc_reference("4111111111111111").is_err());
        assert!(check_edc_reference("4111-1111-1111-1111").is_err());
        assert!(check_edc_reference("ab cd").is_err());
    }

    #[test]
    fn change() {
        assert_eq!(
            cash_change(dec("409000"), dec("500000")).unwrap(),
            dec("91000")
        );
        assert!(cash_change(dec("409000"), dec("400000")).is_err());
    }
}
