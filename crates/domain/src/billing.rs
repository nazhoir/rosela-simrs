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
        /// Added by hand at the cashier.
        Extra => "extra",
        /// Taken off by hand; its amount is below zero.
        Discount => "discount",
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
        /// Transferred to the facility's account and checked by the cashier.
        Transfer => "transfer",
        /// Covered by the patient's deposit, with nothing left to pay.
        Deposit => "deposit",
        /// Owed by the patient or another payer, with nothing paid now.
        Receivable => "receivable",
    }
}

code_enum! {
    /// Money that is taken or given at a counter by hand.
    pub enum MoneyMethod {
        Cash => "cash",
        Edc => "edc",
        Transfer => "transfer",
    }
}

code_enum! {
    pub enum AdjustmentKind {
        Extra => "extra",
        Discount => "discount",
    }
}

code_enum! {
    /// Who pays for patients besides themselves and BPJS.
    pub enum GuarantorKind {
        Insurance => "insurance",
        Company => "company",
        Government => "government",
        Other => "other",
    }
}

code_enum! {
    pub enum DepositKind {
        Received => "received",
        Refunded => "refunded",
        /// Used to pay an invoice.
        Applied => "applied",
        /// Back on the deposit because its invoice was voided.
        Returned => "returned",
    }
}

code_enum! {
    pub enum ReceivableKind {
        /// What stayed owed on a patient's invoice.
        Invoice => "invoice",
        /// A service to a company or person outside a visit.
        Service => "service",
        /// Money lent, such as to staff.
        Loan => "loan",
        /// Drugs sold without a visit.
        DrugSale => "drug_sale",
        /// Goods of the facility's shop.
        ShopSale => "shop_sale",
    }
}

code_enum! {
    pub enum Debtor {
        Patient => "patient",
        Guarantor => "guarantor",
        Bpjs => "bpjs",
        Person => "person",
    }
}

code_enum! {
    pub enum ReceivableStatus {
        Open => "open",
        Settled => "settled",
        Void => "void",
    }
}

code_enum! {
    pub enum CollectionStatus {
        Draft => "draft",
        /// Checked by someone with the right to; it can be sent and paid.
        Approved => "approved",
        Cancelled => "cancelled",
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

/// Splits a total into what the deposit covers, what stays owed and what is
/// paid now. The parts must be whole sen and not exceed the total.
pub fn split_payment(
    total: Decimal,
    deposit: Decimal,
    owed: Decimal,
) -> Result<Decimal, DomainError> {
    for (field, v) in [("deposit_amount", deposit), ("receivable", owed)] {
        if v.is_sign_negative() || v.round_dp(2) != v {
            return Err(DomainError::InvalidValue {
                field,
                code: "billing.amount_invalid",
            });
        }
    }
    let rest = total - deposit - owed;
    if rest < Decimal::ZERO {
        return Err(DomainError::InvalidValue {
            field: "deposit_amount",
            code: "billing.parts_exceed_total",
        });
    }
    Ok(rest)
}

/// `UM-2026-000001`: a document of the cashier, numbered per year.
pub fn document_number(prefix: &str, year: i32, n: i32) -> String {
    format!("{prefix}-{year:04}-{n:06}")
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
    fn parts_of_a_payment() {
        let total = dec("100000");
        assert_eq!(
            split_payment(total, dec("30000"), dec("20000")).unwrap(),
            dec("50000")
        );
        assert_eq!(
            split_payment(total, Decimal::ZERO, total).unwrap(),
            Decimal::ZERO
        );
        assert!(split_payment(total, dec("90000"), dec("20000")).is_err());
        assert!(split_payment(total, dec("-1"), Decimal::ZERO).is_err());
        assert!(split_payment(total, dec("0.001"), Decimal::ZERO).is_err());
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
