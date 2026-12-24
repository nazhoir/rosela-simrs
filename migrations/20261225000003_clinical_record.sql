-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 1: the outpatient examination. CPPT/SOAP notes, ICD-10 diagnoses,
-- ICD-9-CM procedures, allergies, the drug list and e-prescriptions.
--
-- Permenkes 24/2022: diagnoses and procedures are coded (article 18); a
-- correction keeps the earlier text and its time (article 30); nothing is
-- deleted (article 39). Removing a diagnosis or a procedure marks it
-- removed, with who, when and why.

-- ICD-9-CM volume 3 (procedures), imported like ICD-10.
CREATE TABLE terminology.icd9cm (
    version text NOT NULL,
    code    text NOT NULL,
    display text NOT NULL,
    PRIMARY KEY (version, code)
);
CREATE INDEX icd9cm_display_trgm ON terminology.icd9cm USING gin (display gin_trgm_ops);
CREATE INDEX icd9cm_code ON terminology.icd9cm (code text_pattern_ops);
GRANT SELECT, INSERT, UPDATE, DELETE ON terminology.icd9cm TO rosela_terminology;
GRANT SELECT ON terminology.icd9cm TO rosela_readonly;

-- Allergies belong to the patient, not to one visit.
CREATE TABLE emr.allergy (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    patient_id   uuid NOT NULL REFERENCES patient.patient (id),
    substance    text NOT NULL,
    reaction     text,
    severity     text CHECK (severity IN ('mild', 'moderate', 'severe')),
    recorded_at  timestamptz NOT NULL DEFAULT now(),
    recorded_by  uuid NOT NULL REFERENCES iam.user_account (id),
    -- Set when the allergy turns out to be wrong; it stays in the record.
    removed_at   timestamptz,
    removed_by   uuid REFERENCES iam.user_account (id),
    removed_reason text
);
CREATE INDEX allergy_patient ON emr.allergy (patient_id);

-- Integrated progress notes (CPPT) in SOAP form. A draft belongs to its
-- author and can change; a signed note does not. A correction is a new
-- signed note that replaces the earlier one, with a reason.
CREATE TABLE emr.progress_note (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    patient_id        uuid NOT NULL REFERENCES patient.patient (id),
    author_id         uuid NOT NULL REFERENCES iam.user_account (id),
    author_name       text NOT NULL,
    -- doctor, nurse and so on: the author's practitioner kind, if any.
    author_profession text,
    subjective        text,
    objective         text,
    assessment        text,
    plan              text,
    status            text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'signed')),
    created_at        timestamptz NOT NULL DEFAULT now(),
    updated_at        timestamptz NOT NULL DEFAULT now(),
    signed_at         timestamptz,
    replaces          uuid REFERENCES emr.progress_note (id),
    replaced_by       uuid REFERENCES emr.progress_note (id),
    correction_reason text,
    CHECK ((status = 'signed') = (signed_at IS NOT NULL))
);
CREATE INDEX progress_note_visit ON emr.progress_note (visit_id, created_at);
-- One draft per author per visit.
CREATE UNIQUE INDEX progress_note_one_draft ON emr.progress_note (visit_id, author_id)
    WHERE status = 'draft';

CREATE TABLE emr.diagnosis (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    visit_id       uuid NOT NULL REFERENCES visit.visit (id),
    patient_id     uuid NOT NULL REFERENCES patient.patient (id),
    code_system    text NOT NULL DEFAULT 'icd10' CHECK (code_system = 'icd10'),
    code_version   text NOT NULL,
    code           text NOT NULL,
    -- The text at the time of coding, so a later import cannot change it.
    display        text NOT NULL,
    kind           text NOT NULL CHECK (kind IN ('primary', 'secondary')),
    -- A new case or a control visit for a known one.
    case_status    text NOT NULL DEFAULT 'new' CHECK (case_status IN ('new', 'old')),
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text
);
CREATE INDEX diagnosis_visit ON emr.diagnosis (visit_id);
CREATE INDEX diagnosis_patient ON emr.diagnosis (patient_id, recorded_at DESC);
CREATE UNIQUE INDEX diagnosis_one_primary ON emr.diagnosis (visit_id)
    WHERE kind = 'primary' AND removed_at IS NULL;

CREATE TABLE emr.procedure (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    visit_id       uuid NOT NULL REFERENCES visit.visit (id),
    patient_id     uuid NOT NULL REFERENCES patient.patient (id),
    code_version   text NOT NULL,
    code           text NOT NULL,
    display        text NOT NULL,
    -- The tariff the cashier charges for it, if any.
    tariff_id      uuid REFERENCES core.tariff (id),
    quantity       integer NOT NULL DEFAULT 1 CHECK (quantity BETWEEN 1 AND 100),
    note           text,
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text
);
CREATE INDEX procedure_visit ON emr.procedure (visit_id);

-- Drugs the facility prescribes and sells. Stock comes in phase 2.
CREATE SCHEMA IF NOT EXISTS pharmacy;

CREATE TABLE pharmacy.drug (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    code         text NOT NULL,
    name         text NOT NULL,
    generic_name text,
    form         text NOT NULL CHECK (form IN ('tablet', 'capsule', 'syrup', 'suspension', 'injection', 'infusion', 'cream', 'ointment', 'drops', 'inhaler', 'suppository', 'powder', 'other')),
    strength     text,
    -- What is counted out: tablet, botol, tube, ampul.
    unit         text NOT NULL,
    price        numeric(18, 2) NOT NULL CHECK (price >= 0),
    -- Kamus Farmasi dan Alat Kesehatan code for SATUSEHAT, when known.
    kfa_code     text,
    is_active    boolean NOT NULL DEFAULT true,
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);
CREATE INDEX drug_name_trgm ON pharmacy.drug USING gin (name gin_trgm_ops);

-- One prescription per visit in phase 1. A draft changes with the
-- examination; signing the examination sends it to the pharmacy.
CREATE TABLE emr.prescription (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    visit_id       uuid NOT NULL REFERENCES visit.visit (id),
    patient_id     uuid NOT NULL REFERENCES patient.patient (id),
    prescriber_id  uuid NOT NULL REFERENCES iam.user_account (id),
    status         text NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'submitted', 'reviewed', 'dispensed', 'cancelled')),
    note           text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    submitted_at   timestamptz,
    UNIQUE (visit_id)
);

CREATE TABLE emr.prescription_item (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    prescription_id uuid NOT NULL REFERENCES emr.prescription (id),
    position        smallint NOT NULL,
    drug_id         uuid NOT NULL REFERENCES pharmacy.drug (id),
    -- The drug's name and unit price when prescribed.
    drug_name       text NOT NULL,
    dose            text NOT NULL,
    -- "3 x 1", "1 x 1 pagi"
    frequency       text NOT NULL,
    route           text NOT NULL CHECK (route IN ('oral', 'topical', 'inhalation', 'ophthalmic', 'otic', 'nasal', 'rectal', 'vaginal', 'injection', 'other')),
    quantity        numeric(10, 2) NOT NULL CHECK (quantity > 0),
    instructions    text,
    -- Set when the draft is edited: items are replaced, never deleted.
    removed_at      timestamptz
);
CREATE UNIQUE INDEX prescription_item_position ON emr.prescription_item (prescription_id, position)
    WHERE removed_at IS NULL;

-- Permissions -----------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('emr.note.write', 'Write and sign progress notes (CPPT)'),
    ('emr.diagnosis.write', 'Code diagnoses and procedures'),
    ('emr.prescription.write', 'Write prescriptions'),
    ('emr.allergy.write', 'Record allergies'),
    ('pharmacy.drug.read', 'View the drug list'),
    ('pharmacy.drug.manage', 'Change the drug list and prices');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'emr.note.write'), ('system_admin', 'emr.diagnosis.write'),
    ('system_admin', 'emr.prescription.write'), ('system_admin', 'emr.allergy.write'),
    ('system_admin', 'pharmacy.drug.read'), ('system_admin', 'pharmacy.drug.manage'),
    ('facility_admin', 'pharmacy.drug.read'), ('facility_admin', 'pharmacy.drug.manage'),
    ('nurse', 'emr.note.write'), ('nurse', 'emr.allergy.write'),
    ('doctor', 'emr.note.write'), ('doctor', 'emr.diagnosis.write'),
    ('doctor', 'emr.prescription.write'), ('doctor', 'emr.allergy.write'),
    ('doctor', 'pharmacy.drug.read'), ('doctor', 'core.tariff.read'),
    ('pharmacist', 'pharmacy.drug.read'), ('pharmacist', 'pharmacy.drug.manage'),
    ('pharmacist', 'emr.record.read'),
    ('cashier', 'pharmacy.drug.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

-- Database roles ----------------------------------------------------------------

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_pharmacy') THEN
        CREATE ROLE rosela_pharmacy NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT SELECT, INSERT, UPDATE ON emr.allergy, emr.progress_note, emr.diagnosis, emr.procedure,
    emr.prescription, emr.prescription_item TO rosela_emr;
GRANT SELECT ON emr.allergy, emr.progress_note, emr.diagnosis, emr.procedure,
    emr.prescription, emr.prescription_item TO rosela_readonly;

GRANT USAGE ON SCHEMA pharmacy TO rosela_pharmacy, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA pharmacy TO rosela_pharmacy;
ALTER DEFAULT PRIVILEGES IN SCHEMA pharmacy GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_pharmacy;
GRANT SELECT ON ALL TABLES IN SCHEMA pharmacy TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA pharmacy GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_pharmacy TO rosela_runtime;

-- Row level security ------------------------------------------------------------

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'emr.allergy', 'emr.progress_note', 'emr.diagnosis', 'emr.procedure',
        'emr.prescription', 'emr.prescription_item', 'pharmacy.drug'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
