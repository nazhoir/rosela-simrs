-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What follows a visit to SATUSEHAT: allergies, assessment with prognosis,
-- plan, coverage, summary, medicines handed over, immunisations, diets and
-- the studies of anatomical pathology and microbiology. Each goes in a
-- message of its own after the Encounter, so that one refusal holds back
-- nothing else.

-- A visit can have several of these, so the visit's id with the kind is the
-- key for what belongs to the visit as a whole.
ALTER TABLE integration.satusehat_report
    DROP CONSTRAINT satusehat_report_pkey,
    DROP CONSTRAINT satusehat_report_kind_check,
    ADD PRIMARY KEY (order_id, kind),
    ADD CONSTRAINT satusehat_report_kind_check CHECK (kind IN (
        'laboratory', 'radiology', 'microbiology', 'pathology', 'allergies', 'impression',
        'care_plan', 'coverage', 'summary', 'dispense', 'immunization', 'diets'));
CREATE INDEX satusehat_report_visit ON integration.satusehat_report (visit_id);

-- Off until the facility turns it on: these carry the words of the record.
ALTER TABLE integration.satusehat_setting
    ADD COLUMN extended boolean NOT NULL DEFAULT false;

-- Names used here and what SATUSEHAT calls them. `local` is the vaccine as it
-- is written on the record, or the id of a diet.
CREATE TABLE integration.satusehat_term (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('vaccine', 'diet')),
    local       text NOT NULL,
    code        text NOT NULL,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, kind, local)
);
GRANT SELECT ON integration.satusehat_term TO rosela_integration;
ALTER TABLE integration.satusehat_term ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON integration.satusehat_term
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE emr.allergy
    ADD COLUMN category text CHECK (category IN ('medication', 'food', 'environment', 'biologic'));

ALTER TABLE emr.progress_note
    ADD COLUMN prognosis text CHECK (prognosis IN ('good', 'fair', 'guarded', 'poor'));

ALTER TABLE emr.immunization
    ADD COLUMN expires_on date,
    ADD COLUMN programme text CHECK (programme IN
        ('basic', 'toddler', 'school', 'women', 'additional', 'special', 'elective'));
