# Drugs of a patient

What happens to a drug between the prescription and the patient: compounding,
the price, the handover, each dose on the ward, goods used without a
prescription and what goes back to the pharmacy.

## Prescriptions

A prescription holds drugs on their own and compounded drugs. A compound has a
name, a method, how many units to make and how the patient takes it, and lists
its drugs with the amount in one unit and the total. The pharmacy hands over
the drugs; the patient gets one label for the compound. The total is counted
from "1/2 tablet" or "125 mg" when the drug's unit or strength allows it, and
the doctor can change it.

An inpatient's prescription has a purpose: treatment, stock for the patient on
the ward, or drugs to take home. The pharmacy sees it on its work list, which
holds the prescriptions sent today and those of yesterday that still wait.

A drug can be limited to one or more payers. It is then left out of the search
for other patients, and a prescription with it is refused.

## Prices and fees

Without rules a drug sells at its list price. A rule may name a payer, a class
of care, a kind of care and a kind of goods, and adds a percentage to the list
price or to the last price paid. The most precise rule counts, in that order. A
drug that was never bought keeps its list price under a rule on the price paid.
Prices go up to the next multiple of the rounding amount.

Each drug handed over adds a packaging and a service fee; a compound counts
once and adds the fee of its method. The fees are one line on the invoice.
Prices and fees are fixed at the handover, so a later rule changes nothing that
was handed over.

The rules, fees and methods are on the drug list and need
`pharmacy.drug.manage`.

The value added tax that is part of the prices is kept as a percentage. It never changes a price; the reports
show how much of the sales and of the purchases it was, at the percentage that holds now.

## Doses

The page of a visit's drugs shows what was handed over, given, returned and
left. A dose is given, held, refused or missed; one that was not given needs a
reason. A dose given takes from what is left and cannot exceed it. A high alert
drug takes a second person who is not the one recording it. A mistake is
cancelled with a reason and stays visible.

Reading needs `emr.medication.read`, recording `emr.medication.write`.

## Goods used without a prescription

An infusion set or another item used at the bedside is recorded on the visit.
It leaves the stock of the store that serves the unit, first expired first, and
goes on the invoice at the price of the rules. It can be cancelled until the
invoice is paid; the goods then go back to their batches.

## Returns

The pharmacy takes back what is left of a drug, up to what was handed over less
what was given. It goes back to the batches it came from and comes off the
invoice. Compounded drugs cannot be returned, and nothing can once the visit
is paid.

## Reports

Pivot datasets: `drugs` (with purpose and compounded), `drugs_used`, `doses`
and `stock` (kinds "visit use" and "patient return").
