-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: Rosela as an OpenID Connect provider, so the hospital's other
-- applications can sign staff in with their Rosela account. An
-- administrator registers each application (client) with its redirect
-- URIs; applications use the authorization code flow with PKCE. Codes and
-- access tokens are stored as digests; the ES256 signing key is sealed
-- with the installation's data key.

CREATE TABLE iam.sso_client (
    id             uuid PRIMARY KEY,
    client_id      text NOT NULL UNIQUE CHECK (client_id ~ '^[a-z0-9][a-z0-9-]{2,62}$'),
    name           text NOT NULL,
    -- SHA-256 of the client secret; empty for a public client (a native
    -- or single-page application), which must use PKCE.
    secret_digest  text,
    redirect_uris  text[] NOT NULL CHECK (cardinality(redirect_uris) BETWEEN 1 AND 10),
    is_active      boolean NOT NULL DEFAULT true,
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE iam.sso_signing_key (
    kid         text PRIMARY KEY,
    -- PKCS#8, AES-GCM with the key id as associated data.
    private_key bytea NOT NULL,
    public_key  bytea NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    retired_at  timestamptz
);
CREATE UNIQUE INDEX sso_signing_key_current ON iam.sso_signing_key ((true)) WHERE retired_at IS NULL;

CREATE TABLE iam.sso_code (
    code_digest    text PRIMARY KEY,
    client_id      uuid NOT NULL REFERENCES iam.sso_client (id),
    user_id        uuid NOT NULL REFERENCES iam.user_account (id),
    redirect_uri   text NOT NULL,
    scope          text NOT NULL,
    nonce          text,
    code_challenge text,
    auth_time      timestamptz NOT NULL,
    expires_at     timestamptz NOT NULL,
    used_at        timestamptz
);

CREATE TABLE iam.sso_token (
    token_digest text PRIMARY KEY,
    client_id    uuid NOT NULL REFERENCES iam.sso_client (id),
    user_id      uuid NOT NULL REFERENCES iam.user_account (id),
    scope        text NOT NULL,
    expires_at   timestamptz NOT NULL
);
CREATE INDEX sso_token_user ON iam.sso_token (user_id);

-- Secrets and keys stay out of the read-only role.
REVOKE SELECT ON iam.sso_signing_key, iam.sso_code, iam.sso_token FROM rosela_readonly;
REVOKE SELECT ON iam.sso_client FROM rosela_readonly;
GRANT SELECT (id, client_id, name, redirect_uris, is_active, created_by, created_at, updated_at)
    ON iam.sso_client TO rosela_readonly;

INSERT INTO iam.permission (code, description) VALUES
    ('iam.sso_client.manage', 'Register the applications that sign staff in with Rosela');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'iam.sso_client.manage' FROM iam.role WHERE code = 'system_admin'
ON CONFLICT DO NOTHING;
