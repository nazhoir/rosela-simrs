-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Quality and safety: incidents, accidents at work, audits, surveillance of
-- infections, and water and waste. The forms are the ones of
-- `crates/clinical-forms` with the scope `facility`; a record belongs to a
-- day and mostly to a unit, not to a visit.

CREATE SCHEMA quality;

CREATE TABLE quality.record (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    form_code      text NOT NULL,
    category       text NOT NULL,
    definition     text NOT NULL REFERENCES emr.form_definition (digest),
    occurred_on    date NOT NULL,
    unit_id        uuid REFERENCES core.unit (id),
    -- The patient an incident or an infection is about.
    patient_id     uuid REFERENCES patient.patient (id),
    answers        jsonb NOT NULL CHECK (jsonb_typeof(answers) = 'object'),
    result         jsonb NOT NULL,
    outcome        text,
    level          text CHECK (level IN ('normal', 'low', 'moderate', 'high', 'critical')),
    -- Incidents stay open until the quality team closes them.
    status         text NOT NULL CHECK (status IN ('open', 'closed', 'voided')),
    created_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    author_name    text NOT NULL,
    voided_at      timestamptz,
    voided_by_name text,
    void_reason    text,
    CHECK ((status = 'voided') = (voided_at IS NOT NULL))
);
CREATE INDEX record_day ON quality.record (facility_id, category, occurred_on);
CREATE INDEX record_form ON quality.record (facility_id, form_code, occurred_on);

CREATE FUNCTION quality.keep_record() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF (NEW.answers, NEW.result, NEW.outcome, NEW.level, NEW.definition, NEW.form_code,
        NEW.occurred_on, NEW.unit_id, NEW.patient_id, NEW.created_by, NEW.author_name)
       IS DISTINCT FROM
       (OLD.answers, OLD.result, OLD.outcome, OLD.level, OLD.definition, OLD.form_code,
        OLD.occurred_on, OLD.unit_id, OLD.patient_id, OLD.created_by, OLD.author_name) THEN
        RAISE EXCEPTION 'a quality record cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER keep_record BEFORE UPDATE ON quality.record
    FOR EACH ROW EXECUTE FUNCTION quality.keep_record();

-- What the quality team found and did about an incident.
CREATE TABLE quality.follow_up (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    record_id   uuid NOT NULL REFERENCES quality.record (id),
    note        text NOT NULL,
    author_id   uuid NOT NULL REFERENCES iam.user_account (id),
    author_name text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX follow_up_record ON quality.follow_up (record_id, created_at);

INSERT INTO iam.permission (code, description) VALUES
    ('quality.record.create', 'Report incidents and record audits, surveillance and sanitation'),
    ('quality.record.read', 'Read the quality and safety records of everyone'),
    ('quality.record.manage', 'Follow up, close and void quality and safety records');
INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000031', 'quality_officer', 'Staf mutu dan keselamatan', true)
ON CONFLICT DO NOTHING;
-- Anyone who works in the facility may report.
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'quality.record.create' FROM iam.role WHERE is_system
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'quality.record.read'), ('system_admin', 'quality.record.manage'),
    ('facility_admin', 'quality.record.read'), ('facility_admin', 'quality.record.manage'),
    ('quality_officer', 'quality.record.read'), ('quality_officer', 'quality.record.manage'),
    ('quality_officer', 'core.facility.read'), ('quality_officer', 'core.unit.read'),
    ('quality_officer', 'patient.patient.read'), ('quality_officer', 'hr.attendance.record')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;

ALTER TABLE quality.record ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON quality.record
    USING (core.in_facility_scope(facility_id)) WITH CHECK (core.in_facility_scope(facility_id));
ALTER TABLE quality.follow_up ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON quality.follow_up
    USING (core.in_facility_scope(facility_id)) WITH CHECK (core.in_facility_scope(facility_id));

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_quality') THEN
        CREATE ROLE rosela_quality NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA quality TO rosela_quality, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON quality.record TO rosela_quality;
GRANT SELECT, INSERT ON quality.follow_up TO rosela_quality;
GRANT SELECT ON ALL TABLES IN SCHEMA quality TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA quality GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_quality TO rosela_runtime;
