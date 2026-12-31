// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finance: the chart of accounts, posting rules and balanced journals.

use crate::DomainError;
use crate::billing::{LineKind, PaymentMethod};
use crate::code_enum;
use rust_decimal::Decimal;

code_enum! {
    pub enum AccountKind {
        Asset => "asset",
        Liability => "liability",
        Equity => "equity",
        Revenue => "revenue",
        Expense => "expense",
    }
}

impl AccountKind {
    /// Assets and expenses grow on the debit side; the others on the credit.
    pub fn debit_normal(self) -> bool {
        matches!(self, AccountKind::Asset | AccountKind::Expense)
    }

    /// The balance of an account of this kind from its debit and credit
    /// totals, positive on its normal side.
    pub fn balance(self, debit: Decimal, credit: Decimal) -> Decimal {
        if self.debit_normal() {
            debit - credit
        } else {
            credit - debit
        }
    }
}

code_enum! {
    pub enum JournalSource {
        Manual => "manual",
        /// A paid invoice.
        Invoice => "invoice",
        /// The reversal of a paid invoice that was voided.
        InvoiceVoid => "invoice_void",
        /// The reversal of a manual journal.
        Reversal => "reversal",
        /// A deposit taken or given back.
        Deposit => "deposit",
        /// Something owed that no invoice explains: a service or a loan.
        Receivable => "receivable",
        ReceivablePayment => "receivable_payment",
    }
}

/// The posting rule key of a payment method, `payment.cash`.
pub fn payment_key(m: PaymentMethod) -> String {
    format!("payment.{}", m.as_str())
}

/// The posting rule key of an invoice line kind, `line.drug`.
pub fn line_key(k: LineKind) -> String {
    format!("line.{}", k.as_str())
}

/// Services billed outside a visit.
pub const SERVICE_INCOME: &str = "receivable.service";
/// Money lent and not paid back yet.
pub const LOANS: &str = "receivable.loan";
/// What was written off, or paid on top, when a receivable was settled.
pub const RECEIVABLE_DIFFERENCE: &str = "receivable.difference";

/// Every posting rule key, payment methods first.
pub fn rule_keys() -> Vec<String> {
    PaymentMethod::ALL
        .iter()
        .map(|&m| payment_key(m))
        .chain(LineKind::ALL.iter().map(|&k| line_key(k)))
        .chain([SERVICE_INCOME, LOANS, RECEIVABLE_DIFFERENCE].map(String::from))
        .collect()
}

/// The kinds of account a posting rule may point to.
pub fn rule_accounts(key: &str) -> &'static [AccountKind] {
    use AccountKind::{Asset, Expense, Liability, Revenue};
    match key {
        // What patients paid in advance is still theirs.
        "payment.deposit" => &[Liability],
        "line.discount" | RECEIVABLE_DIFFERENCE => &[Revenue, Expense],
        LOANS => &[Asset],
        _ if key.starts_with("payment.") => &[Asset],
        _ => &[Revenue],
    }
}

/// Checks journal lines: at least two, each on one side only with a
/// positive amount in whole sen, and debits equal to credits. Returns the
/// total.
pub fn check_balanced(lines: &[(Decimal, Decimal)]) -> Result<Decimal, DomainError> {
    let invalid = |code| DomainError::InvalidValue {
        field: "lines",
        code,
    };
    if lines.len() < 2 {
        return Err(invalid("finance.lines_too_few"));
    }
    let mut debit = Decimal::ZERO;
    let mut credit = Decimal::ZERO;
    for &(d, c) in lines {
        let one_side = (d > Decimal::ZERO) != (c > Decimal::ZERO);
        let whole_sen = d.round_dp(2) == d && c.round_dp(2) == c;
        if !one_side || !whole_sen || d < Decimal::ZERO || c < Decimal::ZERO {
            return Err(invalid("finance.line_invalid"));
        }
        debit += d;
        credit += c;
    }
    if debit != credit {
        return Err(invalid("finance.unbalanced"));
    }
    Ok(debit)
}

/// `JU-2026-000001`.
pub fn journal_number(year: i32, n: i32) -> String {
    format!("JU-{year:04}-{n:06}")
}

/// A starting chart of accounts for a hospital: code, name, kind and the
/// posting rules it takes. Facilities change it to suit their books.
pub const BASIC_CHART: &[(&str, &str, AccountKind, &[&str])] = &[
    ("1.1.01", "Kas", AccountKind::Asset, &["payment.cash"]),
    (
        "1.1.02",
        "Bank",
        AccountKind::Asset,
        &[
            "payment.virtual_account",
            "payment.qris",
            "payment.transfer",
        ],
    ),
    (
        "1.1.03",
        "Piutang kartu (EDC)",
        AccountKind::Asset,
        &["payment.edc"],
    ),
    (
        "1.1.04",
        "Piutang BPJS Kesehatan",
        AccountKind::Asset,
        &["payment.bpjs"],
    ),
    (
        "1.1.05",
        "Persediaan obat dan BMHP",
        AccountKind::Asset,
        &[],
    ),
    (
        "1.1.06",
        "Piutang pasien dan penjamin",
        AccountKind::Asset,
        &["payment.receivable"],
    ),
    (
        "1.1.07",
        "Piutang pinjaman",
        AccountKind::Asset,
        &["receivable.loan"],
    ),
    ("1.2.01", "Peralatan medis", AccountKind::Asset, &[]),
    ("2.1.01", "Utang usaha", AccountKind::Liability, &[]),
    ("2.1.02", "Utang jasa medis", AccountKind::Liability, &[]),
    (
        "2.1.03",
        "Uang muka pasien",
        AccountKind::Liability,
        &["payment.deposit"],
    ),
    ("3.1.01", "Modal", AccountKind::Equity, &[]),
    (
        "4.1.01",
        "Pendapatan pendaftaran dan konsultasi",
        AccountKind::Revenue,
        &["line.registration", "line.consultation"],
    ),
    (
        "4.1.02",
        "Pendapatan tindakan",
        AccountKind::Revenue,
        &["line.procedure"],
    ),
    (
        "4.1.03",
        "Pendapatan farmasi",
        AccountKind::Revenue,
        &["line.drug"],
    ),
    (
        "4.1.04",
        "Pendapatan laboratorium",
        AccountKind::Revenue,
        &["line.laboratory"],
    ),
    (
        "4.1.05",
        "Pendapatan radiologi",
        AccountKind::Revenue,
        &["line.radiology"],
    ),
    (
        "4.1.06",
        "Pendapatan rawat inap",
        AccountKind::Revenue,
        &["line.room", "line.doctor_visit"],
    ),
    (
        "4.1.07",
        "Pendapatan kamar operasi",
        AccountKind::Revenue,
        &["line.surgery"],
    ),
    (
        "4.1.08",
        "Pendapatan layanan lain",
        AccountKind::Revenue,
        &["line.extra", "receivable.service"],
    ),
    (
        "4.9.01",
        "Potongan dan selisih tagihan",
        AccountKind::Revenue,
        &["line.discount", "receivable.difference"],
    ),
    ("5.1.01", "Beban gaji", AccountKind::Expense, &[]),
    ("5.1.02", "Beban obat dan BMHP", AccountKind::Expense, &[]),
    ("5.1.03", "Beban listrik dan air", AccountKind::Expense, &[]),
    (
        "5.1.04",
        "Beban administrasi bank",
        AccountKind::Expense,
        &[],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: &str) -> Decimal {
        v.parse().unwrap_or_default()
    }

    #[test]
    fn balanced() {
        let zero = Decimal::ZERO;
        assert_eq!(
            check_balanced(&[(d("100.00"), zero), (zero, d("60")), (zero, d("40"))]),
            Ok(d("100"))
        );
        assert!(check_balanced(&[(d("100"), zero)]).is_err());
        assert!(check_balanced(&[(d("100"), zero), (zero, d("99"))]).is_err());
        assert!(check_balanced(&[(d("100"), d("100")), (zero, zero)]).is_err());
        assert!(check_balanced(&[(d("0.001"), zero), (zero, d("0.001"))]).is_err());
    }

    #[test]
    fn chart_covers_every_rule() {
        for key in rule_keys() {
            assert!(
                BASIC_CHART
                    .iter()
                    .any(|(_, _, _, keys)| keys.contains(&key.as_str())),
                "{key}"
            );
        }
        for (code, _, kind, keys) in BASIC_CHART {
            for key in *keys {
                assert!(rule_accounts(key).contains(kind), "{code} {key}");
            }
        }
        assert_eq!(AccountKind::Revenue.balance(d("10"), d("25")), d("15"));
        assert_eq!(AccountKind::Asset.balance(d("10"), d("25")), d("-15"));
    }
}
