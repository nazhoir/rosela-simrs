-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Building work in the facility: the records of its risk assessments,
-- rounds and closing checks belong to a project.

CREATE TABLE quality.project (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    name            text NOT NULL,
    location        text NOT NULL,
    unit_id         uuid REFERENCES core.unit (id),
    contractor      text,
    starts_on       date NOT NULL,
    -- The planned end.
    ends_on         date,
    status          text NOT NULL DEFAULT 'planned'
                        CHECK (status IN ('planned', 'running', 'stopped', 'finished')),
    -- How many days may pass between two rounds; none when no rounds are due.
    icra_every_days smallint CHECK (icra_every_days BETWEEN 1 AND 90),
    pcra_every_days smallint CHECK (pcra_every_days BETWEEN 1 AND 90),
    note            text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    created_by      uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK (ends_on IS NULL OR ends_on >= starts_on)
);
CREATE INDEX project_facility ON quality.project (facility_id, starts_on DESC);

ALTER TABLE quality.record ADD COLUMN project_id uuid REFERENCES quality.project (id);
CREATE INDEX record_project ON quality.record (project_id, occurred_on)
    WHERE project_id IS NOT NULL;

CREATE FUNCTION quality.keep_project_of_record() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'a quality record cannot be changed' USING ERRCODE = 'restrict_violation';
END;
$$;
CREATE TRIGGER keep_project_of_record BEFORE UPDATE ON quality.record
    FOR EACH ROW WHEN (OLD.project_id IS DISTINCT FROM NEW.project_id)
    EXECUTE FUNCTION quality.keep_project_of_record();

ALTER TABLE quality.project ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON quality.project
    USING (core.in_facility_scope(facility_id)) WITH CHECK (core.in_facility_scope(facility_id));
GRANT SELECT, INSERT, UPDATE ON quality.project TO rosela_quality;
