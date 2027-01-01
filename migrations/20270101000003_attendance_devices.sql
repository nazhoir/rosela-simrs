-- SPDX-License-Identifier: AGPL-3.0-or-later
--- Attendance by card and by attendance machine. Every scan is kept as a
--- punch; the attendance of a day is worked out from its punches.
---
--- Rosela holds no fingerprint, face or photo. Those stay in the machine,
--- which sends only a number and a time.

ALTER TABLE iam.device DROP CONSTRAINT device_kind_check;
ALTER TABLE iam.device ADD CONSTRAINT device_kind_check
    CHECK (kind IN ('kiosk', 'queue_display', 'attendance_station'));

ALTER TABLE hr.attendance DROP CONSTRAINT attendance_source_check;
ALTER TABLE hr.attendance ADD CONSTRAINT attendance_source_check
    CHECK (source IN ('web', 'mobile', 'card', 'machine'));

-- A forgotten clock-out must not stop the next day from being recorded.
DROP INDEX hr.attendance_open;
CREATE INDEX attendance_open ON hr.attendance (employee_id, clock_in_at) WHERE clock_out_at IS NULL;

CREATE FUNCTION hr.late_minutes(shift uuid, facility uuid, day date, clock_in timestamptz)
RETURNS integer LANGUAGE sql STABLE
RETURN coalesce((SELECT greatest(0, floor(extract(epoch FROM
        clock_in - ((day + s.starts_at) AT TIME ZONE f.time_zone)) / 60)::int - s.grace_minutes)
    FROM hr.shift s, core.facility f WHERE s.id = shift AND f.id = facility), 0);

CREATE FUNCTION hr.early_minutes(shift uuid, facility uuid, day date, clock_out timestamptz)
RETURNS integer LANGUAGE sql STABLE
RETURN coalesce((SELECT greatest(0, ceil(extract(epoch FROM
        ((day + s.ends_at + CASE WHEN s.ends_at <= s.starts_at THEN interval '1 day'
                                 ELSE interval '0' END) AT TIME ZONE f.time_zone)
        - clock_out) / 60)::int)
    FROM hr.shift s, core.facility f WHERE s.id = shift AND f.id = facility), 0);

-- What an employee is known by at a station and at a machine.
CREATE TABLE hr.clock_identity (
    employee_id uuid PRIMARY KEY REFERENCES core.employee (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    -- In the barcode of the card.
    card_code   text,
    -- The number of the employee in the machines of the facility.
    machine_pin text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, card_code),
    UNIQUE (facility_id, machine_pin)
);

CREATE TABLE hr.clock_machine (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    name          text NOT NULL,
    -- All a machine says about who it is.
    serial_number text NOT NULL UNIQUE,
    -- Where it may send from; empty for anywhere.
    network       inet,
    -- Older records in the machine are left alone.
    since         date NOT NULL,
    is_active     boolean NOT NULL DEFAULT true,
    -- How far the machine says it has sent.
    last_stamp    text,
    last_seen_at  timestamptz,
    created_at    timestamptz NOT NULL DEFAULT now(),
    created_by    uuid NOT NULL REFERENCES iam.user_account (id)
);
CREATE INDEX clock_machine_facility ON hr.clock_machine (facility_id);

CREATE TABLE hr.punch (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    source      text NOT NULL CHECK (source IN ('card', 'machine')),
    device_id   uuid REFERENCES iam.device (id),
    machine_id  uuid REFERENCES hr.clock_machine (id),
    pin         text,
    -- Empty while the number belongs to nobody.
    employee_id uuid REFERENCES core.employee (id),
    punched_at  timestamptz NOT NULL,
    received_at timestamptz NOT NULL DEFAULT now(),
    -- Looked at once the employee is known. Without a day it fits no shift.
    settled     boolean NOT NULL DEFAULT false,
    day         date,
    CHECK ((source = 'card') = (device_id IS NOT NULL)),
    CHECK ((source = 'machine') = (machine_id IS NOT NULL AND pin IS NOT NULL)),
    UNIQUE (machine_id, pin, punched_at)
);
CREATE INDEX punch_list ON hr.punch (facility_id, punched_at);
CREATE INDEX punch_employee ON hr.punch (employee_id, day);
CREATE INDEX punch_open ON hr.punch (facility_id, punched_at) WHERE NOT settled;

INSERT INTO iam.permission (code, description) VALUES
    ('hr.clock.manage', 'Issue attendance cards and set up attendance machines');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'hr.clock.manage' FROM iam.role WHERE code IN ('system_admin', 'facility_admin', 'hr_officer')
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['clock_identity', 'clock_machine', 'punch'] LOOP
        EXECUTE format('ALTER TABLE hr.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('CREATE POLICY facility_scope ON hr.%I
            USING (core.in_facility_scope(facility_id))
            WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
-- Whoever holds a card code can clock in with it, so reports do not see it.
REVOKE SELECT ON hr.clock_identity FROM rosela_readonly;
GRANT SELECT (employee_id, facility_id, machine_pin) ON hr.clock_identity TO rosela_readonly;
