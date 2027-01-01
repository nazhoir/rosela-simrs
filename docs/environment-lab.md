# Environmental laboratory

Page _Lab kesehatan lingkungan_ (`/environment-lab`), schema `envlab`. It tests samples of water, waste water,
air or food for customers. No patient is involved, so it shares nothing with the clinical laboratory but the
people.

## Set up

1. **Parameters**: name, category, method, unit and price.
2. **Kinds of sample**: the regulation, and a lower or upper limit per parameter, or the expected word for a
   result that is not a number. Limits differ between regulations and change, so none are seeded.
3. **Customers**.

## A sample

| Status     | What happens                                                                         |
| ---------- | ------------------------------------------------------------------------------------ |
| `received` | Taken in with where, when and by whom it was sampled. Can still be corrected.         |
| `refused`  | Cannot be tested, with the reason.                                                   |
| `testing`  | Accepted: the tests, their price and their limits are copied, and an analyst named.  |
| `verified` | Someone else than who entered the results checked them all.                          |
| `released` | Validated. The certificate can be printed and nothing changes any more.              |

Verified results, or results still being entered, can go back to the analyst with a reason.

Results are typed as they are reported: `7,2`, `< 0,01`, `> 2400`, `tidak berbau`. `meets` in
`rosela_domain::envlab` holds them against the limit. A result such as `< 0,1` against a limit of 0.05 says
nothing either way and gets no verdict.

## Payment

The whole price is paid at once, before or after the tests, in cash or by transfer. The journal puts it on
the account of the posting rule `receivable.service` (income from services outside a visit). A payment can be
voided, which reverses the journal.

## Rights and reports

`envlab.sample.manage` for the laboratory, `envlab.result.validate` to verify and release,
`envlab.payment.record` for payments. Report data: _Sampel lingkungan_, _Uji sampel lingkungan_,
_Pembayaran uji lingkungan_.
