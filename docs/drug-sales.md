# Drugs sold without a visit

The pharmacy sells to someone who is not a patient of the day: over the
counter, or on a prescription written elsewhere (resep luar).

## A sale

A sale names the buyer, the store the goods come from and the goods. Prices
follow the price rules for the kind of care "sale" and payer self-pay (see
[Drugs of a patient](patient-medication.md)); without a rule a drug sells at
its list price. Goods leave the store first expired first, and the sale keeps
the batches and what the facility paid for them.

An outside prescription also names the prescriber, its number and date. Each
label adds the packaging and service fee, and drugs with the same compound name
share one label. What compounding costs is typed in. Over the counter there are
no fees.

Narcotics and psychotropics are only sold on a prescription. A
prescription-only drug or a precursor sold without one needs the pharmacist's
reason, which stays on the sale. A drug without a class is sold freely, so the
class belongs in the drug list. Which drugs a pharmacist may hand over without a
prescription is a matter of regulation that Rosela does not check.

A discount needs `billing.adjustment.manage`. The buyer's total is checked when
the sale is saved: when a price changed meanwhile, nothing is sold.

## Payment

A sale is paid at once in cash, by EDC or by transfer, and counts in the shift
of whoever sold it. Otherwise it stays owed by the buyer or by a guarantor and
becomes a receivable of the kind "drug sale", collected like any other (see
Receivables).

The journal puts the total on the payment method or on receivables, the
discount on its own rule and the rest on drug income. As elsewhere in the
pharmacy, the cost of what was sold is not journalised.

## Goods brought back

Goods go back to the batches they came from, up to what was sold. Their worth is
the price less their part of the discount; fees are not given back. It comes off
what is still owed first, and the rest is paid back. Compounded drugs are not
taken back. A receivable that is on a bill to a guarantor has to be settled or
taken off the bill first.

## Rights and reports

`pharmacy.sale.read` shows sales, `pharmacy.sale.manage` sells and takes back.
The pivot dataset `drug_sales` counts both, with cost and margin for whoever
may see finance reports.

## Clinical pharmacy

Four clinical forms cover counselling, drug information, medication
reconciliation and adverse drug reactions. They are in the visit's forms under
"Farmasi klinik". No pharmacist has reviewed them yet.
