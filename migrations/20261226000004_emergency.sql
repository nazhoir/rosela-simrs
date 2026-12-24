-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: the emergency department (IGD). An arrival is a visit to a unit
-- of kind 'emergency' with how the patient came and why; a patient who
-- cannot be identified yet is registered on the spot. Triage gives a level
-- from 1 (resuscitation) to 5 (not urgent) and can be repeated; every
-- triage stays on record. The visit ends with a disposition: home,
-- admitted, referred, discharged against advice, left before being seen,
-- died or dead on arrival.

CREATE SCHEMA IF NOT EXISTS emergency;

CREATE TABLE emergency.arrival (
    visit_id           uuid PRIMARY KEY REFERENCES visit.visit (id),
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    arrived_at         timestamptz NOT NULL,
    arrival_mode       text NOT NULL
        CHECK (arrival_mode IN ('walk_in', 'ambulance', 'referral', 'police', 'other')),
    -- The referring facility, when the patient came with a referral.
    referred_from      text,
    -- Who brought the patient (family, police officer, passer-by).
    brought_by         text,
    case_kind          text NOT NULL CHECK (case_kind IN ('trauma', 'non_trauma')),
    chief_complaint    text NOT NULL,
    -- The latest triage, kept here for the board; the history is in
    -- emergency.triage.
    triage_level       smallint CHECK (triage_level BETWEEN 1 AND 5),
    triaged_at         timestamptz,
    disposition        text CHECK (disposition IN (
        'discharged', 'admitted', 'referred', 'against_advice', 'left_unseen', 'died',
        'dead_on_arrival')),
    disposition_at     timestamptz,
    disposition_by     uuid REFERENCES iam.user_account (id),
    -- Ward for an admission, facility for a referral.
    destination        text,
    disposition_reason text,
    time_of_death      timestamptz,
    disposition_note   text,
    created_by         uuid REFERENCES iam.user_account (id),
    CHECK ((triage_level IS NULL) = (triaged_at IS NULL)),
    CHECK ((disposition IS NULL) = (disposition_at IS NULL)),
    CHECK (disposition IS DISTINCT FROM 'died' OR time_of_death IS NOT NULL)
);
CREATE INDEX arrival_open ON emergency.arrival (facility_id, arrived_at)
    WHERE disposition IS NULL;

CREATE TABLE emergency.triage (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    visit_id    uuid NOT NULL REFERENCES emergency.arrival (visit_id),
    level       smallint NOT NULL CHECK (level BETWEEN 1 AND 5),
    note        text,
    triaged_at  timestamptz NOT NULL DEFAULT now(),
    triaged_by  uuid NOT NULL REFERENCES iam.user_account (id)
);
CREATE INDEX triage_visit ON emergency.triage (visit_id, triaged_at DESC);

INSERT INTO iam.permission (code, description) VALUES
    ('emergency.arrival.register', 'Register arrivals at the emergency department'),
    ('emergency.triage.record', 'Record emergency triage'),
    ('emergency.disposition.record', 'Record the disposition of an emergency visit');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'emergency.arrival.register'), ('system_admin', 'emergency.triage.record'),
    ('system_admin', 'emergency.disposition.record'),
    ('registration_officer', 'emergency.arrival.register'),
    ('nurse', 'emergency.arrival.register'), ('nurse', 'emergency.triage.record'),
    ('doctor', 'emergency.arrival.register'), ('doctor', 'emergency.triage.record'),
    ('doctor', 'emergency.disposition.record'),
    -- Choosing the doctor in charge.
    ('nurse', 'core.employee.read'), ('doctor', 'core.employee.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_emergency') THEN
        CREATE ROLE rosela_emergency NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA emergency TO rosela_emergency, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA emergency TO rosela_emergency;
ALTER DEFAULT PRIVILEGES IN SCHEMA emergency GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_emergency;
GRANT SELECT ON ALL TABLES IN SCHEMA emergency TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA emergency GRANT SELECT ON TABLES TO rosela_readonly;
-- Triage entries are never changed.
REVOKE UPDATE ON emergency.triage FROM rosela_emergency;
GRANT USAGE ON SCHEMA visit, patient TO rosela_emergency;
GRANT SELECT ON visit.visit, patient.patient TO rosela_emergency;
GRANT rosela_emergency TO rosela_runtime;

GRANT USAGE ON SCHEMA emergency TO rosela_integration;
GRANT SELECT ON emergency.arrival TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['emergency.arrival', 'emergency.triage'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
