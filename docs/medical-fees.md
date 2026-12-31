# Medical service fees

A tariff can be shared between the people who do the work, medical supplies,
management and a partner who owns the equipment. The facility keeps the rest.
Shares are set per tariff on the Tariffs page, next to prices that differ per
payer or care class.

## Who earns a share

Each invoice line keeps who did the work, taken from the record of the visit:

| Line | Doctor | Nurse or technician | Referring doctor |
| --- | --- | --- | --- |
| Consultation | doctor of the visit | | |
| Procedure | the doctor named, whoever recorded it, or the doctor of the visit | the one named or whoever recorded it | |
| Doctor's visit on the ward | the doctor who signed the note | | |
| Room | doctor in charge | | doctor of the visit the patient came from |
| Surgery | surgeon (the anaesthetist has a share of their own) | | whoever booked it |
| Laboratory | responsible doctor | whoever validated the result | whoever ordered it |
| Pathology, microbiology | whoever released the report | whoever received the specimen | whoever ordered it |
| Radiology | whoever read it | whoever performed it | whoever ordered it |

User accounts count only when they are linked to an employee. A share without
a name shows on the Fees page, where someone can be named until it is paid.

## When fees are earned

Fees are written when the invoice is paid, in the same transaction, for that
day. They follow what the services cost: a discount given at the cashier is
the facility's. When a payer or class has its own price, the shares change in
proportion; they are rounded down, so the parts always add up to the line.

When an invoice is voided, unpaid shares go with it. A share that was already
paid out comes back as an amount below zero and is taken off the next payment
to that person.

## Paying

A payment covers everything one person earned in a period and has not been
paid yet, less the income tax the facility keeps back. The tax is typed in;
Rosela does not work it out. A payment made by mistake is cancelled with a
reason, after which its shares can be paid again.

## Journals

| Event | Debit | Credit |
| --- | --- | --- |
| Invoice paid | `fee.expense` | `fee.payable`, `fee.partner` |
| Fees paid | `fee.payable` | cash account, `fee.tax` |

The share of a partner is a debt of its own; pay it from the cash book with a
category on that account. Without these posting rules the entries wait, like
any other, and invoices can still be paid.
