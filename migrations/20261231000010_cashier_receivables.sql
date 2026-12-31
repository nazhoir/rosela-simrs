-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The cashier beyond one payment per invoice: extra charges and discounts,
-- deposits patients leave in advance, payers other than BPJS (insurers,
-- companies), what is owed after a visit and how it is collected, and the
-- cash count of each shift.

CREATE TABLE billing.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL,
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, kind, year)
);

-- ----- extra charges and discounts ---------------------------------------------------

CREATE TABLE billing.adjustment (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    visit_id    uuid NOT NULL REFERENCES visit.visit (id),
    kind        text NOT NULL CHECK (kind IN ('extra', 'discount')),
    description text NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    removed_by  uuid REFERENCES iam.user_account (id),
    removed_at  timestamptz,
    CHECK ((removed_at IS NULL) = (removed_by IS NULL))
);
CREATE INDEX adjustment_visit ON billing.adjustment (visit_id);

ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_kind_check;
ALTER TABLE billing.invoice_line ADD CONSTRAINT invoice_line_kind_check
    CHECK (kind IN ('registration', 'consultation', 'procedure', 'drug', 'laboratory', 'radiology',
                    'room', 'doctor_visit', 'surgery', 'extra', 'discount'));
-- A discount is a line below zero; every other line is not.
ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_unit_price_check;
ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_amount_check;
ALTER TABLE billing.invoice_line ADD CONSTRAINT invoice_line_amount_check
    CHECK (CASE WHEN kind = 'discount' THEN unit_price <= 0 AND amount <= 0
                ELSE unit_price >= 0 AND amount >= 0 END);

-- ----- other payers ------------------------------------------------------------------

CREATE TABLE billing.guarantor (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    kind         text NOT NULL CHECK (kind IN ('insurance', 'company', 'government', 'other')),
    code         text NOT NULL,
    name         text NOT NULL,
    contact      text,
    phone        text,
    email        text,
    address      text,
    -- Days a guarantor has to pay a bill.
    payment_days smallint NOT NULL DEFAULT 30 CHECK (payment_days BETWEEN 0 AND 365),
    is_active    boolean NOT NULL DEFAULT true,
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- ----- payments ------------------------------------------------------------------------

-- An invoice is still settled at once. Part of it may come from the
-- patient's deposit and part may stay owed; `method` is how the rest was
-- paid, or `deposit` or `receivable` when there was no rest.
ALTER TABLE billing.payment
    ADD COLUMN deposit_amount numeric(18, 2) NOT NULL DEFAULT 0 CHECK (deposit_amount >= 0),
    ADD COLUMN receivable_amount numeric(18, 2) NOT NULL DEFAULT 0 CHECK (receivable_amount >= 0),
    ADD CONSTRAINT payment_parts_check CHECK (deposit_amount + receivable_amount <= amount);
ALTER TABLE billing.payment DROP CONSTRAINT payment_method_check;
ALTER TABLE billing.payment ADD CONSTRAINT payment_method_check
    CHECK (method IN ('cash', 'edc', 'transfer', 'bpjs', 'virtual_account', 'qris', 'deposit', 'receivable'));
ALTER TABLE billing.payment DROP CONSTRAINT payment_bank_reference_check;
ALTER TABLE billing.payment ADD CONSTRAINT payment_bank_reference_check
    CHECK ((method IN ('virtual_account', 'qris', 'transfer')) = (bank_reference IS NOT NULL));

-- ----- deposits ------------------------------------------------------------------------

-- What a patient left in advance, one row for each time it went up or down.
-- Rows are never changed.
CREATE TABLE billing.deposit (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    number      text NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('received', 'refunded', 'applied', 'returned')),
    -- Above zero when the deposit grows.
    amount      numeric(18, 2) NOT NULL
        CHECK (CASE WHEN kind IN ('received', 'returned') THEN amount > 0 ELSE amount < 0 END),
    method      text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference   text,
    -- The invoice it paid, or whose cancellation gave it back.
    invoice_id  uuid REFERENCES billing.invoice (id),
    note        text,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((kind IN ('received', 'refunded')) = (method IS NOT NULL)),
    CHECK ((kind IN ('applied', 'returned')) = (invoice_id IS NOT NULL))
);
CREATE INDEX deposit_patient ON billing.deposit (patient_id);
CREATE INDEX deposit_day ON billing.deposit (facility_id, created_at);

-- ----- receivables ---------------------------------------------------------------------

-- A bill to a guarantor for several receivables.
CREATE TABLE billing.collection (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    debtor       text NOT NULL CHECK (debtor IN ('guarantor', 'bpjs')),
    guarantor_id uuid REFERENCES billing.guarantor (id),
    status       text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved', 'cancelled')),
    issued_on    date NOT NULL,
    due_on       date NOT NULL,
    note         text,
    created_by   uuid NOT NULL REFERENCES iam.user_account (id),
    created_at   timestamptz NOT NULL DEFAULT now(),
    approved_by  uuid REFERENCES iam.user_account (id),
    approved_at  timestamptz,
    UNIQUE (facility_id, number),
    CHECK ((debtor = 'guarantor') = (guarantor_id IS NOT NULL)),
    CHECK (due_on >= issued_on)
);

CREATE TABLE billing.receivable (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    number        text NOT NULL,
    kind          text NOT NULL CHECK (kind IN ('invoice', 'service', 'loan')),
    debtor        text NOT NULL CHECK (debtor IN ('patient', 'guarantor', 'bpjs', 'person')),
    patient_id    uuid REFERENCES patient.patient (id),
    guarantor_id  uuid REFERENCES billing.guarantor (id),
    -- Someone who is neither a patient nor a guarantor, such as staff.
    person_name   text,
    invoice_id    uuid UNIQUE REFERENCES billing.invoice (id),
    collection_id uuid REFERENCES billing.collection (id),
    category      text,
    description   text NOT NULL,
    amount        numeric(18, 2) NOT NULL CHECK (amount > 0),
    -- What has been settled so far, payments and differences together.
    settled       numeric(18, 2) NOT NULL DEFAULT 0,
    status        text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'settled', 'void')),
    issued_on     date NOT NULL,
    due_on        date NOT NULL,
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((kind = 'invoice') = (invoice_id IS NOT NULL)),
    CHECK (debtor <> 'guarantor' OR guarantor_id IS NOT NULL),
    CHECK (debtor <> 'patient' OR patient_id IS NOT NULL),
    CHECK ((debtor = 'person') = (person_name IS NOT NULL)),
    CHECK (settled <= amount AND (status = 'settled') = (settled = amount)),
    CHECK (due_on >= issued_on)
);
CREATE INDEX receivable_open ON billing.receivable (facility_id, status, due_on);
CREATE INDEX receivable_collection ON billing.receivable (collection_id);

CREATE TABLE billing.receivable_payment (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    receivable_id uuid NOT NULL REFERENCES billing.receivable (id),
    number        text NOT NULL,
    paid_on       date NOT NULL,
    method        text CHECK (method IN ('cash', 'edc', 'transfer')),
    amount        numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- Written off when above zero; paid on top of what was owed when below.
    difference    numeric(18, 2) NOT NULL DEFAULT 0,
    reference     text,
    note          text,
    received_by   uuid NOT NULL REFERENCES iam.user_account (id),
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((amount > 0) = (method IS NOT NULL)),
    CHECK (amount + difference > 0)
);
CREATE INDEX receivable_payment_of ON billing.receivable_payment (receivable_id);
CREATE INDEX receivable_payment_day ON billing.receivable_payment (facility_id, created_at);

-- ----- shifts --------------------------------------------------------------------------

CREATE TABLE billing.shift (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    user_id       uuid NOT NULL REFERENCES iam.user_account (id),
    opened_at     timestamptz NOT NULL DEFAULT now(),
    opening_cash  numeric(18, 2) NOT NULL CHECK (opening_cash >= 0),
    closed_at     timestamptz,
    -- The cash there should be, and what was counted.
    expected_cash numeric(18, 2),
    counted_cash  numeric(18, 2) CHECK (counted_cash >= 0),
    note          text,
    CHECK ((closed_at IS NULL) = (counted_cash IS NULL)),
    CHECK ((closed_at IS NULL) = (expected_cash IS NULL))
);
CREATE UNIQUE INDEX shift_open_once ON billing.shift (facility_id, user_id) WHERE closed_at IS NULL;
CREATE INDEX shift_day ON billing.shift (facility_id, opened_at);

-- Every time money came in or went out at a counter, in one list.
CREATE VIEW billing.cash_event WITH (security_invoker = true) AS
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
    WHERE r.method IS NOT NULL;

-- Text at the foot of every invoice, such as the bank account to pay to.
CREATE TABLE billing.setting (
    facility_id  uuid PRIMARY KEY REFERENCES core.facility (id),
    invoice_note text
);

-- ----- journals ------------------------------------------------------------------------

ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check
    CHECK (source IN ('manual', 'invoice', 'invoice_void', 'reversal', 'deposit', 'receivable',
                      'receivable_payment'));
DROP INDEX finance.journal_source_once;
CREATE UNIQUE INDEX journal_source_once ON finance.journal (source, source_id)
    WHERE source <> 'manual';
ALTER TABLE finance.posting_rule DROP CONSTRAINT posting_rule_key_check;
ALTER TABLE finance.posting_rule ADD CONSTRAINT posting_rule_key_check
    CHECK (key ~ '^[a-z]+\.[a-z_]+$');

-- Journals of anything but an invoice that wait for a posting rule, with
-- the rule keys and amounts of their lines.
CREATE TABLE finance.pending_entry (
    source      text NOT NULL,
    source_id   uuid NOT NULL,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    entry_date  date NOT NULL,
    description text NOT NULL,
    lines       jsonb NOT NULL,
    reason      text NOT NULL,
    noted_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (source, source_id)
);

-- ----- rights ----------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('billing.adjustment.manage', 'Add extra charges and discounts to an invoice'),
    ('billing.deposit.manage', 'Take and give back deposits'),
    ('billing.guarantor.manage', 'Maintain insurers and companies that pay for patients'),
    ('billing.receivable.read', 'View what patients, guarantors and others owe'),
    ('billing.receivable.manage', 'Bill receivables and record their payment'),
    ('billing.receivable.approve', 'Approve bills to guarantors');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'billing.adjustment.manage'), ('system_admin', 'billing.deposit.manage'),
    ('system_admin', 'billing.guarantor.manage'), ('system_admin', 'billing.receivable.read'),
    ('system_admin', 'billing.receivable.manage'), ('system_admin', 'billing.receivable.approve'),
    ('facility_admin', 'billing.adjustment.manage'), ('facility_admin', 'billing.guarantor.manage'),
    ('facility_admin', 'billing.receivable.read'), ('facility_admin', 'billing.receivable.approve'),
    ('accountant', 'billing.adjustment.manage'), ('accountant', 'billing.deposit.manage'),
    ('accountant', 'billing.guarantor.manage'), ('accountant', 'billing.receivable.read'),
    ('accountant', 'billing.receivable.manage'),
    ('cashier', 'billing.deposit.manage'), ('cashier', 'billing.receivable.read'),
    ('cashier', 'patient.patient.read')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['billing.document_counter', 'billing.adjustment', 'billing.guarantor',
                             'billing.deposit', 'billing.collection', 'billing.receivable',
                             'billing.receivable_payment', 'billing.shift', 'billing.setting',
                             'finance.pending_entry'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
-- Money that was received is never rewritten.
REVOKE UPDATE ON billing.deposit, billing.receivable_payment FROM rosela_billing;
GRANT DELETE ON finance.pending_entry TO rosela_finance;
GRANT SELECT ON billing.cash_event TO rosela_finance;
