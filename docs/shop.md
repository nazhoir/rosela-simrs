# The shop

Goods sold to visitors and staff at the counter of the facility.

Its goods are one more kind of supplies (`shop`): they are proposed, ordered, received, counted and
returned to a supplier on the page of the store (see [Supplies](supplies.md)), and what a supplier is
owed for them is followed with the other debts. The page "Toko" holds what is particular to selling.

## Prices and members

An item sells at a price of its own. Without one it sells at its average purchase price plus the
markup of the shop, rounded up to a whole rupiah, so the price follows what the goods cost. Until a
markup is set it is zero.

A member has a discount in percent that comes off every sale, rounded down to a whole rupiah.

## A sale

A sale is a document of the store (`sale`, number TK) that moves the goods and holds the money. It is
paid at once in cash, by EDC or by transfer, and counts in the shift of whoever sold it. Otherwise the
buyer owes it: it becomes a receivable of the kind "shop sale", collected like any other (see
[Receivables](receivables.md)).

The page sends the total that the buyer was told. When a price changed meanwhile, nothing is sold and
the page shows the new prices. A discount besides the member's own needs `billing.adjustment.manage`.

A barcode scanner that types the code of an item followed by Enter adds the item to the sale. Give the
item the printed barcode as its code for that.

## Goods brought back

Goods come back to the stock (`sale_return`, number RT) up to what was sold. Their worth is the price
less their part of the discount. It comes off what is still owed first, and the rest is paid back.

## Journal and reports

The journal puts the total on the payment method or on receivables, and the income on the rule
`shop.income`. Goods received for the shop use the rule `purchase.shop`. A facility that had its
accounts before the shop has to set both rules on the finance page. As with the other goods, the cost of
what was sold is not journalised.

The pivot dataset `shop_sales` counts sales less returns, with cost and margin for whoever may see
costs.

## Rights

`shop.sale.read` shows sales, prices and members, `shop.sale.manage` sells and takes back, and
`shop.price.manage` sets prices, the markup and members. The role `logistics_officer` has all three.
