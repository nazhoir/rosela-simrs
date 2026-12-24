-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: a read-only FHIR R4 interface for outside parties (another
-- hospital that takes a referral, an insurer, the health office). A facility
-- registers each party as a client with the resource types it may read and
-- the purpose; the party gets short-lived access tokens with the OAuth 2.0
-- client credentials grant. Only digests of secrets and tokens are stored,
-- and every read is audited.

CREATE SCHEMA fhir;

CREATE TABLE fhir.client (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    client_id     text NOT NULL UNIQUE CHECK (client_id ~ '^[a-z0-9][a-z0-9-]{2,62}$'),
    name          text NOT NULL,
    -- Why the party reads the records, recorded with the registration.
    purpose       text NOT NULL,
    -- SHA-256 of the client secret.
    secret_digest text NOT NULL,
    resource_types text[] NOT NULL CHECK (
        cardinality(resource_types) BETWEEN 1 AND 5
        AND resource_types <@ ARRAY['Patient', 'Encounter', 'Condition', 'Observation',
                                    'DiagnosticReport']),
    is_active     boolean NOT NULL DEFAULT true,
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    created_at    timestamptz NOT NULL DEFAULT now(),
    last_used_at  timestamptz
);

CREATE TABLE fhir.token (
    -- SHA-256 of the access token.
    token_digest text PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    client_id    uuid NOT NULL REFERENCES fhir.client (id),
    expires_at   timestamptz NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX fhir_token_client ON fhir.token (client_id);

INSERT INTO iam.permission (code, description) VALUES
    ('fhir.client.manage', 'Register outside parties that read records through the FHIR API');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'fhir.client.manage'), ('facility_admin', 'fhir.client.manage')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_fhir') THEN
        CREATE ROLE rosela_fhir NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA fhir TO rosela_fhir;
GRANT SELECT, INSERT, UPDATE ON fhir.client TO rosela_fhir;
GRANT SELECT, INSERT, DELETE ON fhir.token TO rosela_fhir;
GRANT rosela_fhir TO rosela_runtime;
-- The read-only role sees who may read, never secret or token digests.
GRANT USAGE ON SCHEMA fhir TO rosela_readonly;
GRANT SELECT (id, facility_id, client_id, name, purpose, resource_types, is_active, created_by,
              created_at, last_used_at) ON fhir.client TO rosela_readonly;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['fhir.client', 'fhir.token'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
