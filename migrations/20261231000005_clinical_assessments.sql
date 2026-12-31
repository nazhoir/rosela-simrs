-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Clinical forms beyond screenings: assessments, observations, examinations,
-- criteria and notes.

-- When the observation was made, which can be earlier than its entry.
ALTER TABLE emr.form_record ADD COLUMN observed_at timestamptz;
UPDATE emr.form_record SET observed_at = created_at;
ALTER TABLE emr.form_record ALTER COLUMN observed_at SET NOT NULL;

-- A form that only records what was found has no conclusion. The checks in
-- the first version were not named; find this one by what it says.
DO $$
DECLARE
    name text;
BEGIN
    SELECT conname INTO STRICT name FROM pg_constraint
    WHERE conrelid = 'emr.form_record'::regclass AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%outcome IS NOT NULL%';
    EXECUTE format('ALTER TABLE emr.form_record DROP CONSTRAINT %I', name);
END;
$$;
ALTER TABLE emr.form_record
    ADD CONSTRAINT form_record_signed CHECK (status <> 'signed' OR signed_at IS NOT NULL),
    ADD CONSTRAINT form_record_outcome CHECK (status <> 'signed' OR (outcome IS NULL) = (level IS NULL));
CREATE INDEX form_record_series ON emr.form_record (visit_id, form_code, observed_at);

CREATE OR REPLACE FUNCTION emr.keep_signed_form() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'draft' AND
       (NEW.answers, NEW.result, NEW.outcome, NEW.level, NEW.definition, NEW.author_id,
        NEW.author_name, NEW.signed_at, NEW.visit_id, NEW.observed_at)
       IS DISTINCT FROM
       (OLD.answers, OLD.result, OLD.outcome, OLD.level, OLD.definition, OLD.author_id,
        OLD.author_name, OLD.signed_at, OLD.visit_id, OLD.observed_at) THEN
        RAISE EXCEPTION 'a signed form cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

-- Phrases and templates that a facility keeps for its forms and reports:
-- nursing problems with their plans, report templates, education texts.
CREATE TABLE emr.phrase (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    list        text NOT NULL,
    -- A nursing plan belongs to its problem.
    parent_id   uuid REFERENCES emr.phrase (id),
    title       text NOT NULL,
    -- The text a template fills in; empty for a phrase, whose title is used.
    body        text,
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX phrase_title ON emr.phrase
    (facility_id, list, COALESCE(parent_id, '00000000-0000-0000-0000-000000000000'), lower(title));

INSERT INTO iam.permission (code, description) VALUES
    ('emr.phrase.manage', 'Manage the phrases and templates of clinical forms');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, 'emr.phrase.manage' FROM iam.role r
WHERE r.code IN ('system_admin', 'facility_admin', 'doctor', 'nurse')
ON CONFLICT DO NOTHING;

GRANT SELECT, INSERT, UPDATE ON emr.phrase TO rosela_emr;
GRANT SELECT ON emr.phrase TO rosela_readonly;
ALTER TABLE emr.phrase ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON emr.phrase
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
