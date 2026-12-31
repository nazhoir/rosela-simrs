-- SPDX-License-Identifier: AGPL-3.0-or-later
-- PCare, for primary care facilities: a visit is registered there, then its
-- examination, medicines and procedures are sent; and the group activities
-- of the chronic disease programme (Prolanis).

-- The code of something here at a BPJS service. Polyclinics and doctors of
-- VClaim keep their own tables.
CREATE TABLE integration.bpjs_code (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    service     text NOT NULL CHECK (service IN ('pcare', 'pharmacy')),
    kind        text NOT NULL CHECK (kind IN ('doctor', 'polyclinic', 'drug', 'procedure')),
    -- An employee, a unit, a drug or a tariff, by kind.
    local_id    uuid NOT NULL,
    code        text NOT NULL,
    name        text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, service, kind, local_id)
);

-- A visit at PCare. The row goes when the registration there is cancelled;
-- the audit trail keeps that it was.
CREATE TABLE integration.pcare_visit (
    visit_id      uuid PRIMARY KEY REFERENCES visit.visit (id),
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    card_number   text NOT NULL,
    registered_on date NOT NULL,
    poli_code     text NOT NULL,
    care          text NOT NULL CHECK (care IN ('outpatient', 'inpatient', 'preventive')),
    sick          boolean NOT NULL,
    complaint     text,
    waist_cm      smallint CHECK (waist_cm BETWEEN 10 AND 300),
    -- The queue number PCare gave.
    queue_number  text NOT NULL,
    registered_at timestamptz NOT NULL DEFAULT now(),
    registered_by uuid NOT NULL REFERENCES iam.user_account (id),
    -- Once the examination is sent.
    visit_number  text,
    -- What was chosen for it. Shape: rosela_domain::pcare::Examination.
    content       jsonb,
    sent_at       timestamptz,
    sent_by       uuid REFERENCES iam.user_account (id),
    CHECK ((visit_number IS NULL) = (content IS NULL))
);
CREATE INDEX pcare_visit_day ON integration.pcare_visit (facility_id, registered_on);

-- Each medicine and procedure of the visit at PCare.
CREATE TABLE integration.pcare_item (
    visit_id    uuid NOT NULL REFERENCES integration.pcare_visit (visit_id) ON DELETE CASCADE,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('drug', 'procedure')),
    -- The item handed over or the procedure done.
    source_id   uuid NOT NULL,
    name        text NOT NULL,
    state       text NOT NULL CHECK (state IN ('sent', 'refused', 'unmapped')),
    -- The number PCare gave, needed to delete it there.
    number      text,
    message     text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (visit_id, kind, source_id),
    CHECK ((state = 'sent') = (number IS NOT NULL))
);

CREATE TABLE integration.pcare_activity (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    -- The number PCare gave (eduId).
    number      text NOT NULL,
    club_code   text NOT NULL,
    club_name   text NOT NULL,
    club_kind   text NOT NULL CHECK (club_kind IN ('diabetes', 'hypertension')),
    kind        text NOT NULL CHECK (kind IN ('exercise', 'education', 'both')),
    held_on     date NOT NULL,
    topic       text NOT NULL,
    speaker     text NOT NULL,
    location    text NOT NULL,
    note        text,
    cost        numeric(18, 2) NOT NULL DEFAULT 0 CHECK (cost >= 0),
    created_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number)
);
CREATE INDEX pcare_activity_day ON integration.pcare_activity (facility_id, held_on DESC);

CREATE TABLE integration.pcare_participant (
    activity_id uuid NOT NULL REFERENCES integration.pcare_activity (id) ON DELETE CASCADE,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    card_number text NOT NULL,
    full_name   text NOT NULL,
    added_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (activity_id, card_number)
);

-- The queue of primary care has a gateway of its own.
ALTER TABLE integration.bpjs_service DROP CONSTRAINT bpjs_service_service_check;
ALTER TABLE integration.bpjs_service ADD CONSTRAINT bpjs_service_service_check
    CHECK (service IN ('icare', 'pcare', 'primary_queue', 'pharmacy'));

GRANT SELECT ON integration.bpjs_code, integration.pcare_visit, integration.pcare_item,
    integration.pcare_activity, integration.pcare_participant TO rosela_integration;

INSERT INTO iam.permission (code, description) VALUES
    ('bpjs.pcare.manage', 'Send visits and group activities to PCare');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, 'bpjs.pcare.manage'
FROM iam.role_permission p
WHERE p.permission_code IN ('integration.bpjs.manage', 'bpjs.sep.manage', 'bpjs.control.create',
                            'emr.vital.record')
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.bpjs_code', 'integration.pcare_visit',
                             'integration.pcare_item', 'integration.pcare_activity',
                             'integration.pcare_participant'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
