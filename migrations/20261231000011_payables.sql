-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What the facility owes and spends: invoices of suppliers and other debts,
-- requests for a budget, the daily cash book, and which accounts hold cash.

-- Days the supplier gives to pay an invoice.
ALTER TABLE pharmacy.supplier ADD COLUMN payment_days smallint NOT NULL DEFAULT 30
    CHECK (payment_days BETWEEN 0 AND 365);

-- Cash in hand and at the bank; the cash flow report follows these.
ALTER TABLE finance.account ADD COLUMN is_cash boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT account_cash_check CHECK (NOT is_cash OR kind = 'asset');
UPDATE finance.account a SET is_cash = true
FROM finance.posting_rule r
WHERE r.account_id = a.id AND a.kind = 'asset'
  AND r.key IN ('payment.cash', 'payment.transfer', 'payment.virtual_account', 'payment.qris');

-- ----- who is owed ---------------------------------------------------------------------

-- Those owed money who are not suppliers of goods: banks, lenders, landlords.
CREATE TABLE finance.creditor (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    phone       text,
    address     text,
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- Invoices a supplier handed in at one time, checked before they are paid.
CREATE TABLE finance.lodging (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    number          text NOT NULL,
    supplier_id     uuid NOT NULL REFERENCES pharmacy.supplier (id),
    lodged_on       date NOT NULL,
    -- The supplier's messenger.
    handed_by       text NOT NULL,
    note            text,
    status          text NOT NULL DEFAULT 'lodged' CHECK (status IN ('lodged', 'validated', 'rejected')),
    created_by      uuid NOT NULL REFERENCES iam.user_account (id),
    created_at      timestamptz NOT NULL DEFAULT now(),
    decided_by      uuid REFERENCES iam.user_account (id),
    decided_at      timestamptz,
    decision_note   text,
    UNIQUE (facility_id, number),
    CHECK ((status = 'lodged') = (decided_at IS NULL)),
    CHECK ((decided_at IS NULL) = (decided_by IS NULL))
);

CREATE TABLE finance.payable (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    -- Goods bought, money borrowed, or another cost that is paid later.
    kind        text NOT NULL CHECK (kind IN ('purchase', 'loan', 'expense')),
    -- What kind of goods, for a purchase.
    domain      text CHECK (domain IN ('pharmacy', 'general', 'kitchen', 'asset')),
    supplier_id uuid REFERENCES pharmacy.supplier (id),
    creditor_id uuid REFERENCES finance.creditor (id),
    -- The goods receipt it follows from; none for a debt entered by hand.
    receipt_id  uuid UNIQUE REFERENCES pharmacy.receipt (id),
    document_id uuid UNIQUE REFERENCES supply.document (id),
    lodging_id  uuid REFERENCES finance.lodging (id),
    -- What it was booked on, when no posting rule says so.
    account_id  uuid REFERENCES finance.account (id),
    invoice_no  text,
    description text NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    -- What has been settled so far, payments and deductions together.
    settled     numeric(18, 2) NOT NULL DEFAULT 0 CHECK (settled >= 0),
    status      text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'settled', 'void')),
    issued_on   date NOT NULL,
    due_on      date NOT NULL,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((kind = 'purchase') = (domain IS NOT NULL)),
    CHECK ((kind = 'purchase') = (supplier_id IS NOT NULL)),
    CHECK ((kind = 'purchase') = (creditor_id IS NULL)),
    CHECK (kind = 'purchase' OR account_id IS NOT NULL),
    CHECK (settled <= amount),
    CHECK (status = 'void' OR (status = 'settled') = (settled = amount)),
    CHECK (due_on >= issued_on)
);
CREATE INDEX payable_open ON finance.payable (facility_id, status, due_on);
CREATE INDEX payable_supplier ON finance.payable (supplier_id);
CREATE INDEX payable_lodging ON finance.payable (lodging_id);

-- One row for each debt a payment covers; rows of one payment share its
-- number. Rows are never changed.
CREATE TABLE finance.payable_payment (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    payable_id  uuid NOT NULL REFERENCES finance.payable (id),
    number      text NOT NULL,
    paid_on     date NOT NULL,
    method      text NOT NULL CHECK (method IN ('cash', 'transfer')),
    -- The account it was paid from; none for that of the method's posting
    -- rule.
    account_id  uuid REFERENCES finance.account (id),
    amount      numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- What the supplier let off, such as a discount or returned goods.
    deduction   numeric(18, 2) NOT NULL DEFAULT 0 CHECK (deduction >= 0),
    reference   text,
    note        text,
    paid_by     uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number, payable_id),
    CHECK (amount + deduction > 0)
);
CREATE INDEX payable_payment_of ON finance.payable_payment (payable_id);
CREATE INDEX payable_payment_day ON finance.payable_payment (facility_id, paid_on);

-- ----- requests for a budget -----------------------------------------------------------

CREATE TABLE finance.cost_request (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    number          text NOT NULL,
    unit_id         uuid REFERENCES core.unit (id),
    urgency         text NOT NULL CHECK (urgency IN ('normal', 'urgent', 'emergency')),
    purpose         text NOT NULL,
    -- What it brings or why it is needed.
    reason          text,
    needed_on       date,
    status          text NOT NULL DEFAULT 'submitted'
        CHECK (status IN ('submitted', 'approved', 'rejected', 'paid', 'cancelled')),
    amount          numeric(18, 2) NOT NULL CHECK (amount > 0),
    approved_amount numeric(18, 2) CHECK (approved_amount > 0 AND approved_amount <= amount),
    created_by      uuid NOT NULL REFERENCES iam.user_account (id),
    created_at      timestamptz NOT NULL DEFAULT now(),
    decided_by      uuid REFERENCES iam.user_account (id),
    decided_at      timestamptz,
    decision_note   text,
    UNIQUE (facility_id, number),
    CHECK (status NOT IN ('approved', 'paid') OR approved_amount IS NOT NULL)
);
CREATE INDEX cost_request_list ON finance.cost_request (facility_id, status, created_at);

CREATE TABLE finance.cost_request_line (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    request_id  uuid NOT NULL REFERENCES finance.cost_request (id),
    position    smallint NOT NULL,
    description text NOT NULL,
    quantity    numeric(12, 2) NOT NULL CHECK (quantity > 0),
    unit        text,
    unit_price  numeric(18, 2) NOT NULL CHECK (unit_price >= 0)
);
CREATE INDEX cost_request_line_of ON finance.cost_request_line (request_id);

-- ----- the daily cash book -------------------------------------------------------------

CREATE TABLE finance.cash_category (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('income', 'expense')),
    code        text NOT NULL,
    name        text NOT NULL,
    account_id  uuid NOT NULL REFERENCES finance.account (id),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE finance.cash_entry (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('income', 'expense')),
    category_id uuid NOT NULL REFERENCES finance.cash_category (id),
    entry_date  date NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    method      text NOT NULL CHECK (method IN ('cash', 'transfer')),
    -- The account it went through; none for that of the method's rule.
    account_id  uuid REFERENCES finance.account (id),
    -- Who paid or was paid.
    party       text,
    description text NOT NULL,
    reference   text,
    -- The budget request it pays out.
    request_id  uuid REFERENCES finance.cost_request (id),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    voided_by   uuid REFERENCES iam.user_account (id),
    voided_at   timestamptz,
    void_reason text,
    UNIQUE (facility_id, number),
    CHECK ((voided_at IS NULL) = (voided_by IS NULL)),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL)),
    CHECK (request_id IS NULL OR kind = 'expense')
);
CREATE INDEX cash_entry_day ON finance.cash_entry (facility_id, entry_date);
CREATE UNIQUE INDEX cash_entry_request ON finance.cash_entry (request_id) WHERE voided_at IS NULL;

-- Money paid out of or put into the drawer belongs to the shift too. An
-- entry that names its own account did not go through the drawer.
CREATE OR REPLACE VIEW billing.cash_event WITH (security_invoker = true) AS
    SELECT p.facility_id, p.received_by AS user_id, p.received_at AS at, 'invoice'::text AS source,
           p.method, p.amount - p.deposit_amount - p.receivable_amount AS amount,
           i.number, i.patient_id
    FROM billing.payment p
    JOIN billing.invoice i ON i.id = p.invoice_id
    WHERE i.status = 'paid' AND p.method NOT IN ('deposit', 'receivable')
    UNION ALL
    SELECT d.facility_id, d.created_by, d.created_at, 'deposit', d.method, d.amount, d.number,
           d.patient_id
    FROM billing.deposit d
    WHERE d.method IS NOT NULL
    UNION ALL
    SELECT r.facility_id, r.received_by, r.created_at, 'receivable', r.method, r.amount, r.number,
           v.patient_id
    FROM billing.receivable_payment r
    JOIN billing.receivable v ON v.id = r.receivable_id
    WHERE r.method IS NOT NULL
    UNION ALL
    SELECT y.facility_id, y.paid_by, y.created_at, 'payable', y.method, -y.amount, y.number,
           NULL::uuid
    FROM finance.payable_payment y
    WHERE y.account_id IS NULL AND y.amount > 0
    UNION ALL
    SELECT c.facility_id, c.created_by, c.created_at, 'cash_book', c.method,
           CASE WHEN c.kind = 'income' THEN c.amount ELSE -c.amount END, c.number, NULL::uuid
    FROM finance.cash_entry c
    WHERE c.account_id IS NULL AND c.voided_at IS NULL;

ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check
    CHECK (source IN ('manual', 'invoice', 'invoice_void', 'reversal', 'deposit', 'receivable',
                      'receivable_payment', 'payable', 'payable_change', 'payable_payment',
                      'cash_entry', 'cash_entry_void'));

-- ----- rights ----------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('finance.payable.read', 'View what the facility owes'),
    ('finance.payable.manage', 'Record debts, hand-ins of invoices and payments to suppliers'),
    ('finance.payable.validate', 'Validate invoices that suppliers handed in'),
    ('finance.cash.manage', 'Keep the daily cash book and pay out approved requests'),
    ('finance.cost_request.create', 'Ask for a budget'),
    ('finance.cost_request.approve', 'Approve or refuse requests for a budget');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'finance.payable.read'), ('system_admin', 'finance.payable.manage'),
    ('system_admin', 'finance.payable.validate'), ('system_admin', 'finance.cash.manage'),
    ('system_admin', 'finance.cost_request.create'), ('system_admin', 'finance.cost_request.approve'),
    ('facility_admin', 'finance.payable.read'), ('facility_admin', 'finance.payable.validate'),
    ('facility_admin', 'finance.cost_request.create'),
    ('facility_admin', 'finance.cost_request.approve'),
    ('accountant', 'finance.payable.read'), ('accountant', 'finance.payable.manage'),
    ('accountant', 'finance.cash.manage'), ('accountant', 'finance.cost_request.create')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;
-- Whoever asks for goods may ask for a budget.
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT role_id, 'finance.cost_request.create' FROM iam.role_permission
WHERE permission_code = 'supply.request.create'
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['finance.creditor', 'finance.lodging', 'finance.payable',
                             'finance.payable_payment', 'finance.cost_request',
                             'finance.cost_request_line', 'finance.cash_category',
                             'finance.cash_entry'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
-- Money that was paid is never rewritten.
REVOKE UPDATE ON finance.payable_payment FROM rosela_finance;
GRANT USAGE ON SCHEMA finance TO rosela_billing;
GRANT SELECT ON finance.payable_payment, finance.cash_entry TO rosela_billing;
