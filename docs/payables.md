# Payables, the cash book and budgets

## Debts to suppliers

Goods received from a supplier become a debt at once, in the same transaction: drugs on the pharmacy stock page and supplies, kitchen goods and assets on the logistics page. The debt falls due after the supplier's payment days (30 unless changed). Goods without a price and grants owe nothing.

When the invoice comes with tax or shipping, the open debt is changed to match it. A debt that was not paid at all can be cancelled, for example when all goods went back.

Suppliers often hand in several invoices at once. They go on one slip, which can be printed as a receipt. Someone with `finance.payable.validate` checks them; until then they cannot be paid, and afterwards they cannot be changed. Invoices that are sent back return to the list. Handing in is not required to pay.

One payment covers one or more debts to the same supplier, in full or in part. A deduction is what the supplier lets off, such as a discount or goods sent back.

## Other debts

Loans and costs that are paid later, such as rent, are written down by hand with a creditor. So are invoices from before Rosela was used. A loan names the cash account the money came in on, a cost the account it is booked on.

## The cash book

Other income and daily expenses are recorded with a category, which points to an account. An entry is never changed; it is cancelled with a reason, and its journal is reversed.

Money paid in cash without naming an account comes out of the drawer of whoever records it, so it counts in that user's cashier shift. Naming an account, such as petty cash, leaves the drawer alone.

## Requests for a budget

Whoever has `finance.cost_request.create` asks for a budget line by line and sees only their own requests. Someone with `finance.cost_request.approve` grants all or part of it, or refuses with a reason. It is then paid out through the cash book. Cancelling that entry makes the request wait for its payment again.

## Journals

| Event                      | Debit                                | Credit                                                    |
| -------------------------- | ------------------------------------ | --------------------------------------------------------- |
| goods received             | `purchase.<domain>`                  | `payable.supplier`                                        |
| loan                       | the cash account                     | `payable.other`                                           |
| cost paid later            | the account chosen                   | `payable.other`                                           |
| payment                    | `payable.supplier`, `payable.other`  | the method's account or the one named, `payable.difference` |
| expense                    | the category's account               | the method's account or the one named                     |
| other income               | the method's account or the one named | the category's account                                   |

A purchase may be booked on a stock account (an asset) or straight on an expense. Rosela does not journalise the use of stock. With a stock account, book the use at the end of each period from the stock value.

## Cash flow

The cash flow report follows the accounts marked as cash. It lists the other accounts of every journal that touched one of them: what came in, what went out, and the balances before and after. Accounts that the rules for cash, transfers, virtual accounts or QRIS pointed to were marked during the upgrade.
