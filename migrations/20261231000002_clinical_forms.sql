-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Clinical forms: screenings and, later, assessments and other forms whose
-- questions and scoring are described as data in `crates/clinical-forms`.
--
-- The definition a record was filled with is kept next to the records, once
-- for each content, so an old record always reads the way it was filled.

CREATE TABLE emr.form_definition (
    -- SHA-256 of the definition, in hex.
    digest     text PRIMARY KEY CHECK (digest ~ '^[0-9a-f]{64}$'),
    code       text NOT NULL,
    definition jsonb NOT NULL,
    first_used timestamptz NOT NULL DEFAULT now()
);
COMMENT ON TABLE emr.form_definition IS
    'Form definitions that ship with the application; holds no facility or patient data.';

CREATE TABLE emr.form_record (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    patient_id        uuid NOT NULL REFERENCES patient.patient (id),
    form_code         text NOT NULL,
    category          text NOT NULL,
    definition        text NOT NULL REFERENCES emr.form_definition (digest),
    answers           jsonb NOT NULL CHECK (jsonb_typeof(answers) = 'object'),
    -- Scores, conclusion and alerts, as worked out when it was saved.
    result            jsonb NOT NULL,
    -- The conclusion, for lists and registers; empty while incomplete.
    outcome           text,
    level             text CHECK (level IN ('normal', 'low', 'moderate', 'high', 'critical')),
    status            text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'signed', 'voided')),
    author_id         uuid NOT NULL REFERENCES iam.user_account (id),
    author_name       text NOT NULL,
    author_profession text,
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),
    signed_at         timestamptz,
    replaces          uuid REFERENCES emr.form_record (id),
    replaced_by       uuid REFERENCES emr.form_record (id),
    correction_reason text,
    voided_at         timestamptz,
    voided_by_name    text,
    void_reason       text,
    CHECK (status <> 'signed' OR (signed_at IS NOT NULL AND outcome IS NOT NULL AND level IS NOT NULL)),
    CHECK ((status = 'voided') = (voided_at IS NOT NULL))
);
CREATE INDEX form_record_visit ON emr.form_record (visit_id, created_at);
CREATE INDEX form_record_patient ON emr.form_record (patient_id, signed_at);
CREATE INDEX form_record_register ON emr.form_record (facility_id, signed_at)
    WHERE status = 'signed' AND replaced_by IS NULL;

-- What was signed stays as it was: a signed record can only be linked to
-- its correction or be marked as entered in error.
CREATE FUNCTION emr.keep_signed_form() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'draft' AND
       (NEW.answers, NEW.result, NEW.outcome, NEW.level, NEW.definition, NEW.author_id,
        NEW.author_name, NEW.signed_at, NEW.visit_id)
       IS DISTINCT FROM
       (OLD.answers, OLD.result, OLD.outcome, OLD.level, OLD.definition, OLD.author_id,
        OLD.author_name, OLD.signed_at, OLD.visit_id) THEN
        RAISE EXCEPTION 'a signed form cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER keep_signed_form BEFORE UPDATE ON emr.form_record
    FOR EACH ROW EXECUTE FUNCTION emr.keep_signed_form();

INSERT INTO iam.permission (code, description) VALUES
    ('emr.form.record', 'Fill and sign clinical forms such as screenings');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, 'emr.form.record'
FROM iam.role r
WHERE r.code IN ('system_admin', 'doctor', 'nurse', 'nutritionist', 'pharmacist')
ON CONFLICT DO NOTHING;

GRANT SELECT, INSERT ON emr.form_definition TO rosela_emr;
REVOKE UPDATE ON emr.form_definition FROM rosela_emr;
GRANT SELECT, INSERT, UPDATE ON emr.form_record TO rosela_emr;
GRANT SELECT ON emr.form_definition, emr.form_record TO rosela_readonly;

ALTER TABLE emr.form_record ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON emr.form_record
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
