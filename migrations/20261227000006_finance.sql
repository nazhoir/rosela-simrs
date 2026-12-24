-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: finance. Each facility keeps its chart of accounts and double-
-- entry journals. Paid invoices are journalised by themselves through the
-- outbox (the payment account against the revenue account of each line
-- kind), voided ones are reversed, and finance staff add manual journals.
-- A journal is never changed: a mistake is corrected by its reversal. Books
-- can be closed up to a date, after which no journal may be dated earlier.

CREATE SCHEMA IF NOT EXISTS finance;

CREATE TABLE finance.account (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL CHECK (code ~ '^[0-9][0-9.]{0,19}$'),
    name        text NOT NULL,
    kind        text NOT NULL
        CHECK (kind IN ('asset', 'liability', 'equity', 'revenue', 'expense')),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- Which account a payment method or an invoice line kind is posted to:
-- `payment.cash`, `payment.qris`, `line.drug`, ...
CREATE TABLE finance.posting_rule (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    key         text NOT NULL CHECK (key ~ '^(payment|line)\.[a-z_]+$'),
    account_id  uuid NOT NULL REFERENCES finance.account (id),
    PRIMARY KEY (facility_id, key)
);

CREATE TABLE finance.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, year)
);

CREATE TABLE finance.journal (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    -- JU-2026-000001.
    number      text NOT NULL,
    entry_date  date NOT NULL,
    description text NOT NULL,
    source      text NOT NULL CHECK (source IN ('manual', 'invoice', 'invoice_void', 'reversal')),
    -- The invoice, or the journal a reversal reverses.
    source_id   uuid,
    total       numeric(18, 2) NOT NULL CHECK (total > 0),
    reversed_by uuid REFERENCES finance.journal (id),
    posted_by   uuid REFERENCES iam.user_account (id),
    posted_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);
CREATE UNIQUE INDEX journal_source_once ON finance.journal (source, source_id)
    WHERE source IN ('invoice', 'invoice_void', 'reversal');
CREATE INDEX journal_date ON finance.journal (facility_id, entry_date);

CREATE TABLE finance.journal_line (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    journal_id  uuid NOT NULL REFERENCES finance.journal (id),
    position    smallint NOT NULL,
    account_id  uuid NOT NULL REFERENCES finance.account (id),
    debit       numeric(18, 2) NOT NULL DEFAULT 0 CHECK (debit >= 0),
    credit      numeric(18, 2) NOT NULL DEFAULT 0 CHECK (credit >= 0),
    memo        text,
    CHECK ((debit = 0) <> (credit = 0))
);
CREATE INDEX journal_line_account ON finance.journal_line (account_id);
CREATE INDEX journal_line_journal ON finance.journal_line (journal_id);

-- The books are closed up to and including this date.
CREATE TABLE finance.closing (
    facility_id uuid PRIMARY KEY REFERENCES core.facility (id),
    closed_to   date NOT NULL,
    closed_by   uuid NOT NULL REFERENCES iam.user_account (id),
    closed_at   timestamptz NOT NULL DEFAULT now()
);

-- Invoices whose journal could not be made yet (no posting rule).
CREATE TABLE finance.pending_posting (
    invoice_id  uuid NOT NULL REFERENCES billing.invoice (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    event       text NOT NULL CHECK (event IN ('paid', 'void')),
    reason      text NOT NULL,
    noted_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (invoice_id, event)
);

INSERT INTO iam.permission (code, description) VALUES
    ('finance.account.manage', 'Set up the chart of accounts and posting rules'),
    ('finance.journal.write', 'Post and reverse manual journals'),
    ('finance.report.read', 'View journals, ledgers and financial reports'),
    ('finance.period.close', 'Close the books up to a date');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000021', 'accountant', 'Akuntan', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'finance.account.manage'), ('system_admin', 'finance.journal.write'),
    ('system_admin', 'finance.report.read'), ('system_admin', 'finance.period.close'),
    ('facility_admin', 'finance.account.manage'), ('facility_admin', 'finance.journal.write'),
    ('facility_admin', 'finance.report.read'), ('facility_admin', 'finance.period.close'),
    ('accountant', 'finance.account.manage'), ('accountant', 'finance.journal.write'),
    ('accountant', 'finance.report.read'), ('accountant', 'finance.period.close'),
    ('accountant', 'billing.invoice.read'), ('accountant', 'billing.statement.reconcile'),
    ('accountant', 'core.facility.read'), ('accountant', 'core.unit.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_finance') THEN
        CREATE ROLE rosela_finance NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA finance TO rosela_finance, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA finance TO rosela_finance;
ALTER DEFAULT PRIVILEGES IN SCHEMA finance GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_finance;
GRANT SELECT ON ALL TABLES IN SCHEMA finance TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA finance GRANT SELECT ON TABLES TO rosela_readonly;
GRANT DELETE ON finance.posting_rule, finance.pending_posting TO rosela_finance;
-- Journal lines are never changed.
REVOKE UPDATE ON finance.journal_line FROM rosela_finance;
GRANT USAGE ON SCHEMA billing TO rosela_finance;
GRANT SELECT ON billing.invoice, billing.invoice_line, billing.payment TO rosela_finance;
GRANT rosela_finance TO rosela_runtime;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['finance.account', 'finance.posting_rule', 'finance.document_counter',
                             'finance.journal', 'finance.journal_line', 'finance.closing',
                             'finance.pending_posting'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
