-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The library of the facility: titles, their copies, members, loans and
-- fines.

CREATE SCHEMA library;

CREATE TABLE library.setting (
    facility_id uuid PRIMARY KEY REFERENCES core.facility (id),
    loan_days   integer NOT NULL CHECK (loan_days BETWEEN 1 AND 365),
    -- What one member may have at home at once.
    max_loans   integer NOT NULL CHECK (max_loans BETWEEN 1 AND 100),
    daily_fine  numeric(14, 2) NOT NULL CHECK (daily_fine >= 0),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE library.title (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    code         text NOT NULL,
    kind         text NOT NULL CHECK (kind IN ('book', 'journal', 'disc', 'video', 'research', 'ebook',
                                                'other')),
    name         text NOT NULL,
    author       text,
    publisher    text,
    category     text,
    published_in integer CHECK (published_in BETWEEN 1000 AND 9999),
    isbn         text,
    pages        integer CHECK (pages > 0),
    note         text,
    is_active    boolean NOT NULL DEFAULT true,
    content      bytea,
    media_type   text,
    sha256       text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    created_by   uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, code),
    CHECK ((content IS NULL) = (media_type IS NULL))
);

CREATE TABLE library.copy (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    title_id     uuid NOT NULL REFERENCES library.title (id),
    -- The inventory number on the label, which a scanner reads.
    number       text NOT NULL,
    source       text NOT NULL CHECK (source IN ('purchase', 'grant', 'donation', 'unknown')),
    acquired_on  date,
    price        numeric(14, 2) CHECK (price >= 0),
    condition    text NOT NULL DEFAULT 'good' CHECK (condition IN ('good', 'damaged', 'lost')),
    room         text,
    shelf        text,
    box          text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);
CREATE INDEX copy_title ON library.copy (title_id);

CREATE TABLE library.member (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('employee', 'patient', 'public')),
    name        text NOT NULL,
    -- Of the card the member showed: employee, record or other number.
    identity_no text,
    phone       text,
    email       text,
    address     text,
    joined_on   date NOT NULL,
    valid_until date,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code),
    CHECK (valid_until >= joined_on)
);

CREATE TABLE library.loan (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    copy_id          uuid NOT NULL REFERENCES library.copy (id),
    member_id        uuid NOT NULL REFERENCES library.member (id),
    lent_on          date NOT NULL,
    due_on           date NOT NULL CHECK (due_on >= lent_on),
    lent_by          uuid NOT NULL REFERENCES iam.user_account (id),
    -- As it was when the loan began.
    daily_fine       numeric(14, 2) NOT NULL,
    returned_on      date CHECK (returned_on >= lent_on),
    returned_by      uuid REFERENCES iam.user_account (id),
    return_condition text CHECK (return_condition IN ('good', 'damaged', 'lost')),
    CHECK ((returned_on IS NULL) = (return_condition IS NULL))
);
-- A copy is with one member at a time.
CREATE UNIQUE INDEX loan_open ON library.loan (copy_id) WHERE returned_on IS NULL;
CREATE INDEX loan_member ON library.loan (member_id);
CREATE INDEX loan_day ON library.loan (facility_id, lent_on DESC);

CREATE TABLE library.fine (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    loan_id      uuid NOT NULL REFERENCES library.loan (id),
    number       text NOT NULL,
    reason       text NOT NULL CHECK (reason IN ('late', 'damaged', 'lost')),
    amount       numeric(14, 2) NOT NULL CHECK (amount > 0),
    created_on   date NOT NULL,
    paid_at      timestamptz,
    paid_by      uuid REFERENCES iam.user_account (id),
    method       text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference    text,
    -- Let off instead of paid.
    waived_at    timestamptz,
    waived_by    uuid REFERENCES iam.user_account (id),
    waive_reason text,
    UNIQUE (facility_id, number),
    UNIQUE (loan_id, reason),
    CHECK ((paid_at IS NULL) = (method IS NULL)),
    CHECK ((waived_at IS NULL) = (waive_reason IS NULL)),
    CHECK (paid_at IS NULL OR waived_at IS NULL)
);

-- Fines count in the shift of whoever took them.
DO $$
DECLARE
    def text;
BEGIN
    EXECUTE 'CREATE OR REPLACE VIEW billing.cash_event WITH (security_invoker = true) AS '
        || rtrim(pg_get_viewdef('billing.cash_event'::regclass), '; ' || chr(10))
        || ' UNION ALL
            SELECT f.facility_id, f.paid_by, f.paid_at, ''library_fine''::text, f.method,
                   f.amount, f.number, NULL::uuid
            FROM library.fine f WHERE f.paid_at IS NOT NULL';

    SELECT pg_get_constraintdef(oid) INTO def FROM pg_constraint
    WHERE conrelid = 'finance.journal'::regclass AND conname = 'journal_source_check';
    ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
    EXECUTE 'ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check '
        || replace(def, '''manual''::text', '''manual''::text, ''library_fine''::text');
END;
$$;

INSERT INTO iam.permission (code, description) VALUES
    ('library.title.read', 'Search the library and read its e-books'),
    ('library.loan.manage', 'Run the library: titles, members, loans and fines');
-- Whoever works at the facility may use its library.
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('core.employee.manage', 'library.title.read'),
             ('core.employee.manage', 'library.loan.manage'),
             ('supply.request.create', 'library.title.read'),
             ('emr.record.read', 'library.title.read')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['library.setting', 'library.title', 'library.copy', 'library.member',
                             'library.loan', 'library.fine'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_library') THEN
        CREATE ROLE rosela_library NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA library TO rosela_library, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA library TO rosela_library;
ALTER DEFAULT PRIVILEGES IN SCHEMA library
    GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_library;
GRANT rosela_library TO rosela_runtime;
GRANT USAGE ON SCHEMA library TO rosela_billing, rosela_finance;
GRANT SELECT ON library.fine TO rosela_billing, rosela_finance;
GRANT SELECT ON ALL TABLES IN SCHEMA library TO rosela_readonly;
