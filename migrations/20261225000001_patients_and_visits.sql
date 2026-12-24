-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 1: patients, practitioners, practice schedules and outpatient visits.
--
-- Patient identity follows Permenkes 24/2022 article 14: medical record
-- number, name and NIK at least, with social data (religion, occupation,
-- education, marital status). Medical records are never deleted (article 39),
-- so there is no DELETE grant on patient or visit data at run time.

CREATE SCHEMA IF NOT EXISTS patient;
CREATE SCHEMA IF NOT EXISTS visit;

-- Facilities outside western Indonesia use WITA or WIT; visit dates and
-- queue numbers follow the facility's own calendar day.
ALTER TABLE core.facility
    ADD COLUMN time_zone text NOT NULL DEFAULT 'Asia/Jakarta'
        CHECK (time_zone IN ('Asia/Jakarta', 'Asia/Pontianak', 'Asia/Makassar', 'Asia/Jayapura'));

-- Practitioners --------------------------------------------------------------

ALTER TABLE core.employee
    ADD COLUMN practitioner_kind text
        CHECK (practitioner_kind IN ('doctor', 'specialist', 'dentist', 'nurse', 'midwife', 'pharmacist', 'other')),
    -- Used to look the practitioner up in SATUSEHAT.
    ADD COLUMN nik text CHECK (nik ~ '^[0-9]{16}$'),
    ADD COLUMN ihs_number text;

-- Prefix of queue numbers for an outpatient unit, for example "PD" gives
-- PD-001. Defaults to the unit code when empty.
ALTER TABLE core.unit
    ADD COLUMN queue_prefix text CHECK (queue_prefix ~ '^[A-Z]{1,4}$');

CREATE TABLE core.practice_schedule (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    unit_id     uuid NOT NULL REFERENCES core.unit (id),
    employee_id uuid NOT NULL REFERENCES core.employee (id),
    -- ISO weekday: 1 is Monday, 7 is Sunday.
    weekday     smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    starts_at   time NOT NULL,
    ends_at     time NOT NULL CHECK (ends_at > starts_at),
    -- Patients per session; NULL means no limit.
    quota       integer CHECK (quota > 0),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX practice_schedule_day ON core.practice_schedule (facility_id, weekday, unit_id);

-- Patients -------------------------------------------------------------------

CREATE TABLE patient.patient (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    -- Medical record number, unique in the facility: 00-12-48-35.
    mrn                text NOT NULL CHECK (mrn ~ '^[0-9]{2}-[0-9]{2}-[0-9]{2}-[0-9]{2}$'),
    nik                text CHECK (nik ~ '^[0-9]{16}$'),
    -- Why there is no NIK: a newborn, a foreign national, or a patient who
    -- cannot be identified yet.
    nik_absent_reason  text CHECK (nik_absent_reason IN ('newborn', 'foreign_national', 'unidentified')),
    -- Passport or other document number for foreign nationals.
    other_identifier   text,
    full_name          text NOT NULL,
    birth_place        text,
    birth_date         date NOT NULL,
    sex                text NOT NULL CHECK (sex IN ('male', 'female', 'unknown')),
    religion           text CHECK (religion IN ('islam', 'protestant', 'catholic', 'hindu', 'buddhist', 'confucian', 'other')),
    occupation         text,
    education          text CHECK (education IN ('none', 'primary', 'junior_high', 'senior_high', 'diploma', 'bachelor', 'master', 'doctorate')),
    marital_status     text CHECK (marital_status IN ('single', 'married', 'divorced', 'widowed')),
    phone              text,
    address            text,
    village            text,
    district           text,
    regency            text,
    province           text,
    mother_name        text,
    emergency_name     text,
    emergency_phone    text,
    -- SATUSEHAT patient ID, filled when the NIK is found there.
    ihs_number         text,
    created_at         timestamptz NOT NULL DEFAULT now(),
    created_by         uuid REFERENCES iam.user_account (id),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    updated_by         uuid REFERENCES iam.user_account (id),
    UNIQUE (facility_id, mrn),
    CHECK ((nik IS NULL) = (nik_absent_reason IS NOT NULL))
);
CREATE UNIQUE INDEX patient_nik ON patient.patient (facility_id, nik) WHERE nik IS NOT NULL;
CREATE INDEX patient_name_trgm ON patient.patient USING gin (full_name gin_trgm_ops);
CREATE INDEX patient_birth ON patient.patient (facility_id, birth_date);

-- The last medical record number given out in each facility.
CREATE TABLE patient.mrn_sequence (
    facility_id uuid PRIMARY KEY REFERENCES core.facility (id),
    last_value  bigint NOT NULL CHECK (last_value BETWEEN 0 AND 99999999)
);

-- Visits ---------------------------------------------------------------------

CREATE TABLE visit.visit (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    patient_id      uuid NOT NULL REFERENCES patient.patient (id),
    unit_id         uuid NOT NULL REFERENCES core.unit (id),
    practitioner_id uuid REFERENCES core.employee (id),
    schedule_id     uuid REFERENCES core.practice_schedule (id),
    -- The facility's calendar day of the visit.
    visit_date      date NOT NULL,
    -- Phase 1 serves general (self-paying) patients; BPJS comes in phase 2.
    payer           text NOT NULL DEFAULT 'self_pay' CHECK (payer IN ('self_pay')),
    queue_number    integer NOT NULL CHECK (queue_number > 0),
    queue_code      text NOT NULL,
    status          text NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'ready', 'called', 'in_exam', 'finished', 'skipped', 'cancelled')),
    source          text NOT NULL CHECK (source IN ('desk', 'kiosk')),
    registered_at   timestamptz NOT NULL DEFAULT now(),
    registered_by   uuid REFERENCES iam.user_account (id),
    registered_device uuid REFERENCES iam.device (id),
    called_at       timestamptz,
    call_count      integer NOT NULL DEFAULT 0,
    exam_started_at timestamptz,
    finished_at     timestamptz,
    cancelled_reason text,
    UNIQUE (facility_id, unit_id, visit_date, queue_number)
);
CREATE INDEX visit_day ON visit.visit (facility_id, visit_date, unit_id, status);
CREATE INDEX visit_patient ON visit.visit (patient_id, registered_at DESC);
-- One active visit per patient per unit per day.
CREATE UNIQUE INDEX visit_active_once ON visit.visit (patient_id, unit_id, visit_date)
    WHERE status NOT IN ('cancelled', 'skipped');

CREATE TABLE visit.queue_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    unit_id     uuid NOT NULL REFERENCES core.unit (id),
    visit_date  date NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, unit_id, visit_date)
);

-- Permissions and roles ------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('patient.patient.read', 'Find patients and view their identity'),
    ('patient.patient.manage', 'Register patients and correct their identity'),
    ('visit.visit.read', 'View visits and queues'),
    ('visit.visit.manage', 'Register visits and cancel them'),
    ('core.schedule.manage', 'Set practitioners and practice schedules');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r, iam.permission p
WHERE r.code IN ('system_admin', 'facility_admin')
  AND p.code IN ('patient.patient.read', 'patient.patient.manage', 'visit.visit.read',
                 'visit.visit.manage', 'core.schedule.manage');

-- New system roles for outpatient work. Fixed IDs so later migrations can
-- add the permissions of later features.
INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000011', 'registration_officer', 'Petugas pendaftaran', true),
    ('01940000-0000-7000-8000-000000000012', 'nurse', 'Perawat', true),
    ('01940000-0000-7000-8000-000000000013', 'doctor', 'Dokter', true),
    ('01940000-0000-7000-8000-000000000014', 'pharmacist', 'Apoteker', true),
    ('01940000-0000-7000-8000-000000000015', 'cashier', 'Kasir', true);

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('registration_officer', 'core.facility.read'),
    ('registration_officer', 'core.unit.read'),
    ('registration_officer', 'core.employee.read'),
    ('registration_officer', 'patient.patient.read'),
    ('registration_officer', 'patient.patient.manage'),
    ('registration_officer', 'visit.visit.read'),
    ('registration_officer', 'visit.visit.manage'),
    ('nurse', 'core.facility.read'),
    ('nurse', 'core.unit.read'),
    ('nurse', 'patient.patient.read'),
    ('nurse', 'visit.visit.read'),
    ('nurse', 'terminology.code.read'),
    ('doctor', 'core.facility.read'),
    ('doctor', 'core.unit.read'),
    ('doctor', 'patient.patient.read'),
    ('doctor', 'visit.visit.read'),
    ('doctor', 'terminology.code.read'),
    ('pharmacist', 'core.facility.read'),
    ('pharmacist', 'patient.patient.read'),
    ('pharmacist', 'visit.visit.read'),
    ('cashier', 'core.facility.read'),
    ('cashier', 'core.tariff.read'),
    ('cashier', 'patient.patient.read'),
    ('cashier', 'visit.visit.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code;

-- Database roles -------------------------------------------------------------

DO $$
DECLARE
    r text;
BEGIN
    FOREACH r IN ARRAY ARRAY['rosela_patient', 'rosela_visit'] LOOP
        BEGIN
            IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = r) THEN
                EXECUTE format('CREATE ROLE %I NOLOGIN', r);
            END IF;
        EXCEPTION WHEN duplicate_object OR unique_violation THEN
            NULL;
        END;
    END LOOP;
END;
$$;

-- No DELETE: medical records are kept, corrections are updates.
GRANT USAGE ON SCHEMA patient TO rosela_patient;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA patient TO rosela_patient;
ALTER DEFAULT PRIVILEGES IN SCHEMA patient GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_patient;

GRANT USAGE ON SCHEMA visit TO rosela_visit;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA visit TO rosela_visit;
ALTER DEFAULT PRIVILEGES IN SCHEMA visit GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_visit;

GRANT USAGE ON SCHEMA patient, visit TO rosela_readonly;
GRANT SELECT ON ALL TABLES IN SCHEMA patient, visit TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA patient, visit GRANT SELECT ON TABLES TO rosela_readonly;

GRANT rosela_patient, rosela_visit TO rosela_runtime;

-- Row level security ---------------------------------------------------------

ALTER TABLE core.practice_schedule ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON core.practice_schedule
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE patient.patient ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON patient.patient
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE patient.mrn_sequence ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON patient.mrn_sequence
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE visit.visit ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON visit.visit
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE visit.queue_counter ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON visit.queue_counter
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
