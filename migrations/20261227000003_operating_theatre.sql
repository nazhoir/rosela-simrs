-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: the operating theatre (kamar operasi). Operations are booked
-- for a patient's open visit (usually an inpatient stay) in a theatre at a
-- time, with the surgeon, the anaesthetist and the planned procedure. The
-- WHO Surgical Safety Checklist is recorded in its three phases: sign in
-- before anaesthesia, time out before the incision, sign out before the
-- patient leaves the theatre. The operation starts only after sign in and
-- time out, and is completed with its report and sign out. A report is
-- never changed afterwards.

CREATE SCHEMA IF NOT EXISTS surgery;

CREATE TABLE surgery.theatre (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE surgery.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, year)
);

CREATE TABLE surgery.booking (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    -- OK-2026-000001.
    number            text NOT NULL,
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    patient_id        uuid NOT NULL REFERENCES patient.patient (id),
    theatre_id        uuid NOT NULL REFERENCES surgery.theatre (id),
    scheduled_at      timestamptz NOT NULL,
    expected_minutes  integer NOT NULL CHECK (expected_minutes BETWEEN 10 AND 1440),
    urgency           text NOT NULL CHECK (urgency IN ('elective', 'urgent', 'emergency')),
    planned_procedure text NOT NULL,
    diagnosis         text NOT NULL,
    surgeon_id        uuid NOT NULL REFERENCES core.employee (id),
    anaesthetist_id   uuid REFERENCES core.employee (id),
    anaesthesia       text NOT NULL CHECK (anaesthesia IN ('general', 'regional', 'local', 'sedation')),
    -- ASA physical status 1 to 6, from the pre-anaesthesia assessment.
    asa_class         smallint CHECK (asa_class BETWEEN 1 AND 6),
    asa_emergency     boolean NOT NULL DEFAULT false,
    -- The fee charged once the operation is completed.
    tariff_id         uuid REFERENCES core.tariff (id),
    note              text,
    status            text NOT NULL DEFAULT 'scheduled'
        CHECK (status IN ('scheduled', 'in_progress', 'completed', 'cancelled')),
    started_at        timestamptz,
    ended_at          timestamptz,
    cancelled_reason  text,
    created_by        uuid NOT NULL REFERENCES iam.user_account (id),
    created_at        timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((status = 'cancelled') = (cancelled_reason IS NOT NULL)),
    CHECK (status NOT IN ('in_progress', 'completed') OR started_at IS NOT NULL),
    CHECK (status <> 'completed' OR ended_at IS NOT NULL)
);
CREATE INDEX booking_day ON surgery.booking (facility_id, scheduled_at);
CREATE INDEX booking_visit ON surgery.booking (visit_id);

-- One entry per phase; answers maps each checklist item to yes or not
-- applicable.
CREATE TABLE surgery.checklist (
    booking_id  uuid NOT NULL REFERENCES surgery.booking (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    phase       text NOT NULL CHECK (phase IN ('sign_in', 'time_out', 'sign_out')),
    answers     jsonb NOT NULL,
    note        text,
    recorded_by uuid NOT NULL REFERENCES iam.user_account (id),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (booking_id, phase)
);

CREATE TABLE surgery.report (
    booking_id             uuid PRIMARY KEY REFERENCES surgery.booking (id),
    facility_id            uuid NOT NULL REFERENCES core.facility (id),
    preoperative_diagnosis text NOT NULL,
    postoperative_diagnosis text NOT NULL,
    procedure_performed    text NOT NULL,
    findings               text,
    complications          text,
    blood_loss_ml          integer CHECK (blood_loss_ml BETWEEN 0 AND 50000),
    specimen               text,
    implant                text,
    written_by             uuid NOT NULL REFERENCES iam.user_account (id),
    author_name            text NOT NULL,
    written_at             timestamptz NOT NULL DEFAULT now()
);

-- The operation fee on the invoice.
ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_kind_check;
ALTER TABLE billing.invoice_line ADD CONSTRAINT invoice_line_kind_check
    CHECK (kind IN ('registration', 'consultation', 'procedure', 'drug', 'laboratory', 'radiology',
                    'room', 'doctor_visit', 'surgery'));

INSERT INTO iam.permission (code, description) VALUES
    ('surgery.theatre.manage', 'Set up operating theatres'),
    ('surgery.booking.manage', 'Book, start and cancel operations'),
    ('surgery.checklist.record', 'Record the surgical safety checklist'),
    ('surgery.report.write', 'Write operation reports');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000019', 'theatre_nurse', 'Perawat kamar operasi', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'surgery.theatre.manage'), ('system_admin', 'surgery.booking.manage'),
    ('system_admin', 'surgery.checklist.record'), ('system_admin', 'surgery.report.write'),
    ('facility_admin', 'surgery.theatre.manage'), ('facility_admin', 'surgery.booking.manage'),
    ('facility_admin', 'surgery.checklist.record'), ('facility_admin', 'surgery.report.write'),
    ('doctor', 'surgery.booking.manage'), ('doctor', 'surgery.checklist.record'),
    ('doctor', 'surgery.report.write'),
    ('nurse', 'surgery.checklist.record'),
    ('theatre_nurse', 'surgery.booking.manage'), ('theatre_nurse', 'surgery.checklist.record'),
    ('theatre_nurse', 'core.facility.read'), ('theatre_nurse', 'core.unit.read'),
    ('theatre_nurse', 'core.employee.read'), ('theatre_nurse', 'core.tariff.read'),
    ('theatre_nurse', 'patient.patient.read'),
    ('theatre_nurse', 'visit.visit.read'), ('theatre_nurse', 'emr.record.read'),
    ('theatre_nurse', 'emr.vital.record'), ('theatre_nurse', 'emr.note.write')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_surgery') THEN
        CREATE ROLE rosela_surgery NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA surgery TO rosela_surgery, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA surgery TO rosela_surgery;
ALTER DEFAULT PRIVILEGES IN SCHEMA surgery GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_surgery;
GRANT SELECT ON ALL TABLES IN SCHEMA surgery TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA surgery GRANT SELECT ON TABLES TO rosela_readonly;
-- Checklist entries and reports are never changed.
REVOKE UPDATE ON surgery.checklist, surgery.report FROM rosela_surgery;
GRANT USAGE ON SCHEMA visit, patient TO rosela_surgery;
GRANT SELECT ON visit.visit, patient.patient TO rosela_surgery;
GRANT rosela_surgery TO rosela_runtime;
GRANT USAGE ON SCHEMA surgery TO rosela_billing;
GRANT SELECT ON surgery.booking TO rosela_billing;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['surgery.theatre', 'surgery.document_counter', 'surgery.booking',
                             'surgery.checklist', 'surgery.report'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
