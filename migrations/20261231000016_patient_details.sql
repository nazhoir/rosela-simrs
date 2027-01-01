-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What some facilities record about a patient beyond the identity: ethnic
-- group, language, disabilities, employer, membership of the armed forces or
-- the police, and a note for the staff. Kept apart from the identity, so
-- registering a patient stays short.

CREATE TABLE patient.detail (
    patient_id     uuid PRIMARY KEY REFERENCES patient.patient (id),
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    ethnicity      text,
    language       text,
    disabilities   text[] NOT NULL DEFAULT '{}'
        CHECK (disabilities <@ ARRAY['physical', 'vision', 'hearing', 'speech', 'intellectual',
                                     'mental']),
    -- The company or institution the patient belongs to.
    employer       text,
    force          text CHECK (force IN ('army', 'navy', 'air_force', 'police')),
    -- Serving, retired, a civil servant of the force, or family of a member.
    force_status   text CHECK (force_status IN ('active', 'retired', 'civil_servant', 'family')),
    force_grade    text,
    force_rank     text,
    force_unit     text,
    force_position text,
    -- Shown to whoever registers or treats the patient.
    note           text,
    updated_at     timestamptz NOT NULL DEFAULT now(),
    updated_by     uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK ((force IS NULL) = (force_status IS NULL)),
    CHECK (force IS NOT NULL
           OR coalesce(force_grade, force_rank, force_unit, force_position) IS NULL)
);
CREATE INDEX detail_facility ON patient.detail (facility_id);

ALTER TABLE patient.detail ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON patient.detail
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
