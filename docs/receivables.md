# Deposits, receivables and cashier shifts

An invoice is still settled at once, but not all of it has to be paid at that moment.

## What an invoice can hold

- **Extra charges and discounts** are added by hand to a visit that was not paid yet, by someone with `billing.adjustment.manage`. They become lines of the invoice (`extra`, `discount`). A discount never takes the total below zero, and it is left out of the tariffs sent to E-Klaim.
- **A note** of the facility stands at the foot of every invoice and bill, for example its bank account.

## Paying in parts

`POST .../invoices/{id}/pay` takes three parts that add up to the total:

1. `deposit_amount`: taken off what the patient left in advance;
2. `receivable`: what stays owed, by the patient or by a guarantor;
3. the rest, paid now in cash, by card, or by a transfer the cashier saw on the account.

When nothing is left to pay now, the payment's method is `deposit` or `receivable`. A virtual account or QRIS always covers the whole invoice.

Voiding an invoice puts the deposit back and cancels what was owed. It is refused once something was paid on the receivable.

## Deposits

A deposit is a list of times it went up or down (`received`, `refunded`, `applied`, `returned`); its balance is their sum. Rows are never changed, and the balance never goes below zero.

## Receivables

| Kind      | Where it comes from                                         | Who owes it                      |
| --------- | ----------------------------------------------------------- | -------------------------------- |
| `invoice` | the part of an invoice that stays owed, and every BPJS visit | patient, guarantor or BPJS       |
| `service` | a service outside a visit, such as a check-up for a company | guarantor or a person by name    |
| `loan`    | money lent, such as to staff                                | guarantor or a person by name    |

Payments are recorded until nothing is left. A payment may carry a `difference`: above zero, a part is written off, which needs `billing.receivable.approve`; below zero, more was paid than owed, as BPJS may do when the claim is worth more than the hospital's tariffs.

Several open receivables of one guarantor, or of BPJS, go on one bill. A bill is a draft until someone with `billing.receivable.approve` approves it; then it can be paid as a whole. Payments that differ are recorded on each receivable.

## Shifts

A cashier opens a shift with the cash in the drawer and closes it with the cash counted. Rosela adds up what that user took and gave back in between (`billing.cash_event`) and keeps the difference. Taking payments does not require an open shift.

## Journals

Deposits, services, loans and payments of receivables are journalised at once, using the posting rules on the finance page. When a rule is missing, the journal waits on that page and is made by "Jurnalkan yang tertinggal" once the rule is set. The new rules are `payment.transfer`, `payment.deposit` (a liability), `payment.receivable`, `line.extra`, `line.discount`, `receivable.service`, `receivable.loan` and `receivable.difference`.

| Event                     | Debit                                         | Credit                                              |
| ------------------------- | --------------------------------------------- | --------------------------------------------------- |
| deposit received          | the method's account                          | `payment.deposit`                                   |
| invoice paid              | method, `payment.deposit`, `payment.receivable` | the line kinds                                    |
| service outside a visit   | `payment.receivable`                          | `receivable.service`                                |
| loan                      | `receivable.loan`                             | the method's account                                |
| receivable paid           | the method's account, `receivable.difference` | `payment.receivable`, `payment.bpjs` or `receivable.loan` |
