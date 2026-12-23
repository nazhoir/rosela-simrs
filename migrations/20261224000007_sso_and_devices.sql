-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Single sign-on identities linked to accounts, and kiosk and queue display
-- devices that sign in with their own token instead of a person's account.

CREATE TABLE iam.user_identity (
    user_id   uuid NOT NULL REFERENCES iam.user_account (id),
    issuer    text NOT NULL,
    subject   text NOT NULL,
    -- Shown to the user so they recognise the linked account; verified by
    -- the provider. Never used to find an account.
    email     text,
    linked_at timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    PRIMARY KEY (issuer, subject)
);
CREATE INDEX user_identity_user ON iam.user_identity (user_id);

CREATE TABLE iam.device (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    name               text NOT NULL,
    kind               text NOT NULL CHECK (kind IN ('kiosk', 'queue_display')),
    -- SHA-256 of the one-time pairing code; cleared once paired.
    pairing_code_hash  text,
    pairing_expires_at timestamptz,
    -- SHA-256 of the device token.
    token_hash         text UNIQUE,
    paired_at          timestamptz,
    last_seen_at       timestamptz,
    revoked_at         timestamptz,
    created_at         timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX device_facility ON iam.device (facility_id, created_at DESC);
CREATE UNIQUE INDEX device_pairing_code ON iam.device (pairing_code_hash) WHERE pairing_code_hash IS NOT NULL;

INSERT INTO iam.permission (code, description) VALUES
    ('iam.device.manage', 'Pair and revoke kiosk and queue display devices');
INSERT INTO iam.role_permission (role_id, permission_code) VALUES
    ('01940000-0000-7000-8000-000000000001', 'iam.device.manage'),
    ('01940000-0000-7000-8000-000000000002', 'iam.device.manage');
