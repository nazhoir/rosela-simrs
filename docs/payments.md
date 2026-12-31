# Bank payments (SNAP BI)

Rosela can take payments from self-paying patients through the facility's bank with the SNAP
standard (Standar Nasional Open API Pembayaran) of Bank Indonesia:

- **Virtual account**: a closed-amount virtual account per invoice. The number is the bank's
  company prefix (partner service ID) followed by Rosela's 12-digit reference.
- **Dynamic QRIS**: a QR code per invoice, up to Bank Indonesia's per-transaction limit of
  Rp10.000.000. Larger bills use a virtual account.
- **Account statement (host-to-host)**: the statement of the facility's account for a day, read on
  request and matched with the payments for reconciliation.

Card payments stay on the bank's EDC terminal; Rosela never sees card numbers.

## Setting up

Under Pembayaran bank, Pengaturan bank (permission `billing.gateway.manage`), the facility enters
what its bank gives it: the API address, client key and client secret, its RSA private key
(PKCS#8 PEM; the bank holds the public key), the channel ID, the virtual account company code,
the QRIS merchant ID, the account number for statements, which methods to offer and how long a
virtual account or QR code stays payable. The client secret, the private key and the
notification secret are encrypted with the installation's data key and never shown again.

The bank is given Rosela's notification address, `/api/v1/payments/snap/{facility_id}/notify`
behind the facility's own Rosela address, and the notification secret.

## How a payment goes

1. The cashier picks Transfer bank atau QRIS on an invoice. Rosela recomputes the invoice, checks
   the total the cashier sees, and asks the bank for a virtual account or a QR code. One request
   per invoice can be pending at a time.
2. The patient pays. The bank sends a notification. Rosela checks its signature and queues a
   status inquiry; the notification alone never marks anything paid.
3. The status inquiry confirms the payment, and the invoice is paid with the bank method and the
   virtual account number or QRIS reference. The cashier can also press Periksa pembayaran.
4. When the invoice total changed after the request, the bank payment is kept as paid with a
   mismatch and the invoice stays open, for the cashier to settle the difference with the patient.
5. A pending request can be cancelled; Rosela asks the bank once more first, so a payment made
   meanwhile is still recorded. The bank keeps its own record until it expires there.
6. Once a request's time is up, the worker asks the bank one last time, within the hour, also when
   the request was cancelled here. A payment whose notification was late or lost is recorded then.

Under Rekonsiliasi (permission `billing.statement.reconcile`) the statement of a day is read
from the bank. Lines already read are not stored twice. Money in that names a payment's reference
or virtual account number and has its amount is matched automatically; other lines can be
matched by hand, and paid requests not yet on the statement are listed.

## Paying suppliers

With _Transfer keluar_ on, debts to a supplier or creditor can be paid from the facility's account
at the same bank:

1. Someone with `finance.payable.manage` writes down the account of the payee on _Rekening penerima_.
   _Periksa_ asks the bank whose account it is and keeps the answer beside the name that was typed.
2. The same person picks debts on _Utang_ and asks for a transfer: within the bank, online, by SKNBI or
   by RTGS. From then on those debts can't be paid or changed another way.
3. Someone else with `finance.transfer.approve` sees the account, the name the bank gave, when and by
   whom the account was last changed, and approves. Nobody approves their own request; the database
   refuses it too.
4. The approval is written down first and then sent to the bank, once. When the bank confirms, the
   debts are paid and journalised with the bank's reference. When it refuses, the debts are free again.

Without a clear answer (a timeout, an error of the bank) the transfer waits as _Menunggu jawaban
bank_. The money may have gone, so it is never sent again. _Periksa status_ asks the bank, and the
worker does so every hour. Only when the bank says it failed, or still knows nothing of it 15 minutes
after the approval, does it count as failed.

What the bank charges for a transfer is not booked by itself; it shows on the account statement.

## Signatures

- Access token (`/snap/v1.0/access-token/b2b`): `X-SIGNATURE` is SHA256withRSA over
  `client_key|X-TIMESTAMP` with the facility's private key.
- Transactions: `X-SIGNATURE` is Base64 HMAC-SHA512 with the client secret over
  `POST:path:access_token:lowercase(hex(sha256(minified body))):X-TIMESTAMP`, with
  `Authorization: Bearer`, `X-PARTNER-ID`, `X-EXTERNAL-ID` and `CHANNEL-ID`.
- Notifications to Rosela: `X-SIGNATURE` is Base64 HMAC-SHA512 with the notification secret over
  `POST:path:lowercase(hex(sha256(minified body))):X-TIMESTAMP`. This is Rosela's own contract;
  banks that sign notifications another way need an adapter.

The client lives in `crates/payments-snap` (Apache-2.0) on the provider interface of
`crates/payments-core`, so other adapters can be written without AGPL obligations.

## Not checked yet

Everything above was tested against a mock bank only. Paths, field names, status codes (such as
`paymentFlagStatus` for virtual accounts and `latestTransactionStatus` for QRIS), the padding of
the customer number, the statement's fields and the notification signature differ between banks.
Check them against the documentation and sandbox of the facility's bank before production.
Deleting a virtual account at the bank on cancel, refunds and partial payments are not done.
