-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: human resources basics. The facility defines its shifts, plans
-- a duty roster of employees per day, and staff clock in and out through
-- their own account (linked to their employee record). Staff ask for
-- leave, which an HR officer approves or rejects; annual leave is counted
-- against a yearly entitlement. The monthly recap compares the roster with
-- attendance and leave.

CREATE SCHEMA hr;

CREATE TABLE hr.setting (
    facility_id           uuid PRIMARY KEY REFERENCES core.facility (id),
    -- Days of annual leave each employee gets per calendar year.
    annual_leave_days     integer NOT NULL DEFAULT 12 CHECK (annual_leave_days BETWEEN 0 AND 60),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    updated_by            uuid REFERENCES iam.user_account (id)
);

CREATE TABLE hr.shift (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    code          text NOT NULL CHECK (code ~ '^[A-Z0-9]{1,6}$'),
    name          text NOT NULL,
    starts_at     time NOT NULL,
    -- Ends the next day when it is not after the start (a night shift).
    ends_at       time NOT NULL,
    -- Minutes after the start before a clock-in counts as late.
    grace_minutes integer NOT NULL DEFAULT 0 CHECK (grace_minutes BETWEEN 0 AND 120),
    is_active     boolean NOT NULL DEFAULT true,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE hr.roster (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    employee_id uuid NOT NULL REFERENCES core.employee (id),
    day         date NOT NULL,
    shift_id    uuid NOT NULL REFERENCES hr.shift (id),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (employee_id, day)
);
CREATE INDEX roster_day ON hr.roster (facility_id, day);

CREATE TABLE hr.attendance (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    employee_id   uuid NOT NULL REFERENCES core.employee (id),
    -- The day of the shift (the day of the clock-in when there is none).
    day           date NOT NULL,
    shift_id      uuid REFERENCES hr.shift (id),
    clock_in_at   timestamptz NOT NULL,
    clock_out_at  timestamptz CHECK (clock_out_at IS NULL OR clock_out_at >= clock_in_at),
    late_minutes  integer NOT NULL DEFAULT 0 CHECK (late_minutes >= 0),
    early_minutes integer NOT NULL DEFAULT 0 CHECK (early_minutes >= 0),
    -- Where the clock-in came from: the web app or the mobile app.
    source        text NOT NULL CHECK (source IN ('web', 'mobile')),
    note          text,
    -- A correction by HR, with its reason.
    corrected_by  uuid REFERENCES iam.user_account (id),
    correction    text,
    UNIQUE (employee_id, day)
);
CREATE UNIQUE INDEX attendance_open ON hr.attendance (employee_id) WHERE clock_out_at IS NULL;
CREATE INDEX attendance_day ON hr.attendance (facility_id, day);

CREATE TABLE hr.leave_request (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    employee_id   uuid NOT NULL REFERENCES core.employee (id),
    kind          text NOT NULL CHECK (kind IN ('annual', 'sick', 'permission', 'maternity', 'other')),
    first_day     date NOT NULL,
    last_day      date NOT NULL CHECK (last_day >= first_day),
    -- Working days asked for: the days of the period on the roster, or
    -- every day when nothing is rostered.
    days          integer NOT NULL CHECK (days > 0),
    reason        text NOT NULL,
    status        text NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'rejected', 'cancelled')),
    requested_by  uuid NOT NULL REFERENCES iam.user_account (id),
    requested_at  timestamptz NOT NULL DEFAULT now(),
    decided_by    uuid REFERENCES iam.user_account (id),
    decided_at    timestamptz,
    decision_note text,
    CHECK ((status IN ('approved', 'rejected')) = (decided_at IS NOT NULL))
);
CREATE INDEX leave_employee ON hr.leave_request (employee_id, first_day);
CREATE INDEX leave_status ON hr.leave_request (facility_id, status, first_day);

INSERT INTO iam.permission (code, description) VALUES
    ('hr.attendance.record', 'Clock in and out and ask for leave as oneself'),
    ('hr.attendance.read', 'See the roster, attendance and leave of all staff'),
    ('hr.roster.manage', 'Set up shifts and plan the duty roster'),
    ('hr.leave.approve', 'Approve or reject leave and correct attendance');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000023', 'hr_officer', 'Staf SDM', true)
ON CONFLICT DO NOTHING;

-- Every system role may clock in and ask for leave.
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'hr.attendance.record' FROM iam.role WHERE is_system
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'hr.attendance.read'), ('system_admin', 'hr.roster.manage'),
    ('system_admin', 'hr.leave.approve'),
    ('facility_admin', 'hr.attendance.read'), ('facility_admin', 'hr.roster.manage'),
    ('facility_admin', 'hr.leave.approve'),
    ('hr_officer', 'hr.attendance.read'), ('hr_officer', 'hr.roster.manage'),
    ('hr_officer', 'hr.leave.approve'),
    ('hr_officer', 'core.facility.read'), ('hr_officer', 'core.unit.read'),
    ('hr_officer', 'core.employee.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_hr') THEN
        CREATE ROLE rosela_hr NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA hr TO rosela_hr, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA hr TO rosela_hr;
GRANT DELETE ON hr.roster TO rosela_hr;
ALTER DEFAULT PRIVILEGES IN SCHEMA hr GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_hr;
GRANT SELECT ON ALL TABLES IN SCHEMA hr TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA hr GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_hr TO rosela_runtime;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['hr.setting', 'hr.shift', 'hr.roster', 'hr.attendance',
                             'hr.leave_request'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
