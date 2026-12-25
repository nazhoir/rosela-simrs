-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Where the calls of a unit are said out loud: by the queue displays that
-- serve it (as before), by the staff computers of the unit that have the
-- call voice turned on (a doctor's room PC running Rosela), or by both.

ALTER TABLE core.unit
    ADD COLUMN call_voice text NOT NULL DEFAULT 'devices'
        CHECK (call_voice IN ('devices', 'workstation', 'both'));
