// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pharmacy stock: stores, the stock ledger and taking stock out by batch,
//! first expiry first out (FEFO).

use crate::code_enum;
use rust_decimal::Decimal;
use uuid::Uuid;

code_enum! {
    pub enum StoreKind {
        /// The central warehouse (gudang farmasi) that receives goods.
        Warehouse => "warehouse",
        /// A dispensing depot (depo) that serves patients.
        Dispensary => "dispensary",
    }
}

code_enum! {
    /// One line of the stock ledger (kartu stok).
    pub enum MovementKind {
        Receipt => "receipt",
        TransferOut => "transfer_out",
        TransferIn => "transfer_in",
        Dispense => "dispense",
        /// A stock count that differed from the system.
        Adjustment => "adjustment",
        /// Given to the facility.
        Grant => "grant",
        /// Handed to a unit that uses it up.
        Issue => "issue",
        /// Damaged, expired or lost.
        Disposal => "disposal",
        SupplierReturn => "supplier_return",
        /// Used for a patient without a prescription.
        VisitUse => "visit_use",
        /// Given back from the ward.
        PatientReturn => "patient_return",
        /// Sold without a visit.
        Sale => "sale",
        SaleReturn => "sale_return",
    }
}

code_enum! {
    /// Kinds of numbered pharmacy documents.
    pub enum StockDocument {
        Receipt => "receipt",
        Transfer => "transfer",
        StockCount => "stock_count",
        Grant => "grant",
        Issue => "issue",
        Disposal => "disposal",
        SupplierReturn => "supplier_return",
    }
}

code_enum! {
    pub enum StockRequestStatus {
        Submitted => "submitted",
        /// Goods were handed over, all or part of them.
        Done => "done",
        Rejected => "rejected",
        /// Withdrawn by whoever asked.
        Cancelled => "cancelled",
    }
}

/// `PO-2026-000001`: a request for stock.
pub fn request_number(year: i32, n: i32) -> String {
    format!("PO-{year}-{n:06}")
}

/// How much of a drug to buy: enough for `cover` months at the use of the
/// last months on top of the minimum, less what is there, in whole
/// purchase units. A drug nobody used is only brought back to its minimum.
pub fn to_buy(
    monthly_use: Decimal,
    cover: Decimal,
    min_stock: Decimal,
    stock: Decimal,
    per_purchase: Decimal,
) -> Decimal {
    let short = monthly_use * cover + min_stock - stock;
    if short <= Decimal::ZERO || per_purchase <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    (short / per_purchase).ceil() * per_purchase
}

impl StockDocument {
    /// Prefix of the document number: PB-2026-000001.
    pub fn prefix(self) -> &'static str {
        match self {
            StockDocument::Receipt => "PB",
            StockDocument::Transfer => "MT",
            StockDocument::StockCount => "SO",
            StockDocument::Grant => "HO",
            StockDocument::Issue => "PK",
            StockDocument::Disposal => "MO",
            StockDocument::SupplierReturn => "RP",
        }
    }

    pub fn number(self, year: i32, n: i32) -> String {
        format!("{}-{year}-{n:06}", self.prefix())
    }
}

/// Stock of one batch in one store, as offered to [`allocate_fefo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    pub batch_id: Uuid,
    /// Any value that orders expiry dates, such as the Julian day.
    pub expiry: i32,
    pub quantity: Decimal,
}

/// Takes `need` out of `lots`, the batch that expires first first. Lots
/// that have already expired must be left out by the caller. Returns how
/// much to take from each batch, or how much is missing.
pub fn allocate_fefo(lots: &[Lot], need: Decimal) -> Result<Vec<(Uuid, Decimal)>, Decimal> {
    let mut sorted: Vec<&Lot> = lots.iter().filter(|l| l.quantity > Decimal::ZERO).collect();
    sorted.sort_by_key(|l| (l.expiry, l.batch_id));
    let mut left = need;
    let mut out = Vec::new();
    for lot in sorted {
        if left <= Decimal::ZERO {
            break;
        }
        let take = left.min(lot.quantity);
        out.push((lot.batch_id, take));
        left -= take;
    }
    if left > Decimal::ZERO {
        Err(left)
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(n: u128, expiry: i32, q: i64) -> Lot {
        Lot {
            batch_id: Uuid::from_u128(n),
            expiry,
            quantity: Decimal::from(q),
        }
    }

    #[test]
    fn buys_whole_boxes() {
        let d = |v: i64| Decimal::from(v);
        // 100 a month for 2 months, 50 in reserve, 30 left: 220 short.
        assert_eq!(to_buy(d(100), d(2), d(50), d(30), d(100)), d(300));
        assert_eq!(to_buy(d(100), d(2), d(50), d(30), d(1)), d(220));
        assert_eq!(to_buy(d(100), d(2), d(50), d(250), d(100)), d(0));
        assert_eq!(to_buy(d(0), d(2), d(20), d(0), d(12)), d(24));
    }

    #[test]
    fn takes_the_earliest_expiry_first() {
        let lots = [lot(1, 300, 10), lot(2, 100, 5), lot(3, 200, 0)];
        let got = allocate_fefo(&lots, Decimal::from(8)).unwrap_or_default();
        assert_eq!(
            got,
            vec![
                (Uuid::from_u128(2), Decimal::from(5)),
                (Uuid::from_u128(1), Decimal::from(3))
            ]
        );
    }

    #[test]
    fn reports_what_is_missing() {
        let lots = [lot(1, 300, 10)];
        assert_eq!(
            allocate_fefo(&lots, Decimal::from(12)),
            Err(Decimal::from(2))
        );
        assert_eq!(allocate_fefo(&lots, Decimal::ZERO), Ok(vec![]));
    }

    #[test]
    fn numbers_documents() {
        assert_eq!(StockDocument::Receipt.number(2026, 7), "PB-2026-000007");
    }
}
