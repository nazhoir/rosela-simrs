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
    }
}

code_enum! {
    /// Kinds of numbered pharmacy documents.
    pub enum StockDocument {
        Receipt => "receipt",
        Transfer => "transfer",
        StockCount => "stock_count",
    }
}

impl StockDocument {
    /// Prefix of the document number: PB-2026-000001.
    pub fn prefix(self) -> &'static str {
        match self {
            StockDocument::Receipt => "PB",
            StockDocument::Transfer => "MT",
            StockDocument::StockCount => "SO",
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
