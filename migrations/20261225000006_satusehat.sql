-- SPDX-License-Identifier: AGPL-3.0-or-later
-- SATUSEHAT for outpatients: each finished visit is sent once as a FHIR
-- transaction (Encounter, Condition, vital sign Observation, Procedure and
-- MedicationRequest) through the outbox. Settings are per facility; the
-- client secret is encrypted with the installation's data key.

CREATE TABLE integration.satusehat_setting (
    facility_id     uuid PRIMARY KEY REFERENCES core.facility (id),
    enabled         boolean NOT NULL DEFAULT false,
    environment     text NOT NULL CHECK (environment IN ('development', 'staging', 'production')),
    auth_url        text NOT NULL,
    base_url        text NOT NULL,
    organization_id text NOT NULL,
    client_id       text NOT NULL,
    -- AES-GCM with the facility id as associated data; never returned.
    client_secret   bytea NOT NULL,
    updated_at      timestamptz NOT NULL DEFAULT now(),
    updated_by      uuid NOT NULL REFERENCES iam.user_account (id)
);

-- The SATUSEHAT Location of each polyclinic.
CREATE TABLE integration.satusehat_location (
    unit_id     uuid PRIMARY KEY REFERENCES core.unit (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    location_id text NOT NULL,
    updated_at  timestamptz NOT NULL DEFAULT now()
);

-- Where each visit stands with SATUSEHAT.
CREATE TABLE integration.satusehat_submission (
    visit_id     uuid PRIMARY KEY REFERENCES visit.visit (id),
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    status       text NOT NULL DEFAULT 'queued'
                 CHECK (status IN ('queued', 'sent', 'failed', 'skipped')),
    attempts     integer NOT NULL DEFAULT 0,
    encounter_id text,
    -- What SATUSEHAT created: [{"resource_type": "Condition", "id": "..."}].
    resources    jsonb NOT NULL DEFAULT '[]',
    -- A short code the screen explains (patient_without_nik, ...), and the
    -- answer of SATUSEHAT for the operator.
    problem      text,
    detail       text,
    queued_at    timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    sent_at      timestamptz,
    CHECK ((status = 'sent') = (encounter_id IS NOT NULL))
);
CREATE INDEX satusehat_submission_day ON integration.satusehat_submission (facility_id, queued_at DESC);

INSERT INTO iam.permission (code, description) VALUES
    ('integration.satusehat.read', 'See what was sent to SATUSEHAT'),
    ('integration.satusehat.manage', 'Change SATUSEHAT settings and send again');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'integration.satusehat.read'), ('system_admin', 'integration.satusehat.manage'),
    ('facility_admin', 'integration.satusehat.read'), ('facility_admin', 'integration.satusehat.manage')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

-- The sender reads the record of a finished visit and stores the SATUSEHAT
-- ids it learns; it changes nothing else.
GRANT USAGE ON SCHEMA emr, pharmacy, visit, patient TO rosela_integration;
GRANT SELECT ON emr.diagnosis, emr.procedure, emr.vital_sign, emr.prescription,
    emr.prescription_item, pharmacy.drug, visit.visit, patient.patient TO rosela_integration;
GRANT UPDATE (ihs_number) ON patient.patient TO rosela_integration;
GRANT UPDATE (ihs_number) ON core.employee TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'integration.satusehat_setting', 'integration.satusehat_location',
        'integration.satusehat_submission'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
