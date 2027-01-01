-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The environmental laboratory: samples of water, waste water, air or food
-- from customers, tested against a standard and paid for.

CREATE SCHEMA envlab;

CREATE TABLE envlab.customer (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    business    text,
    address     text,
    phone       text,
    contact     text,
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX customer_name ON envlab.customer (facility_id, lower(name));

CREATE TABLE envlab.parameter (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    category    text NOT NULL CHECK (category IN ('physics', 'chemistry', 'microbiology')),
    method      text,
    unit        text,
    price       numeric(18, 2) NOT NULL DEFAULT 0 CHECK (price >= 0),
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX parameter_name ON envlab.parameter (facility_id, lower(name));

CREATE TABLE envlab.sample_kind (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    -- The regulation or standard the limits come from.
    standard    text,
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX sample_kind_name ON envlab.sample_kind (facility_id, lower(name));

-- What a kind of sample is tested for, and the limits it has to keep.
CREATE TABLE envlab.sample_limit (
    sample_kind_id uuid NOT NULL REFERENCES envlab.sample_kind (id) ON DELETE CASCADE,
    parameter_id   uuid NOT NULL REFERENCES envlab.parameter (id),
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    lower_limit    numeric(18, 6),
    upper_limit    numeric(18, 6),
    -- For a result in words, such as "tidak berbau".
    expected       text,
    PRIMARY KEY (sample_kind_id, parameter_id),
    CHECK (lower_limit IS NULL OR upper_limit IS NULL OR lower_limit <= upper_limit),
    CHECK (expected IS NULL OR (lower_limit IS NULL AND upper_limit IS NULL))
);

CREATE TABLE envlab.request (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    number         text NOT NULL,
    customer_id    uuid NOT NULL REFERENCES envlab.customer (id),
    sample_kind_id uuid NOT NULL REFERENCES envlab.sample_kind (id),
    received_on    date NOT NULL,
    sampled_on     date,
    sampled_by     text,
    location       text,
    description    text,
    quantity       text,
    container      text,
    condition      text,
    note           text,
    status         text NOT NULL DEFAULT 'received'
                       CHECK (status IN ('received', 'refused', 'testing', 'verified', 'released')),
    refuse_reason  text,
    analyst_id     uuid REFERENCES core.employee (id),
    due_on         date,
    -- Why the results went back to the analyst the last time.
    return_reason  text,
    -- The standard as it was when the sample was accepted.
    standard       text,
    conclusion     text,
    total          numeric(18, 2) NOT NULL DEFAULT 0 CHECK (total >= 0),
    decided_at     timestamptz,
    decided_by     uuid REFERENCES iam.user_account (id),
    verified_at    timestamptz,
    verified_by    uuid REFERENCES iam.user_account (id),
    released_at    timestamptz,
    released_by    uuid REFERENCES iam.user_account (id),
    created_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number),
    CHECK ((status = 'refused') = (refuse_reason IS NOT NULL)),
    CHECK ((status = 'released') = (released_at IS NOT NULL)),
    CHECK (status NOT IN ('verified', 'released') OR verified_at IS NOT NULL)
);
CREATE INDEX request_day ON envlab.request (facility_id, received_on DESC);
CREATE INDEX request_customer ON envlab.request (customer_id);

-- One test of a sample, with name, price and limits as they were.
CREATE TABLE envlab.test (
    request_id   uuid NOT NULL REFERENCES envlab.request (id) ON DELETE CASCADE,
    parameter_id uuid NOT NULL REFERENCES envlab.parameter (id),
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    name         text NOT NULL,
    category     text NOT NULL,
    method       text,
    unit         text,
    price        numeric(18, 2) NOT NULL,
    lower_limit  numeric(18, 6),
    upper_limit  numeric(18, 6),
    expected     text,
    result       text,
    meets        boolean,
    tested_at    timestamptz,
    tested_by    uuid REFERENCES iam.user_account (id),
    PRIMARY KEY (request_id, parameter_id),
    CHECK ((result IS NULL) = (tested_at IS NULL)),
    CHECK (result IS NOT NULL OR meets IS NULL)
);

CREATE TABLE envlab.payment (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    request_id  uuid NOT NULL REFERENCES envlab.request (id),
    paid_on     date NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    method      text NOT NULL CHECK (method IN ('cash', 'transfer')),
    account_id  uuid REFERENCES finance.account (id),
    reference   text,
    created_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    voided_at   timestamptz,
    voided_by   uuid REFERENCES iam.user_account (id),
    void_reason text,
    UNIQUE (facility_id, number),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL))
);
CREATE UNIQUE INDEX payment_once ON envlab.payment (request_id) WHERE voided_at IS NULL;

DO $$
DECLARE
    d text;
BEGIN
    SELECT pg_get_constraintdef(oid) INTO d FROM pg_constraint
    WHERE conname = 'journal_source_check' AND conrelid = 'finance.journal'::regclass;
    ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
    EXECUTE 'ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check '
        || replace(d, '''manual''::text',
                   '''manual''::text, ''env_test''::text, ''env_test_void''::text');
END;
$$;

-- ----- rights ---------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('envlab.sample.manage', 'Take in environmental samples and enter their results'),
    ('envlab.result.validate', 'Verify and release results of environmental samples'),
    ('envlab.payment.record', 'Record payments for environmental tests');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('lab.result.write', 'envlab.sample.manage'),
             ('lab.result.validate', 'envlab.result.validate'),
             ('billing.receivable.manage', 'envlab.payment.record'),
             ('billing.invoice.manage', 'envlab.payment.record')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['envlab.customer', 'envlab.parameter', 'envlab.sample_kind',
                             'envlab.sample_limit', 'envlab.request', 'envlab.test',
                             'envlab.payment'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_envlab') THEN
        CREATE ROLE rosela_envlab NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA envlab TO rosela_envlab, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA envlab TO rosela_envlab;
-- The limits of a kind of sample, and the tests of one not accepted yet, are
-- replaced as a whole.
GRANT DELETE ON envlab.sample_limit, envlab.test TO rosela_envlab;
ALTER DEFAULT PRIVILEGES IN SCHEMA envlab GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_envlab;
GRANT rosela_envlab TO rosela_runtime;
GRANT SELECT ON ALL TABLES IN SCHEMA envlab TO rosela_readonly;
