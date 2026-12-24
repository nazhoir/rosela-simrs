-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: the patient portal. Registration staff invite a patient, which
-- gives a one-time activation code to hand over in person; the patient
-- sets a password with their medical record number, birth date and that
-- code, then signs in to see their visits, validated laboratory results,
-- radiology reports and invoices. Only digests of codes and session
-- tokens are stored.

CREATE SCHEMA portal;

CREATE TABLE portal.account (
    patient_id            uuid PRIMARY KEY REFERENCES patient.patient (id),
    facility_id           uuid NOT NULL REFERENCES core.facility (id),
    status                text NOT NULL CHECK (status IN ('invited', 'active', 'revoked')),
    password_hash         text,
    -- SHA-256 of the activation code; cleared once used.
    activation_digest     text,
    activation_expires_at timestamptz,
    invited_by            uuid NOT NULL REFERENCES iam.user_account (id),
    invited_at            timestamptz NOT NULL DEFAULT now(),
    activated_at          timestamptz,
    revoked_by            uuid REFERENCES iam.user_account (id),
    revoked_at            timestamptz,
    last_login_at         timestamptz,
    CHECK (status <> 'active' OR password_hash IS NOT NULL),
    CHECK ((activation_digest IS NULL) = (activation_expires_at IS NULL))
);

CREATE TABLE portal.session (
    -- SHA-256 of the session token.
    token_digest text PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    patient_id   uuid NOT NULL REFERENCES portal.account (patient_id),
    csrf_token   text NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL
);
CREATE INDEX portal_session_patient ON portal.session (patient_id);

INSERT INTO iam.permission (code, description) VALUES
    ('portal.access.manage', 'Invite patients to the patient portal and revoke their access');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'portal.access.manage'), ('facility_admin', 'portal.access.manage'),
    ('registration_officer', 'portal.access.manage')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_portal') THEN
        CREATE ROLE rosela_portal NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA portal TO rosela_portal;
GRANT SELECT, INSERT, UPDATE ON portal.account TO rosela_portal;
GRANT SELECT, INSERT, UPDATE, DELETE ON portal.session TO rosela_portal;
GRANT rosela_portal TO rosela_runtime;
-- The read-only role sees who has access, never password or code digests.
GRANT USAGE ON SCHEMA portal TO rosela_readonly;
GRANT SELECT (patient_id, facility_id, status, invited_by, invited_at, activated_at, revoked_by,
              revoked_at, last_login_at) ON portal.account TO rosela_readonly;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['portal.account', 'portal.session'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
