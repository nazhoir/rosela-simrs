-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: radiology. A doctor orders an examination; the radiographer
-- performs it on the modality, which takes the order from the worklist by
-- its accession number and stores the images in the facility's PACS; the
-- radiologist writes the report (expertise). A report is never changed;
-- a later one is an addendum with a reason.

CREATE SCHEMA IF NOT EXISTS radiology;

CREATE TABLE radiology.exam (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    -- DICOM modality: CR/DX (X-ray), CT, MR, US, MG, FL (fluoroscopy), OT.
    modality    text NOT NULL CHECK (modality IN ('CR', 'DX', 'CT', 'MR', 'US', 'MG', 'FL', 'OT')),
    body_part   text,
    loinc_code  text,
    tariff_id   uuid REFERENCES core.tariff (id),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE radiology.order (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    -- Also the DICOM accession number the modality and the PACS keep.
    number             text NOT NULL,
    visit_id           uuid NOT NULL REFERENCES visit.visit (id),
    patient_id         uuid NOT NULL REFERENCES patient.patient (id),
    exam_id            uuid NOT NULL REFERENCES radiology.exam (id),
    exam_name          text NOT NULL,
    modality           text NOT NULL,
    body_part          text,
    loinc_code         text,
    tariff_id          uuid REFERENCES core.tariff (id),
    ordered_by         uuid NOT NULL REFERENCES iam.user_account (id),
    ordered_at         timestamptz NOT NULL DEFAULT now(),
    priority           text NOT NULL CHECK (priority IN ('routine', 'urgent')),
    clinical_note      text,
    status             text NOT NULL DEFAULT 'ordered'
        CHECK (status IN ('ordered', 'performed', 'reported', 'cancelled')),
    performed_at       timestamptz,
    performed_by       uuid REFERENCES iam.user_account (id),
    -- DICOM Study Instance UID from the modality or PACS, when known.
    study_instance_uid text,
    performed_note     text,
    cancelled_at       timestamptz,
    cancelled_by       uuid REFERENCES iam.user_account (id),
    cancelled_reason   text,
    UNIQUE (facility_id, number),
    CHECK ((status = 'cancelled') = (cancelled_at IS NOT NULL))
);
CREATE INDEX radiology_order_day ON radiology.order (facility_id, ordered_at DESC);
CREATE INDEX radiology_order_visit ON radiology.order (visit_id);

-- The radiologist's report. The newest row of an order is in force; an
-- earlier one stays as what the addendum followed.
CREATE TABLE radiology.report (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    order_id        uuid NOT NULL REFERENCES radiology.order (id),
    findings        text NOT NULL,
    impression      text NOT NULL,
    reported_by     uuid NOT NULL REFERENCES iam.user_account (id),
    reported_at     timestamptz NOT NULL DEFAULT now(),
    addendum_reason text
);
CREATE INDEX radiology_report_order ON radiology.report (order_id, reported_at DESC);

-- Where the facility's PACS viewer opens a study: a URL with
-- {accession} and/or {study_uid} in it.
CREATE TABLE radiology.setting (
    facility_id      uuid PRIMARY KEY REFERENCES core.facility (id),
    viewer_url       text,
    updated_at       timestamptz NOT NULL DEFAULT now(),
    updated_by       uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE radiology.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, year)
);

INSERT INTO iam.permission (code, description) VALUES
    ('radiology.exam.manage', 'Change the radiology examination list, tariffs and PACS viewer'),
    ('radiology.order.create', 'Order radiology examinations'),
    ('radiology.order.read', 'View radiology orders, the worklist and reports'),
    ('radiology.exam.perform', 'Perform radiology examinations'),
    ('radiology.report.write', 'Write radiology reports (expertise)');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000017', 'radiographer', 'Radiografer', true),
    ('01940000-0000-7000-8000-000000000018', 'radiologist', 'Dokter spesialis radiologi', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'radiology.exam.manage'), ('system_admin', 'radiology.order.create'),
    ('system_admin', 'radiology.order.read'), ('system_admin', 'radiology.exam.perform'),
    ('system_admin', 'radiology.report.write'),
    ('facility_admin', 'radiology.exam.manage'), ('facility_admin', 'radiology.order.read'),
    ('doctor', 'radiology.order.create'), ('doctor', 'radiology.order.read'),
    ('nurse', 'radiology.order.read'),
    ('cashier', 'radiology.order.read'),
    ('radiographer', 'core.facility.read'), ('radiographer', 'patient.patient.read'),
    ('radiographer', 'visit.visit.read'), ('radiographer', 'radiology.order.read'),
    ('radiographer', 'radiology.exam.perform'), ('radiographer', 'radiology.exam.manage'),
    ('radiographer', 'core.tariff.read'),
    ('radiologist', 'core.facility.read'), ('radiologist', 'patient.patient.read'),
    ('radiologist', 'visit.visit.read'), ('radiologist', 'radiology.order.read'),
    ('radiologist', 'radiology.report.write'), ('radiologist', 'emr.record.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_radiology') THEN
        CREATE ROLE rosela_radiology NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA radiology TO rosela_radiology, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA radiology TO rosela_radiology;
ALTER DEFAULT PRIVILEGES IN SCHEMA radiology GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_radiology;
GRANT SELECT ON ALL TABLES IN SCHEMA radiology TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA radiology GRANT SELECT ON TABLES TO rosela_readonly;
REVOKE UPDATE ON radiology.report FROM rosela_radiology;
GRANT USAGE ON SCHEMA visit, patient TO rosela_radiology;
GRANT SELECT ON visit.visit, patient.patient TO rosela_radiology;
GRANT rosela_radiology TO rosela_runtime;

GRANT USAGE ON SCHEMA radiology TO rosela_billing, rosela_integration;
GRANT SELECT ON radiology.order, radiology.report TO rosela_billing, rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'radiology.exam', 'radiology.order', 'radiology.report', 'radiology.setting',
        'radiology.document_counter'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
