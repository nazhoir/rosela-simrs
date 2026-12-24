# Phase 2: JKN and supporting services

Phase 2 adds what a hospital that serves JKN patients needs beyond the outpatient MVP: BPJS
VClaim (eligibility, SEP, referrals, control visits) and the Mobile JKN online queue, the
emergency department, laboratory, radiology, the pharmacy store and its stock, the mobile app for
doctors and nurses, the desktop counter app and the import tool for hospitals moving from
SIMRS-Khanza. Its exit criterion: SEP and the JKN queue pass testing in the BPJS environment.

The work lands as stacked pull requests on top of phase 1, merged in order.

## Done

| Part | Contents |
| --- | --- |
| Pharmacy store | Stores per facility: warehouses (gudang) and dispensing depots (depo); at most one depot serves the outpatient pharmacy. Suppliers. Drugs gain a minimum stock. Stock is kept per store and batch (batch number and expiry date). Goods received from a supplier with the invoice number, date and purchase price per batch, expired goods refused; transfers between stores; stock counts (stok opname) that set each counted batch to what is on the shelf, a difference needing a reason; numbered documents per facility and year (`PB-2026-000001` receipts, `MT-` transfers, `SO-` counts). Every change writes a line in the stock ledger (kartu stok) with the balance after it, in the same transaction; the ledger and the documents cannot be changed or deleted, even by the runtime role. At handover the outpatient pharmacy takes stock from its depot, earliest expiry first and never from an expired batch, and keeps which batches each item came from; more than the depot holds is refused. While a facility has no outpatient depot, handover does not touch stock, as in phase 1. Web: Gudang farmasi (stock per store with low and expiring badges, batches, stock card, receipts, transfers, counts, document history, stores and suppliers), minimum stock on Daftar obat, depot stock and dispensed batches on Farmasi rawat jalan |

## Not done yet

- Laboratory, radiology, emergency department, VClaim, the Mobile JKN queue, the mobile and
  desktop apps, the SIMRS-Khanza import and the registry dashboard: in the following pull requests.
- Purchase orders to suppliers, returns to suppliers and stock valuation reports.
