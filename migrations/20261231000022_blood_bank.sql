-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The blood bank of the facility: donors, donations and their tests, bags
-- in stock, and what was handed out.

CREATE SCHEMA blood;

CREATE TABLE blood.component (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    -- What decides which blood group may receive it.
    kind        text NOT NULL CHECK (kind IN ('whole', 'red_cells', 'plasma', 'platelets')),
    shelf_days  smallint NOT NULL CHECK (shelf_days BETWEEN 1 AND 1100),
    price       numeric(18, 2) NOT NULL DEFAULT 0 CHECK (price >= 0),
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX component_code ON blood.component (facility_id, lower(code));

CREATE TABLE blood.donor (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    number         text NOT NULL,
    full_name      text NOT NULL,
    nik            text CHECK (nik ~ '^[0-9]{16}$'),
    sex            text NOT NULL CHECK (sex IN ('male', 'female')),
    birth_date     date NOT NULL,
    blood_group    text NOT NULL CHECK (blood_group IN ('a', 'b', 'ab', 'o')),
    rhesus         text NOT NULL CHECK (rhesus IN ('positive', 'negative')),
    phone          text,
    address        text,
    -- May not give blood, until a day or until someone lifts it.
    deferred       boolean NOT NULL DEFAULT false,
    deferred_until date,
    defer_reason   text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number),
    CHECK (deferred = (defer_reason IS NOT NULL)),
    CHECK (deferred OR deferred_until IS NULL)
);
CREATE UNIQUE INDEX donor_nik ON blood.donor (facility_id, nik) WHERE nik IS NOT NULL;

CREATE TABLE blood.donation (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    number        text NOT NULL,
    donor_id      uuid NOT NULL REFERENCES blood.donor (id),
    donated_on    date NOT NULL,
    kind          text NOT NULL CHECK (kind IN ('voluntary', 'replacement', 'autologous')),
    place         text,
    bag_kind      text NOT NULL CHECK (bag_kind IN ('single', 'double', 'triple', 'quadruple')),
    volume_ml     smallint NOT NULL CHECK (volume_ml IN (350, 450)),
    weight_kg     numeric(5, 1) NOT NULL,
    haemoglobin   numeric(4, 1) NOT NULL,
    systolic      smallint NOT NULL,
    diastolic     smallint NOT NULL,
    -- Why a doctor let someone give who does not meet every criterion.
    exception     text,
    hiv           text NOT NULL DEFAULT 'pending' CHECK (hiv IN ('pending', 'negative', 'reactive')),
    hbsag         text NOT NULL DEFAULT 'pending'
                      CHECK (hbsag IN ('pending', 'negative', 'reactive')),
    hcv           text NOT NULL DEFAULT 'pending' CHECK (hcv IN ('pending', 'negative', 'reactive')),
    syphilis      text NOT NULL DEFAULT 'pending'
                      CHECK (syphilis IN ('pending', 'negative', 'reactive')),
    malaria       text NOT NULL DEFAULT 'pending'
                      CHECK (malaria IN ('pending', 'negative', 'reactive')),
    tested_at     timestamptz,
    tested_by     uuid REFERENCES iam.user_account (id),
    status        text NOT NULL DEFAULT 'collected'
                      CHECK (status IN ('collected', 'cleared', 'separated', 'rejected')),
    reject_reason text,
    created_at    timestamptz NOT NULL DEFAULT now(),
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number),
    -- Nothing leaves without the four tests that are required.
    CHECK (status NOT IN ('cleared', 'separated')
           OR (hiv = 'negative' AND hbsag = 'negative' AND hcv = 'negative'
               AND syphilis = 'negative' AND malaria <> 'reactive')),
    CHECK ((status = 'rejected') = (reject_reason IS NOT NULL))
);
CREATE INDEX donation_day ON blood.donation (facility_id, donated_on DESC);
CREATE INDEX donation_donor ON blood.donation (donor_id, donated_on DESC);

CREATE TABLE blood.issue (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    number        text NOT NULL,
    -- For a patient here, or for someone elsewhere by name.
    visit_id      uuid REFERENCES visit.visit (id),
    recipient     text NOT NULL,
    destination   text,
    blood_group   text NOT NULL CHECK (blood_group IN ('a', 'b', 'ab', 'o')),
    rhesus        text NOT NULL CHECK (rhesus IN ('positive', 'negative')),
    crossmatch    text NOT NULL,
    received_by   text NOT NULL,
    -- Why blood of another group was given, by whose order.
    exception     text,
    note          text,
    total         numeric(18, 2) NOT NULL CHECK (total >= 0),
    adjustment_id uuid REFERENCES billing.adjustment (id),
    issued_at     timestamptz NOT NULL DEFAULT now(),
    issued_by     uuid NOT NULL REFERENCES iam.user_account (id),
    voided_at     timestamptz,
    voided_by     uuid REFERENCES iam.user_account (id),
    void_reason   text,
    UNIQUE (facility_id, number),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL))
);
CREATE INDEX issue_day ON blood.issue (facility_id, issued_at DESC);
CREATE INDEX issue_visit ON blood.issue (visit_id) WHERE visit_id IS NOT NULL;

CREATE TABLE blood.bag (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    number         text NOT NULL,
    component_id   uuid NOT NULL REFERENCES blood.component (id),
    blood_group    text NOT NULL CHECK (blood_group IN ('a', 'b', 'ab', 'o')),
    rhesus         text NOT NULL CHECK (rhesus IN ('positive', 'negative')),
    donation_id    uuid REFERENCES blood.donation (id),
    -- The blood centre it came from, when it was not collected here.
    source         text,
    collected_on   date NOT NULL,
    expires_on     date NOT NULL,
    status         text NOT NULL DEFAULT 'available'
                       CHECK (status IN ('available', 'issued', 'discarded')),
    issue_id       uuid REFERENCES blood.issue (id),
    price          numeric(18, 2),
    discard_reason text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK ((donation_id IS NULL) <> (source IS NULL)),
    CHECK (expires_on >= collected_on),
    CHECK ((status = 'issued') = (issue_id IS NOT NULL)),
    CHECK ((status = 'discarded') = (discard_reason IS NOT NULL))
);
CREATE UNIQUE INDEX bag_number ON blood.bag (facility_id, lower(number), component_id);
CREATE INDEX bag_stock ON blood.bag (facility_id, expires_on) WHERE status = 'available';
CREATE INDEX bag_issue ON blood.bag (issue_id) WHERE issue_id IS NOT NULL;

-- ----- rights ---------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('blood.stock.read', 'View the blood in stock and what was handed out'),
    ('blood.bank.manage', 'Run the blood bank: donors, donations, tests, stock and handing out');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('lab.result.write', 'blood.bank.manage'),
             ('lab.result.write', 'blood.stock.read'),
             ('emr.record.read', 'blood.stock.read')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['blood.component', 'blood.donor', 'blood.donation', 'blood.issue',
                             'blood.bag'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_blood') THEN
        CREATE ROLE rosela_blood NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA blood TO rosela_blood, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA blood TO rosela_blood;
ALTER DEFAULT PRIVILEGES IN SCHEMA blood GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_blood;
GRANT rosela_blood TO rosela_runtime;
-- Donors and the results of their tests are not for reports by name.
GRANT SELECT ON blood.component, blood.bag, blood.issue TO rosela_readonly;
