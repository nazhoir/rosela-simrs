-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: inpatient care. Wards are units of kind 'inpatient'; each ward
-- has rooms of one care class and the rooms have beds. An admission is a
-- visit to a ward, open while the patient stays and finished at discharge,
-- so the medical record, orders, billing and SATUSEHAT work as for any
-- visit. Every bed the patient lies in is a stay; moving to another bed
-- ends one stay and starts the next, and the stays give the days charged
-- per care class.

CREATE SCHEMA IF NOT EXISTS inpatient;

CREATE TABLE inpatient.room (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    unit_id     uuid NOT NULL REFERENCES core.unit (id),
    code        text NOT NULL,
    name        text NOT NULL,
    care_class  text NOT NULL CHECK (care_class IN (
        'vvip', 'vip', 'class_1', 'class_2', 'class_3', 'icu', 'iccu', 'nicu', 'picu', 'hcu',
        'isolation')),
    -- Rooms for one sex only, or mixed.
    sex         text NOT NULL DEFAULT 'mixed' CHECK (sex IN ('male', 'female', 'mixed')),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);
CREATE INDEX room_unit ON inpatient.room (unit_id);

CREATE TABLE inpatient.bed (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    room_id     uuid NOT NULL REFERENCES inpatient.room (id),
    code        text NOT NULL,
    status      text NOT NULL DEFAULT 'available'
        CHECK (status IN ('available', 'occupied', 'cleaning', 'maintenance')),
    status_at   timestamptz NOT NULL DEFAULT now(),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (room_id, code)
);

-- The daily tariff of each care class, chosen from the facility's tariffs.
CREATE TABLE inpatient.class_tariff (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    care_class  text NOT NULL,
    tariff_id   uuid NOT NULL REFERENCES core.tariff (id),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (facility_id, care_class)
);

CREATE TABLE inpatient.admission (
    visit_id           uuid PRIMARY KEY REFERENCES visit.visit (id),
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    patient_id         uuid NOT NULL REFERENCES patient.patient (id),
    admitted_at        timestamptz NOT NULL DEFAULT now(),
    origin             text NOT NULL CHECK (origin IN ('emergency', 'outpatient', 'direct')),
    -- The emergency or outpatient visit the patient came from.
    origin_visit_id    uuid UNIQUE REFERENCES visit.visit (id),
    -- Dokter penanggung jawab pelayanan (DPJP).
    attending_id       uuid NOT NULL REFERENCES core.employee (id),
    care_class         text NOT NULL,
    -- The class a BPJS participant is entitled to (hak kelas).
    entitled_class     text CHECK (entitled_class IN ('class_1', 'class_2', 'class_3')),
    admission_diagnosis text NOT NULL,
    admission_note     text,
    admitted_by        uuid NOT NULL REFERENCES iam.user_account (id),
    discharged_at      timestamptz,
    -- Cara keluar.
    discharge_kind     text CHECK (discharge_kind IN (
        'on_advice', 'against_advice', 'referred', 'absconded', 'died')),
    -- Keadaan keluar.
    discharge_condition text CHECK (discharge_condition IN (
        'recovered', 'improved', 'not_improved', 'died')),
    time_of_death      timestamptz,
    referred_to        text,
    discharge_reason   text,
    -- Ringkasan pulang (resume medis).
    hospital_course    text,
    discharge_instructions text,
    follow_up          text,
    discharged_by      uuid REFERENCES iam.user_account (id),
    CHECK ((discharged_at IS NULL) = (discharge_kind IS NULL)),
    CHECK ((discharged_at IS NULL) = (discharge_condition IS NULL)),
    CHECK (discharge_kind IS DISTINCT FROM 'died' OR time_of_death IS NOT NULL),
    CHECK (discharge_kind IS DISTINCT FROM 'referred' OR referred_to IS NOT NULL)
);
-- One stay at a time per patient.
CREATE UNIQUE INDEX admission_open_once ON inpatient.admission (patient_id)
    WHERE discharged_at IS NULL;
CREATE INDEX admission_open ON inpatient.admission (facility_id, admitted_at)
    WHERE discharged_at IS NULL;
CREATE INDEX admission_discharged ON inpatient.admission (facility_id, discharged_at)
    WHERE discharged_at IS NOT NULL;

CREATE TABLE inpatient.bed_stay (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    visit_id    uuid NOT NULL REFERENCES inpatient.admission (visit_id),
    bed_id      uuid NOT NULL REFERENCES inpatient.bed (id),
    care_class  text NOT NULL,
    started_at  timestamptz NOT NULL DEFAULT now(),
    ended_at    timestamptz,
    -- Why the patient moved into this bed (empty for the first one).
    reason      text,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK (ended_at IS NULL OR ended_at >= started_at)
);
CREATE UNIQUE INDEX bed_stay_open_per_visit ON inpatient.bed_stay (visit_id) WHERE ended_at IS NULL;
CREATE UNIQUE INDEX bed_stay_open_per_bed ON inpatient.bed_stay (bed_id) WHERE ended_at IS NULL;
CREATE INDEX bed_stay_visit ON inpatient.bed_stay (visit_id, started_at);

-- An inpatient visit has several prescriptions over its stay, written one
-- at a time: at most one draft per visit.
ALTER TABLE emr.prescription DROP CONSTRAINT prescription_visit_id_key;
CREATE UNIQUE INDEX prescription_one_draft ON emr.prescription (visit_id) WHERE status = 'draft';
CREATE INDEX prescription_visit ON emr.prescription (visit_id, created_at);

-- Room days and doctors' daily visits (visite) on the invoice.
ALTER TABLE billing.invoice_line DROP CONSTRAINT invoice_line_kind_check;
ALTER TABLE billing.invoice_line ADD CONSTRAINT invoice_line_kind_check
    CHECK (kind IN ('registration', 'consultation', 'procedure', 'drug', 'laboratory', 'radiology',
                    'room', 'doctor_visit'));

INSERT INTO iam.permission (code, description) VALUES
    ('inpatient.ward.manage', 'Set up rooms, beds and class tariffs of the wards'),
    ('inpatient.admission.manage', 'Admit patients, move them between beds and change bed status'),
    ('inpatient.discharge.record', 'Discharge inpatients with their discharge summary');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'inpatient.ward.manage'), ('system_admin', 'inpatient.admission.manage'),
    ('system_admin', 'inpatient.discharge.record'),
    ('facility_admin', 'inpatient.ward.manage'), ('facility_admin', 'inpatient.admission.manage'),
    ('facility_admin', 'inpatient.discharge.record'),
    ('registration_officer', 'inpatient.admission.manage'),
    ('registration_officer', 'core.employee.read'),
    ('nurse', 'inpatient.admission.manage'),
    ('doctor', 'inpatient.admission.manage'), ('doctor', 'inpatient.discharge.record')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_inpatient') THEN
        CREATE ROLE rosela_inpatient NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA inpatient TO rosela_inpatient, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA inpatient TO rosela_inpatient;
ALTER DEFAULT PRIVILEGES IN SCHEMA inpatient GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_inpatient;
GRANT SELECT ON ALL TABLES IN SCHEMA inpatient TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA inpatient GRANT SELECT ON TABLES TO rosela_readonly;
-- Class tariffs are replaced, never deleted; the stay history only grows.
GRANT DELETE ON inpatient.class_tariff TO rosela_inpatient;
GRANT USAGE ON SCHEMA visit, patient TO rosela_inpatient;
GRANT SELECT ON visit.visit, patient.patient TO rosela_inpatient;
GRANT rosela_inpatient TO rosela_runtime;

GRANT USAGE ON SCHEMA inpatient TO rosela_billing, rosela_integration;
GRANT SELECT ON ALL TABLES IN SCHEMA inpatient TO rosela_billing, rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['inpatient.room', 'inpatient.bed', 'inpatient.class_tariff',
                             'inpatient.admission', 'inpatient.bed_stay'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
