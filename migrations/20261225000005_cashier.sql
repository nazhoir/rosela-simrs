-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The outpatient cashier for self-paying patients. An invoice gathers what
-- a visit used: the registration and consultation tariffs of its
-- polyclinic, the procedures that carry a tariff and the drugs handed over.
-- It is paid in full, in cash or by card on the facility's EDC terminal
-- (only the terminal's approval code is kept, never card data). QRIS,
-- virtual accounts and split payments come in phase 3.

CREATE SCHEMA IF NOT EXISTS billing;

-- Which tariffs a polyclinic charges by itself for every visit.
CREATE TABLE billing.unit_tariff (
    unit_id                uuid PRIMARY KEY REFERENCES core.unit (id),
    facility_id            uuid NOT NULL REFERENCES core.facility (id),
    registration_tariff_id uuid REFERENCES core.tariff (id),
    consultation_tariff_id uuid REFERENCES core.tariff (id),
    updated_at             timestamptz NOT NULL DEFAULT now()
);

-- Invoice numbers per facility per month: INV-2612-00381.
CREATE TABLE billing.invoice_sequence (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    period      text NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, period)
);

CREATE TABLE billing.invoice (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    visit_id    uuid NOT NULL REFERENCES visit.visit (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    number      text NOT NULL,
    status      text NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'paid', 'void')),
    total       numeric(18, 2) NOT NULL DEFAULT 0 CHECK (total >= 0),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    paid_at     timestamptz,
    voided_at   timestamptz,
    voided_by   uuid REFERENCES iam.user_account (id),
    void_reason text,
    UNIQUE (facility_id, number),
    CHECK ((status = 'void') = (voided_at IS NOT NULL AND void_reason IS NOT NULL))
);
-- One invoice in force per visit; a voided one leaves room for a new one.
CREATE UNIQUE INDEX invoice_visit_once ON billing.invoice (visit_id) WHERE status <> 'void';

CREATE TABLE billing.invoice_line (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    invoice_id  uuid NOT NULL REFERENCES billing.invoice (id),
    position    smallint NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('registration', 'consultation', 'procedure', 'drug')),
    -- The tariff, procedure or handed-over drug the line comes from.
    source_id   uuid,
    description text NOT NULL,
    quantity    numeric(10, 2) NOT NULL CHECK (quantity > 0),
    unit_price  numeric(18, 2) NOT NULL CHECK (unit_price >= 0),
    amount      numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- Lines of an open invoice are replaced when it is refreshed.
    removed_at  timestamptz
);
CREATE INDEX invoice_line_invoice ON billing.invoice_line (invoice_id);

CREATE TABLE billing.payment (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    invoice_id    uuid NOT NULL UNIQUE REFERENCES billing.invoice (id),
    method        text NOT NULL CHECK (method IN ('cash', 'edc')),
    amount        numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- Cash handed over by the patient, and the change given back.
    tendered      numeric(18, 2),
    change        numeric(18, 2),
    -- Approval code printed by the EDC terminal; never a card number.
    edc_reference text,
    received_by   uuid NOT NULL REFERENCES iam.user_account (id),
    received_at   timestamptz NOT NULL DEFAULT now(),
    CHECK ((method = 'cash') = (tendered IS NOT NULL AND change IS NOT NULL)),
    CHECK ((method = 'edc') = (edc_reference IS NOT NULL))
);
CREATE INDEX payment_day ON billing.payment (facility_id, received_at);

INSERT INTO iam.permission (code, description) VALUES
    ('billing.invoice.read', 'View invoices and payments'),
    ('billing.invoice.manage', 'Prepare invoices and take payments'),
    ('billing.invoice.void', 'Void a paid invoice'),
    ('billing.tariff.assign', 'Choose the tariffs each polyclinic charges');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'billing.invoice.read'), ('system_admin', 'billing.invoice.manage'),
    ('system_admin', 'billing.invoice.void'), ('system_admin', 'billing.tariff.assign'),
    ('facility_admin', 'billing.invoice.read'), ('facility_admin', 'billing.invoice.void'),
    ('facility_admin', 'billing.tariff.assign'),
    ('cashier', 'billing.invoice.read'), ('cashier', 'billing.invoice.manage'),
    ('cashier', 'core.unit.read'), ('cashier', 'visit.visit.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_billing') THEN
        CREATE ROLE rosela_billing NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

-- Money is never deleted: no DELETE grant on billing tables.
GRANT USAGE ON SCHEMA billing TO rosela_billing, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA billing TO rosela_billing;
ALTER DEFAULT PRIVILEGES IN SCHEMA billing GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_billing;
GRANT SELECT ON ALL TABLES IN SCHEMA billing TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA billing GRANT SELECT ON TABLES TO rosela_readonly;
GRANT USAGE ON SCHEMA emr, pharmacy, visit, patient TO rosela_billing;
GRANT SELECT ON emr.procedure, emr.prescription, pharmacy.dispense, pharmacy.dispense_item,
    visit.visit, patient.patient TO rosela_billing;
GRANT rosela_billing TO rosela_runtime;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'billing.unit_tariff', 'billing.invoice_sequence', 'billing.invoice',
        'billing.invoice_line', 'billing.payment'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
