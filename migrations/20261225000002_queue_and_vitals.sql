-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 1: the polyclinic queue (triage, calling, examination start) and
-- vital signs recorded at triage. Vital signs are the first table of the
-- electronic medical record (schema emr); entries are never deleted, a
-- correction is a new entry that replaces the earlier one.

CREATE SCHEMA IF NOT EXISTS emr;

CREATE TABLE emr.vital_sign (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    visit_id         uuid NOT NULL REFERENCES visit.visit (id),
    patient_id       uuid NOT NULL REFERENCES patient.patient (id),
    -- mmHg
    systolic         smallint CHECK (systolic BETWEEN 30 AND 300),
    diastolic        smallint CHECK (diastolic BETWEEN 10 AND 200),
    -- beats and breaths per minute
    pulse            smallint CHECK (pulse BETWEEN 10 AND 300),
    respiratory_rate smallint CHECK (respiratory_rate BETWEEN 3 AND 80),
    -- degrees Celsius
    temperature      numeric(4, 1) CHECK (temperature BETWEEN 25 AND 45),
    -- percent
    oxygen_saturation smallint CHECK (oxygen_saturation BETWEEN 30 AND 100),
    -- kilograms and centimetres
    weight           numeric(5, 1) CHECK (weight BETWEEN 0.3 AND 400),
    height           numeric(5, 1) CHECK (height BETWEEN 20 AND 260),
    -- 0 to 10
    pain_score       smallint CHECK (pain_score BETWEEN 0 AND 10),
    note             text,
    recorded_at      timestamptz NOT NULL DEFAULT now(),
    recorded_by      uuid NOT NULL REFERENCES iam.user_account (id),
    -- Set when a later entry corrects this one.
    replaced_by      uuid REFERENCES emr.vital_sign (id)
);
CREATE INDEX vital_sign_visit ON emr.vital_sign (visit_id, recorded_at DESC);

INSERT INTO iam.permission (code, description) VALUES
    ('visit.queue.manage', 'Call, skip and start patients in the polyclinic queue'),
    ('emr.record.read', 'View the medical record of a visit'),
    ('emr.vital.record', 'Record vital signs');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'visit.queue.manage'),
    ('system_admin', 'emr.record.read'),
    ('system_admin', 'emr.vital.record'),
    ('facility_admin', 'visit.queue.manage'),
    ('facility_admin', 'emr.record.read'),
    ('facility_admin', 'emr.vital.record'),
    ('nurse', 'visit.queue.manage'),
    ('nurse', 'emr.record.read'),
    ('nurse', 'emr.vital.record'),
    ('doctor', 'visit.queue.manage'),
    ('doctor', 'emr.record.read'),
    ('doctor', 'emr.vital.record')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_emr') THEN
        CREATE ROLE rosela_emr NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

-- No DELETE: medical records are kept for 25 years (Permenkes 24/2022 article 39).
GRANT USAGE ON SCHEMA emr TO rosela_emr;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA emr TO rosela_emr;
ALTER DEFAULT PRIVILEGES IN SCHEMA emr GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_emr;
GRANT USAGE ON SCHEMA emr TO rosela_readonly;
GRANT SELECT ON ALL TABLES IN SCHEMA emr TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA emr GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_emr TO rosela_runtime;

ALTER TABLE emr.vital_sign ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON emr.vital_sign
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
