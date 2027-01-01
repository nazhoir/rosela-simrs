-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Forms brought over from another system. The visit such a form belongs to
-- may not have been brought over, as with an inpatient stay; the record then
-- names it by its old number instead.

ALTER TABLE emr.form_record
    ALTER COLUMN visit_id DROP NOT NULL,
    ADD COLUMN old_reference text CHECK (length(old_reference) BETWEEN 1 AND 100);
ALTER TABLE emr.form_record
    ADD CONSTRAINT form_record_origin CHECK (visit_id IS NOT NULL OR old_reference IS NOT NULL),
    -- What nobody here wrote is never a draft.
    ADD CONSTRAINT form_record_old CHECK (old_reference IS NULL OR status = 'signed');
COMMENT ON COLUMN emr.form_record.old_reference IS
    'The number of the visit in the system the record was imported from.';

CREATE OR REPLACE FUNCTION emr.keep_signed_form() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.status <> 'draft' AND
       (NEW.answers, NEW.result, NEW.outcome, NEW.level, NEW.definition, NEW.author_id,
        NEW.author_name, NEW.signed_at, NEW.visit_id, NEW.old_reference, NEW.observed_at, NEW.number, NEW.signatures)
       IS DISTINCT FROM
       (OLD.answers, OLD.result, OLD.outcome, OLD.level, OLD.definition, OLD.author_id,
        OLD.author_name, OLD.signed_at, OLD.visit_id, OLD.old_reference, OLD.observed_at, OLD.number, OLD.signatures) THEN
        RAISE EXCEPTION 'a signed form cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;
