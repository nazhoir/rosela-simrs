-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What the opt-in registry sender last delivered, so each message goes out
-- only as often as promised (update check daily, facility registration when
-- it changes or weekly, statistics monthly), and the newest release the
-- registry reported.

CREATE TABLE telemetry.delivery (
    -- update_check, registration:<facility id> or stats:<facility id>
    key          text PRIMARY KEY,
    facility_id  uuid REFERENCES core.facility (id),
    last_sent_at timestamptz,
    -- SHA-256 of the last payload, to send a registration again when it changed.
    payload_hash bytea,
    last_error   text,
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE telemetry.release (
    singleton      boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    latest_version text NOT NULL,
    release_url    text,
    security       boolean NOT NULL DEFAULT false,
    checked_at     timestamptz NOT NULL DEFAULT now()
);

-- The sender works across facilities with system scope; facility admins
-- read nothing of it directly.
