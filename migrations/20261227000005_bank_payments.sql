-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: bank payments over SNAP BI. The cashier can issue a closed
-- amount virtual account or a dynamic QRIS for an open invoice of a
-- self-paying patient. The bank's notification only triggers a status
-- inquiry; the invoice is paid once the inquiry confirms the payment. The
-- account statement (host-to-host) is read for reconciliation and matched
-- with the payments. Credentials are per facility, and the client secret,
-- the private key and the notification secret are encrypted with the
-- installation's data key.

ALTER TABLE billing.payment DROP CONSTRAINT payment_method_check;
ALTER TABLE billing.payment ADD CONSTRAINT payment_method_check
    CHECK (method IN ('cash', 'edc', 'bpjs', 'virtual_account', 'qris'));
ALTER TABLE billing.payment ADD COLUMN bank_reference text;
ALTER TABLE billing.payment ADD CONSTRAINT payment_bank_reference_check
    CHECK ((method IN ('virtual_account', 'qris')) = (bank_reference IS NOT NULL));

CREATE TABLE billing.payment_gateway (
    facility_id        uuid PRIMARY KEY REFERENCES core.facility (id),
    enabled            boolean NOT NULL DEFAULT false,
    bank_name          text NOT NULL,
    base_url           text NOT NULL,
    client_key         text NOT NULL,
    -- AES-GCM with the facility id as associated data; never returned.
    client_secret      bytea NOT NULL,
    private_key        bytea NOT NULL,
    notify_secret      bytea NOT NULL,
    channel_id         text NOT NULL,
    partner_service_id text NOT NULL CHECK (partner_service_id ~ '^[0-9]{1,8}$'),
    merchant_id        text NOT NULL,
    account_no         text NOT NULL,
    va_enabled         boolean NOT NULL DEFAULT true,
    qris_enabled       boolean NOT NULL DEFAULT true,
    -- How long a virtual account or QR code stays payable.
    valid_minutes      integer NOT NULL DEFAULT 60 CHECK (valid_minutes BETWEEN 5 AND 10080),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    updated_by         uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE billing.payment_reference_counter (
    facility_id uuid PRIMARY KEY REFERENCES core.facility (id),
    last_value  bigint NOT NULL
);

CREATE TABLE billing.payment_request (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    invoice_id         uuid NOT NULL REFERENCES billing.invoice (id),
    -- Digits only: also the customer number of a virtual account.
    reference          text NOT NULL CHECK (reference ~ '^[0-9]{6,20}$'),
    method             text NOT NULL CHECK (method IN ('virtual_account', 'qris')),
    amount             numeric(18, 2) NOT NULL CHECK (amount > 0),
    status             text NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'paid', 'expired', 'cancelled')),
    provider_reference text NOT NULL,
    virtual_account_no text,
    qr_content         text,
    expires_at         timestamptz NOT NULL,
    created_by         uuid NOT NULL REFERENCES iam.user_account (id),
    created_at         timestamptz NOT NULL DEFAULT now(),
    checked_at         timestamptz,
    paid_at            timestamptz,
    -- Paid at the bank but the invoice total had changed since.
    mismatch           boolean NOT NULL DEFAULT false,
    UNIQUE (facility_id, reference),
    CHECK ((method = 'virtual_account') = (virtual_account_no IS NOT NULL)),
    CHECK ((method = 'qris') = (qr_content IS NOT NULL)),
    CHECK ((status = 'paid') = (paid_at IS NOT NULL))
);
CREATE UNIQUE INDEX payment_request_one_pending ON billing.payment_request (invoice_id)
    WHERE status = 'pending';
CREATE INDEX payment_request_day ON billing.payment_request (facility_id, created_at);

ALTER TABLE billing.payment ADD COLUMN request_id uuid REFERENCES billing.payment_request (id);

CREATE TABLE billing.statement_line (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    account_no     text NOT NULL,
    bank_reference text NOT NULL,
    booked_at      timestamptz NOT NULL,
    amount         numeric(18, 2) NOT NULL,
    description    text NOT NULL,
    request_id     uuid REFERENCES billing.payment_request (id),
    matched_at     timestamptz,
    imported_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, account_no, bank_reference)
);
CREATE UNIQUE INDEX statement_line_request ON billing.statement_line (request_id)
    WHERE request_id IS NOT NULL;
CREATE INDEX statement_line_day ON billing.statement_line (facility_id, booked_at);

INSERT INTO iam.permission (code, description) VALUES
    ('billing.gateway.manage', 'Set up bank payments (SNAP)'),
    ('billing.statement.reconcile', 'Read the bank statement and reconcile payments');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'billing.gateway.manage'), ('system_admin', 'billing.statement.reconcile'),
    ('facility_admin', 'billing.gateway.manage'), ('facility_admin', 'billing.statement.reconcile')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

GRANT SELECT, INSERT, UPDATE ON billing.payment_gateway, billing.payment_reference_counter,
    billing.payment_request, billing.statement_line TO rosela_billing;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['billing.payment_gateway', 'billing.payment_reference_counter',
                             'billing.payment_request', 'billing.statement_line'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
