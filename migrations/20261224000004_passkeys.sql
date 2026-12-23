-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Passkeys as the main second factor. TOTP gets its own flag, because MFA
-- can now be on with passkeys only.

ALTER TABLE iam.user_account ADD COLUMN totp_enabled boolean NOT NULL DEFAULT false;
UPDATE iam.user_account SET totp_enabled = true WHERE mfa_enabled AND totp_secret_enc IS NOT NULL;

CREATE TABLE iam.passkey (
    id            uuid PRIMARY KEY,
    user_id       uuid NOT NULL REFERENCES iam.user_account (id),
    credential_id bytea NOT NULL UNIQUE,
    -- Set by the user, for example "Laptop poli" or "Ponsel".
    name          text NOT NULL,
    -- webauthn-rs Passkey as JSON: public key, credential ID, counter.
    passkey       jsonb NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    last_used_at  timestamptz
);
CREATE INDEX passkey_user ON iam.passkey (user_id);
