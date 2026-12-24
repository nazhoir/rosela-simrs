-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: the laboratory. A doctor orders tests during an examination;
-- the laboratory collects the specimen, enters the results and a
-- validator releases them. Released results appear in the record, are
-- charged by the cashier and, when the facility uses SATUSEHAT, are sent
-- as ServiceRequest, Specimen, Observation and DiagnosticReport.
--
-- A released result is never changed; a correction is a new value with a
-- reason, the earlier one kept (Permenkes 24/2022 article 30).

CREATE SCHEMA IF NOT EXISTS lab;

-- The tests the laboratory offers, with the reference range it reports.
CREATE TABLE lab.test (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    code            text NOT NULL,
    name            text NOT NULL,
    -- A group on the order form and the report: Hematologi, Kimia Klinik.
    section         text NOT NULL,
    specimen        text NOT NULL
        CHECK (specimen IN ('whole_blood', 'serum', 'plasma', 'urine', 'stool', 'sputum', 'swab', 'csf', 'other')),
    value_type      text NOT NULL CHECK (value_type IN ('numeric', 'text')),
    unit            text,
    -- Numeric reference range; either end may be open.
    reference_low   numeric(14, 4),
    reference_high  numeric(14, 4),
    -- Shown as the reference for text results ("Negatif") or with the range.
    reference_text  text,
    -- Outside these, a numeric result is critical and the doctor is told.
    critical_low    numeric(14, 4),
    critical_high   numeric(14, 4),
    loinc_code      text,
    tariff_id       uuid REFERENCES core.tariff (id),
    position        integer NOT NULL DEFAULT 0,
    is_active       boolean NOT NULL DEFAULT true,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code),
    CHECK (reference_low IS NULL OR reference_high IS NULL OR reference_low <= reference_high),
    CHECK (value_type = 'numeric' OR (reference_low IS NULL AND reference_high IS NULL
           AND critical_low IS NULL AND critical_high IS NULL))
);

CREATE TABLE lab.order (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    number          text NOT NULL,
    visit_id        uuid NOT NULL REFERENCES visit.visit (id),
    patient_id      uuid NOT NULL REFERENCES patient.patient (id),
    ordered_by      uuid NOT NULL REFERENCES iam.user_account (id),
    ordered_at      timestamptz NOT NULL DEFAULT now(),
    priority        text NOT NULL CHECK (priority IN ('routine', 'urgent')),
    clinical_note   text,
    status          text NOT NULL DEFAULT 'ordered'
        CHECK (status IN ('ordered', 'collected', 'resulted', 'validated', 'cancelled')),
    collected_at    timestamptz,
    collected_by    uuid REFERENCES iam.user_account (id),
    validated_at    timestamptz,
    validated_by    uuid REFERENCES iam.user_account (id),
    -- The validator's interpretation, printed on the report.
    conclusion      text,
    cancelled_at    timestamptz,
    cancelled_by    uuid REFERENCES iam.user_account (id),
    cancelled_reason text,
    UNIQUE (facility_id, number),
    CHECK ((status = 'cancelled') = (cancelled_at IS NOT NULL))
);
CREATE INDEX lab_order_day ON lab.order (facility_id, ordered_at DESC);
CREATE INDEX lab_order_visit ON lab.order (visit_id);

CREATE TABLE lab.order_item (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    order_id        uuid NOT NULL REFERENCES lab.order (id),
    test_id         uuid NOT NULL REFERENCES lab.test (id),
    -- The test as it was when ordered, so later catalogue changes do not
    -- change an old report.
    test_name       text NOT NULL,
    section         text NOT NULL,
    specimen        text NOT NULL,
    value_type      text NOT NULL,
    unit            text,
    reference_low   numeric(14, 4),
    reference_high  numeric(14, 4),
    reference_text  text,
    critical_low    numeric(14, 4),
    critical_high   numeric(14, 4),
    loinc_code      text,
    tariff_id       uuid REFERENCES core.tariff (id),
    position        smallint NOT NULL,
    UNIQUE (order_id, test_id)
);
CREATE INDEX lab_order_item_order ON lab.order_item (order_id);

-- Results, one row per value entered. The newest row of an item is its
-- result; an earlier row stays as what it replaced.
CREATE TABLE lab.result (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    order_item_id   uuid NOT NULL REFERENCES lab.order_item (id),
    value_numeric   numeric(14, 4),
    value_text      text,
    flag            text NOT NULL CHECK (flag IN ('normal', 'low', 'high', 'critical_low', 'critical_high', 'abnormal')),
    note            text,
    entered_by      uuid NOT NULL REFERENCES iam.user_account (id),
    entered_at      timestamptz NOT NULL DEFAULT now(),
    -- Set on a value entered after the order was validated.
    correction_reason text,
    CHECK ((value_numeric IS NULL) <> (value_text IS NULL))
);
CREATE INDEX lab_result_item ON lab.result (order_item_id, entered_at DESC);

CREATE TABLE lab.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, year)
);

-- The cashier charges laboratory and, from the next migration on,
-- radiology lines.
ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_kind_check;
ALTER TABLE billing.invoice_line ADD CONSTRAINT invoice_line_kind_check
    CHECK (kind IN ('registration', 'consultation', 'procedure', 'drug', 'laboratory', 'radiology'));

-- Diagnostic reports sent to SATUSEHAT, one per laboratory or radiology
-- order, after the visit's Encounter was sent.
CREATE TABLE integration.satusehat_report (
    order_id     uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    kind         text NOT NULL CHECK (kind IN ('laboratory', 'radiology')),
    visit_id     uuid NOT NULL REFERENCES visit.visit (id),
    status       text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'sent', 'failed', 'skipped')),
    attempts     integer NOT NULL DEFAULT 0,
    report_id    text,
    resources    jsonb NOT NULL DEFAULT '[]',
    problem      text,
    detail       text,
    queued_at    timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    sent_at      timestamptz,
    CHECK ((status = 'sent') = (report_id IS NOT NULL))
);

INSERT INTO iam.permission (code, description) VALUES
    ('lab.test.manage', 'Change the laboratory test list, ranges and tariffs'),
    ('lab.order.create', 'Order laboratory tests'),
    ('lab.order.read', 'View laboratory orders and results'),
    ('lab.result.write', 'Collect specimens and enter laboratory results'),
    ('lab.result.validate', 'Validate and release laboratory results');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000016', 'lab_analyst', 'Analis laboratorium', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'lab.test.manage'), ('system_admin', 'lab.order.create'),
    ('system_admin', 'lab.order.read'), ('system_admin', 'lab.result.write'),
    ('system_admin', 'lab.result.validate'),
    ('facility_admin', 'lab.test.manage'), ('facility_admin', 'lab.order.read'),
    ('doctor', 'lab.order.create'), ('doctor', 'lab.order.read'), ('doctor', 'lab.result.validate'),
    ('nurse', 'lab.order.read'),
    ('cashier', 'lab.order.read'),
    ('lab_analyst', 'core.facility.read'), ('lab_analyst', 'patient.patient.read'),
    ('lab_analyst', 'visit.visit.read'), ('lab_analyst', 'lab.order.read'),
    ('lab_analyst', 'lab.result.write'), ('lab_analyst', 'lab.test.manage'),
    ('lab_analyst', 'core.tariff.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_lab') THEN
        CREATE ROLE rosela_lab NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA lab TO rosela_lab, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA lab TO rosela_lab;
ALTER DEFAULT PRIVILEGES IN SCHEMA lab GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_lab;
GRANT SELECT ON ALL TABLES IN SCHEMA lab TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA lab GRANT SELECT ON TABLES TO rosela_readonly;
-- Results are added, never changed.
REVOKE UPDATE ON lab.result FROM rosela_lab;
GRANT USAGE ON SCHEMA visit, patient TO rosela_lab;
GRANT SELECT ON visit.visit, patient.patient TO rosela_lab;
GRANT rosela_lab TO rosela_runtime;

GRANT USAGE ON SCHEMA lab TO rosela_billing, rosela_integration;
GRANT SELECT ON lab.order, lab.order_item, lab.result TO rosela_billing, rosela_integration;
GRANT SELECT, INSERT, UPDATE ON integration.satusehat_report TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'lab.test', 'lab.order', 'lab.order_item', 'lab.result', 'lab.document_counter',
        'integration.satusehat_report'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
