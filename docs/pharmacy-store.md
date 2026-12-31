# The pharmacy store

The store holds drugs, medical supplies and devices by batch. Every change of
stock is a line in the ledger that names its document and is never changed.

## Documents

| Document | Number | What it does |
| --- | --- | --- |
| Receipt | `PB-` | goods from a supplier; becomes a debt (see [Payables](payables.md)) |
| Grant | `HO-` | goods given to the facility, at an estimated value; no debt |
| Transfer | `MT-` | batches from one store to another |
| Issue | `PK-` | goods a unit uses up, such as the blood bank or a ward's trolley |
| Return to the supplier | `RP-` | goods of one receipt, up to what it brought |
| Disposal | `MO-` | goods that are damaged, expired or lost, with the reason |
| Stock count | `SO-` | what was found on the shelf |

A receipt can be checked by someone with `pharmacy.receipt.verify` other than
the person who took it in. It is a note on the receipt: the goods are in stock
from the start.

A return takes its value off the debt of the receipt, as far as that debt is
not paid yet, and undoes that part of its journal. What was paid already is
settled with the supplier outside Rosela.

## Requests

Whoever holds `pharmacy.stock.request` asks a store for stock, either for
another store or for a unit that uses it up. Drugs for a patient still go by
prescription. The store hands over all or part of it from the batches that
expire first, which makes a transfer or an issue, or refuses with a reason.
People without the right to see the stock see only their own requests.

## Which store dispenses

Each store lists the units it serves; a unit has at most one. Prescriptions
from a unit that no store lists come from the store that serves outpatients.
While there is none either, handing over a prescription changes no stock.

## What to buy

For each drug: average use per month over the months looked at, times the
months the stock should last, plus the minimum stock, less the usable stock,
rounded up to whole purchase units. Use is what went to patients and units, less
what came back from the ward; a transfer between stores is not use. A month counts as 30 days, and the price is
the last one paid.

## Indicators

- **Available:** active drugs with usable stock.
- **At or below minimum:** usable stock is not above the minimum of the drug.
- **Not moving:** in stock and not given to a patient or unit for 90 days.
- **Turnover:** value used over the average of the value in stock at the start
  and the end.
- **Months of stock:** value at the end over the value used per 30 days.

Values use the last price of each batch. The definitions a facility has to
report by can differ; compare them before sending these figures anywhere.
