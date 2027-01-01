-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Payments to suppliers and creditors sent through the facility's bank: the
-- account each of them is paid on, and transfers that a second person
-- approves before the bank hears of them.

ALTER TABLE billing.payment_gateway
    ADD COLUMN transfer_enabled boolean NOT NULL DEFAULT false;

CREATE TABLE finance.payee_account (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    supplier_id  uuid REFERENCES pharmacy.supplier (id),
    creditor_id  uuid REFERENCES finance.creditor (id),
    -- As the national list has it, such as 008, or a BIC.
    bank_code    text NOT NULL CHECK (bank_code ~ '^[0-9A-Z]{3,11}$'),
    bank_name    text NOT NULL,
    account_no   text NOT NULL CHECK (account_no ~ '^[0-9]{5,34}$'),
    -- At the bank the facility pays from.
    same_bank    boolean NOT NULL,
    holder_name  text NOT NULL,
    holder_kind  text NOT NULL CHECK (holder_kind IN ('person', 'business')),
    -- The name the bank answered with for this number.
    checked_name text,
    checked_at   timestamptz,
    updated_at   timestamptz NOT NULL DEFAULT now(),
    updated_by   uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK ((supplier_id IS NULL) <> (creditor_id IS NULL)),
    CHECK ((checked_name IS NULL) = (checked_at IS NULL)),
    UNIQUE (facility_id, supplier_id),
    UNIQUE (facility_id, creditor_id)
);

CREATE TABLE finance.bank_transfer (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    number         text NOT NULL,
    supplier_id    uuid REFERENCES pharmacy.supplier (id),
    creditor_id    uuid REFERENCES finance.creditor (id),
    -- The account as it was when the transfer was asked for.
    bank_code      text NOT NULL,
    bank_name      text NOT NULL,
    account_no     text NOT NULL,
    holder_name    text NOT NULL,
    holder_kind    text NOT NULL CHECK (holder_kind IN ('person', 'business')),
    service        text NOT NULL CHECK (service IN ('internal', 'online', 'clearing', 'rtgs')),
    purpose        text CHECK (purpose IN ('purchase', 'investment', 'wealth', 'other')),
    amount         numeric(18, 2) NOT NULL CHECK (amount > 0),
    remark         text NOT NULL,
    -- The account of the books it is paid from; none for that of transfers.
    account_id     uuid REFERENCES finance.account (id),
    -- 'sending' lasts until the bank says what became of it. It is never
    -- sent a second time.
    status         text NOT NULL DEFAULT 'requested'
        CHECK (status IN ('requested', 'rejected', 'sending', 'paid', 'failed')),
    -- What the bank knows it by.
    reference      text NOT NULL UNIQUE,
    bank_reference text,
    error          text,
    requested_by   uuid NOT NULL REFERENCES iam.user_account (id),
    requested_at   timestamptz NOT NULL DEFAULT now(),
    decided_by     uuid REFERENCES iam.user_account (id),
    decided_at     timestamptz,
    decision_note  text,
    finished_at    timestamptz,
    UNIQUE (facility_id, number),
    CHECK ((supplier_id IS NULL) <> (creditor_id IS NULL)),
    CHECK ((status = 'requested') = (decided_at IS NULL)),
    CHECK ((decided_by IS NULL) = (decided_at IS NULL)),
    CHECK ((status IN ('paid', 'failed')) = (finished_at IS NOT NULL)),
    -- Someone else approves; whoever asked may only take it back.
    CHECK (status IN ('requested', 'rejected') OR decided_by <> requested_by)
);
CREATE INDEX bank_transfer_day ON finance.bank_transfer (facility_id, requested_at);
CREATE INDEX bank_transfer_open ON finance.bank_transfer (decided_at) WHERE status = 'sending';

CREATE TABLE finance.bank_transfer_line (
    transfer_id uuid NOT NULL REFERENCES finance.bank_transfer (id),
    payable_id  uuid NOT NULL REFERENCES finance.payable (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    PRIMARY KEY (transfer_id, payable_id)
);
CREATE INDEX bank_transfer_line_of ON finance.bank_transfer_line (payable_id);

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['finance.payee_account', 'finance.bank_transfer',
                             'finance.bank_transfer_line'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

INSERT INTO iam.permission (code, description) VALUES
    ('finance.transfer.approve', 'Approve payments that go out through the bank');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'finance.transfer.approve'
FROM iam.role_permission WHERE permission_code = 'finance.cost_request.approve'
ON CONFLICT DO NOTHING;
