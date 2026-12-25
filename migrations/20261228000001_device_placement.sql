-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Where a kiosk or queue display stands: the units it serves and, for a
-- queue display, whether it shows the calls, says them, or both. A device
-- with no units serves every unit of its facility, as before.

ALTER TABLE iam.device
    ADD COLUMN mode text NOT NULL DEFAULT 'display_voice'
        CHECK (mode IN ('display_voice', 'display_only', 'voice_only'));

CREATE TABLE iam.device_unit (
    device_id uuid NOT NULL REFERENCES iam.device (id) ON DELETE CASCADE,
    unit_id   uuid NOT NULL REFERENCES core.unit (id),
    PRIMARY KEY (device_id, unit_id)
);
CREATE INDEX device_unit_unit ON iam.device_unit (unit_id);
