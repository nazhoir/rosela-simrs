-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Devices a user has signed in from, and security notices for the user
-- (a sign-in from a new device, a copied refresh token, a locked account).

CREATE TABLE iam.known_device (
    user_id       uuid NOT NULL REFERENCES iam.user_account (id),
    -- SHA-256 of the random device ID kept in a cookie or by the native app.
    device_hash   text NOT NULL,
    user_agent    text,
    first_seen_at timestamptz NOT NULL DEFAULT now(),
    last_seen_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, device_hash)
);

CREATE TABLE iam.notification (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES iam.user_account (id),
    kind       text NOT NULL CHECK (kind IN ('new_device_login', 'refresh_token_reused', 'account_locked')),
    details    jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at timestamptz NOT NULL DEFAULT now(),
    read_at    timestamptz
);
CREATE INDEX notification_user_time ON iam.notification (user_id, created_at DESC);
