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
        /// A debt to a supplier or lender.
        Payable => "payable",
        /// A correction of a debt's amount, or its cancellation.
        PayableChange => "payable_change",
        PayablePayment => "payable_payment",
        /// Drugs sold without a visit.
        DrugSale => "drug_sale",
        DrugSaleReturn => "drug_sale_return",
        ShopSale => "shop_sale",
        ShopSaleReturn => "shop_sale_return",
        LibraryFine => "library_fine",
        /// A line of the daily cash book.
        CashEntry => "cash_entry",
        CashEntryVoid => "cash_entry_void",
        /// The fees earned on a paid invoice.
        Fee => "fee",
        FeeVoid => "fee_void",
        /// Fees paid to an employee.
        FeePayment => "fee_payment",
        FeePaymentVoid => "fee_payment_void",
        /// Salaries paid for a month.
        Payroll => "payroll",
        PayrollVoid => "payroll_void",
        /// Tests of environmental samples paid by a customer.
        EnvTest => "env_test",
        EnvTestVoid => "env_test_void",
    }
}

code_enum! {
    pub enum PayableKind {
        /// Goods received from a supplier.
        Purchase => "purchase",
        /// Money borrowed.
        Loan => "loan",
        /// Another cost that is paid later, such as rent.
        Expense => "expense",
    }
}

code_enum! {
    /// The goods a purchase was for.
    pub enum PurchaseDomain {
        Pharmacy => "pharmacy",
        General => "general",
        Kitchen => "kitchen",
        Asset => "asset",
        /// Goods for the facility's shop.
        Shop => "shop",
    }
}

code_enum! {
    pub enum PayableStatus {
        Open => "open",
        Settled => "settled",
        Void => "void",
    }
}

code_enum! {
    /// Invoices a supplier handed in at one time.
    pub enum LodgingStatus {
        /// Waiting to be checked.
        Lodged => "lodged",
        /// Checked; the invoices may be paid.
        Validated => "validated",
        Rejected => "rejected",
    }
}

code_enum! {
    /// How the facility pays.
    pub enum PayMethod {
        Cash => "cash",
        Transfer => "transfer",
    }
}

code_enum! {
    /// How a payment travels through the bank.
    pub enum BankTransferService {
        /// Within the facility's own bank.
        Internal => "internal",
        /// To another bank, at once.
        Online => "online",
        /// The national clearing, SKNBI.
        Clearing => "clearing",
        Rtgs => "rtgs",
    }
}

code_enum! {
    /// Why money is sent, as BI-FAST asks.
    pub enum BankTransferPurpose {
        Investment => "investment",
        Wealth => "wealth",
        Purchase => "purchase",
        Other => "other",
    }
}

impl BankTransferPurpose {
    pub fn code(self) -> &'static str {
        match self {
            BankTransferPurpose::Investment => "01",
            BankTransferPurpose::Wealth => "02",
            BankTransferPurpose::Purchase => "03",
            BankTransferPurpose::Other => "99",
        }
    }
}

code_enum! {
    /// Where a payment through the bank stands.
    pub enum BankTransferStatus {
        /// Waiting for a second person.
        Requested => "requested",
        Rejected => "rejected",
        /// Handed to the bank, which has not said yet what became of it.
        Sending => "sending",
        Paid => "paid",
        Failed => "failed",
    }
}

code_enum! {
    /// Whose bank account it is.
    pub enum AccountHolderKind {
        Person => "person",
        Business => "business",
    }
}

impl PayMethod {
    pub fn payment_method(self) -> PaymentMethod {
        match self {
            PayMethod::Cash => PaymentMethod::Cash,
            PayMethod::Transfer => PaymentMethod::Transfer,
        }
    }
}

code_enum! {
    pub enum CostUrgency {
        Normal => "normal",
        Urgent => "urgent",
        Emergency => "emergency",
    }
}

code_enum! {
    pub enum CostRequestStatus {
        Submitted => "submitted",
        Approved => "approved",
        Rejected => "rejected",
        /// The money was paid out.
        Paid => "paid",
        Cancelled => "cancelled",
    }
}

code_enum! {
    pub enum CashKind {
        Income => "income",
        Expense => "expense",
    }
}

impl CashKind {
    /// The kinds of account a category of the cash book may point to.
    /// Capital put in and assets bought pass through it too.
    pub fn accounts(self) -> &'static [AccountKind] {
        use AccountKind::{Asset, Equity, Expense, Liability, Revenue};
        match self {
            CashKind::Income => &[Revenue, Equity, Liability, Asset],
            CashKind::Expense => &[Expense, Asset, Equity, Liability],
        }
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
/// Goods of the facility's shop.
pub const SHOP_INCOME: &str = "shop.income";
/// Money lent and not paid back yet.
pub const LOANS: &str = "receivable.loan";
/// What was written off, or paid on top, when a receivable was settled.
pub const RECEIVABLE_DIFFERENCE: &str = "receivable.difference";
/// What is owed to suppliers of goods.
pub const SUPPLIER_DEBT: &str = "payable.supplier";
/// What is owed to lenders and others.
pub const OTHER_DEBT: &str = "payable.other";
/// What a supplier let off when it was paid.
pub const PAYABLE_DIFFERENCE: &str = "payable.difference";
/// What employees earn on services.
pub const FEE_EXPENSE: &str = "fee.expense";
/// Fees earned and not paid out yet.
pub const FEE_PAYABLE: &str = "fee.payable";
/// What the owners of shared equipment get.
pub const FEE_PARTNER: &str = "fee.partner";
/// Income tax kept back from fees.
pub const FEE_TAX: &str = "fee.tax";
/// What employees earn every month.
pub const SALARY_EXPENSE: &str = "salary.expense";
/// What is kept back from salaries until it is handed over, such as income
/// tax and insurance.
pub const SALARY_DEDUCTION: &str = "salary.deduction";

/// The posting rule key of goods bought, `purchase.pharmacy`.
pub fn purchase_key(d: PurchaseDomain) -> String {
    format!("purchase.{}", d.as_str())
}

/// Every posting rule key, payment methods first.
pub fn rule_keys() -> Vec<String> {
    PaymentMethod::ALL
        .iter()
        .map(|&m| payment_key(m))
        .chain(LineKind::ALL.iter().map(|&k| line_key(k)))
        .chain([SERVICE_INCOME, SHOP_INCOME, LOANS, RECEIVABLE_DIFFERENCE].map(String::from))
        .chain(PurchaseDomain::ALL.iter().map(|&d| purchase_key(d)))
        .chain([SUPPLIER_DEBT, OTHER_DEBT, PAYABLE_DIFFERENCE].map(String::from))
        .chain([FEE_EXPENSE, FEE_PAYABLE, FEE_PARTNER, FEE_TAX].map(String::from))
        .chain([SALARY_EXPENSE, SALARY_DEDUCTION].map(String::from))
        .collect()
}

/// The kinds of account a posting rule may point to.
pub fn rule_accounts(key: &str) -> &'static [AccountKind] {
    use AccountKind::{Asset, Expense, Liability, Revenue};
    match key {
        // What patients paid in advance is still theirs.
        "payment.deposit" => &[Liability],
        "line.discount" | RECEIVABLE_DIFFERENCE | PAYABLE_DIFFERENCE => &[Revenue, Expense],
        LOANS => &[Asset],
        SUPPLIER_DEBT | OTHER_DEBT | FEE_PAYABLE | FEE_PARTNER | FEE_TAX | SALARY_DEDUCTION => {
            &[Liability]
        }
        FEE_EXPENSE | SALARY_EXPENSE => &[Expense],
        // Kept as stock, or written off when bought.
        _ if key.starts_with("purchase.") => &[Asset, Expense],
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
        &["purchase.pharmacy"],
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
    (
        "1.2.01",
        "Peralatan medis",
        AccountKind::Asset,
        &["purchase.asset"],
    ),
    (
        "2.1.01",
        "Utang usaha",
        AccountKind::Liability,
        &["payable.supplier"],
    ),
    (
        "2.1.02",
        "Utang jasa medis",
        AccountKind::Liability,
        &["fee.payable"],
    ),
    (
        "2.1.03",
        "Uang muka pasien",
        AccountKind::Liability,
        &["payment.deposit"],
    ),
    (
        "2.1.04",
        "Utang lain-lain",
        AccountKind::Liability,
        &["payable.other"],
    ),
    (
        "2.1.05",
        "Utang bagi hasil KSO",
        AccountKind::Liability,
        &["fee.partner"],
    ),
    (
        "2.1.06",
        "Utang pajak penghasilan",
        AccountKind::Liability,
        &["fee.tax"],
    ),
    (
        "2.1.07",
        "Utang potongan gaji",
        AccountKind::Liability,
        &["salary.deduction"],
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
        &["line.extra", "receivable.service", "shop.income"],
    ),
    (
        "4.9.01",
        "Potongan dan selisih tagihan",
        AccountKind::Revenue,
        &["line.discount", "receivable.difference"],
    ),
    (
        "4.9.02",
        "Potongan pembelian",
        AccountKind::Revenue,
        &["payable.difference"],
    ),
    (
        "5.1.01",
        "Beban gaji",
        AccountKind::Expense,
        &["salary.expense"],
    ),
    ("5.1.02", "Beban obat dan BMHP", AccountKind::Expense, &[]),
    ("5.1.03", "Beban listrik dan air", AccountKind::Expense, &[]),
    (
        "5.1.04",
        "Beban administrasi bank",
        AccountKind::Expense,
        &[],
    ),
    (
        "5.1.05",
        "Beban barang umum dan dapur",
        AccountKind::Expense,
        &["purchase.general", "purchase.kitchen", "purchase.shop"],
    ),
    (
        "5.1.06",
        "Beban jasa medis",
        AccountKind::Expense,
        &["fee.expense"],
    ),
];

/// Whether an account of the starting chart holds cash.
pub fn is_cash(keys: &[&str]) -> bool {
    keys.iter()
        .any(|k| matches!(*k, "payment.cash" | "payment.transfer"))
}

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
