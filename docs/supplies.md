# Supplies and purchasing

The store for everything but drugs: office, household and technical goods (`general`), the kitchen
(`kitchen`), equipment and furniture until it is handed to a unit (`asset`) and goods for [the shop](shop.md)
(`shop`). Purchase proposals and orders are made here for drugs too (`pharmacy`), but
drugs are received by batch in the pharmacy store.

Everything on paper is one kind of document with lines:

| Kind | Number | Moves stock | Follows |
| --- | --- | --- | --- |
| `request`: a unit asks for goods | PB | no | |
| `issue`: goods handed to a unit | BK | out | an approved request |
| `proposal`: to buy | PP | no | |
| `order`: to a supplier | SP | no | an approved proposal |
| `receipt`: from a supplier | TB | in | an open order |
| `grant`: given to the facility | HB | in | |
| `supplier_return` | RS | out | |
| `disposal`: broken, expired, lost | BM | out | |
| `count`: sets the stock to what was found | OB | both | |
| `sale`: sold in the shop, made there | TK | out | |
| `sale_return`: brought back to the shop | RT | in | the sale |

Following another document is optional: a receipt without an order and an issue without a request
are fine. A document that is followed is `done` once all of what was granted is taken; the store can
also end it earlier.

- A document that moves stock does so when it is made and never changes. A mistake is put right
  with the opposite document or a count.
- The stock has an average purchase price, worked out again at every receipt and grant. Issues,
  returns and disposals go out at that price.
- Stock cannot go below zero. Items are locked while they move, so two issues at once cannot take
  the same goods.

## Permissions

`supply.request.create` lets a unit ask for goods and see its own requests. `supply.stock.read`
reads everything, `supply.stock.manage` runs the store, `supply.document.approve` decides on
requests and proposals. The role `logistics_officer` runs the store but does not decide.

Suppliers are shared with the pharmacy store.
