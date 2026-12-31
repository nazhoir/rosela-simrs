-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Letters and consents: clinical forms that read as a text, carry a number
-- and are signed by the patient, the family or a witness.

-- The letterhead of what the facility gives out.
ALTER TABLE core.facility
    ADD COLUMN address text,
    ADD COLUMN phone   text,
    ADD COLUMN email   text;

ALTER TABLE emr.form_record
    ADD COLUMN number     text,
    -- [{"role", "name", "drawing"}]; the drawing is an SVG path.
    ADD COLUMN signatures jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(signatures) = 'array');

-- A correction keeps the number of the letter it corrects.
CREATE UNIQUE INDEX form_record_number ON emr.form_record (facility_id, number)
    WHERE number IS NOT NULL AND replaces IS NULL;

CREATE TABLE emr.letter_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, code, year)
);

CREATE OR REPLACE FUNCTION emr.keep_signed_form() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'draft' AND
       (NEW.answers, NEW.result, NEW.outcome, NEW.level, NEW.definition, NEW.author_id,
        NEW.author_name, NEW.signed_at, NEW.visit_id, NEW.observed_at, NEW.number, NEW.signatures)
       IS DISTINCT FROM
       (OLD.answers, OLD.result, OLD.outcome, OLD.level, OLD.definition, OLD.author_id,
        OLD.author_name, OLD.signed_at, OLD.visit_id, OLD.observed_at, OLD.number, OLD.signatures) THEN
        RAISE EXCEPTION 'a signed form cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

GRANT SELECT, INSERT, UPDATE ON emr.letter_counter TO rosela_emr;
ALTER TABLE emr.letter_counter ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON emr.letter_counter
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

-- The front office takes consents without reading the medical record.
INSERT INTO iam.permission (code, description) VALUES
    ('emr.consent.record', 'Record consents and administrative letters');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, 'emr.consent.record' FROM iam.role r
WHERE r.code IN ('system_admin', 'registration_officer', 'doctor', 'nurse')
ON CONFLICT DO NOTHING;
