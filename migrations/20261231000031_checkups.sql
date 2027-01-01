-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Check-ups that a company books for its people: one booking, an appointment
-- for each person, and a note when the results of a person are ready.

CREATE TABLE visit.checkup (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    guarantor_id uuid NOT NULL REFERENCES billing.guarantor (id),
    unit_id      uuid NOT NULL REFERENCES core.unit (id),
    day          date NOT NULL,
    -- What was agreed on, such as the package.
    note         text,
    created_at   timestamptz NOT NULL DEFAULT now(),
    created_by   uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number)
);
CREATE INDEX checkup_day ON visit.checkup (facility_id, day);

ALTER TABLE visit.appointment
    ADD COLUMN checkup_id  uuid REFERENCES visit.checkup (id),
    -- The person's number at the company.
    ADD COLUMN employee_no text,
    ADD COLUMN results_at  timestamptz,
    ADD COLUMN results_by  uuid REFERENCES iam.user_account (id),
    ADD CONSTRAINT appointment_results CHECK (results_at IS NULL OR status = 'arrived');
CREATE INDEX appointment_checkup ON visit.appointment (checkup_id) WHERE checkup_id IS NOT NULL;

ALTER TABLE visit.checkup ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON visit.checkup USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
