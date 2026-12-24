-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: BPJS Kesehatan VClaim. Visits can be paid by BPJS (JKN). The
-- registration desk checks the participant, picks the referral, and
-- issues the SEP (Surat Eligibilitas Peserta) for the visit; a doctor
-- issues a control letter (surat kontrol) for the next visit. Settings
-- are per facility; the secret and the user key are encrypted with the
-- installation's data key. Units and doctors are mapped to their BPJS
-- codes (kode poli, kode DPJP).

ALTER TABLE visit.visit DROP CONSTRAINT visit_payer_check;
ALTER TABLE visit.visit ADD CONSTRAINT visit_payer_check CHECK (payer IN ('self_pay', 'bpjs'));

CREATE TABLE integration.bpjs_setting (
    facility_id uuid PRIMARY KEY REFERENCES core.facility (id),
    enabled     boolean NOT NULL DEFAULT false,
    environment text NOT NULL CHECK (environment IN ('development', 'production')),
    -- VClaim base URL, for example the development or production gateway.
    vclaim_url  text NOT NULL,
    cons_id     text NOT NULL,
    -- AES-GCM with the facility id as associated data; never returned.
    secret      bytea NOT NULL,
    user_key    bytea NOT NULL,
    -- The facility's BPJS code (kode PPK).
    ppk_code    text NOT NULL,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id)
);

-- BPJS polyclinic code of a unit (INT, ANA, IGD, ...).
CREATE TABLE integration.bpjs_poli (
    unit_id     uuid PRIMARY KEY REFERENCES core.unit (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    poli_code   text NOT NULL CHECK (poli_code ~ '^[A-Z0-9]{2,10}$')
);

-- BPJS doctor code (kode DPJP) of a doctor.
CREATE TABLE integration.bpjs_doctor (
    employee_id uuid PRIMARY KEY REFERENCES core.employee (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    dpjp_code   text NOT NULL CHECK (dpjp_code ~ '^[0-9]{1,12}$')
);

CREATE TABLE integration.bpjs_sep (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    visit_id         uuid NOT NULL REFERENCES visit.visit (id),
    number           text NOT NULL,
    card_number      text NOT NULL CHECK (card_number ~ '^[0-9]{13}$'),
    sep_date         date NOT NULL,
    service          text NOT NULL CHECK (service IN ('outpatient', 'emergency')),
    -- How the patient is entitled to this visit: a referral from primary
    -- care or another hospital, a control letter, or an emergency.
    basis            text NOT NULL CHECK (basis IN ('primary_referral', 'hospital_referral', 'control', 'emergency')),
    referral_number  text,
    referral_date    date,
    referral_ppk     text,
    control_number   text,
    poli_code        text NOT NULL,
    dpjp_code        text NOT NULL,
    diagnosis_code   text NOT NULL,
    class_entitled   text,
    participant_name text NOT NULL,
    participant_kind text,
    created_by       uuid NOT NULL REFERENCES iam.user_account (id),
    created_at       timestamptz NOT NULL DEFAULT now(),
    deleted_at       timestamptz,
    deleted_by       uuid REFERENCES iam.user_account (id),
    delete_reason    text,
    CHECK ((deleted_at IS NULL) = (deleted_by IS NULL)),
    CHECK (basis NOT IN ('primary_referral', 'hospital_referral') OR referral_number IS NOT NULL),
    CHECK (basis <> 'control' OR control_number IS NOT NULL)
);
CREATE UNIQUE INDEX bpjs_sep_active ON integration.bpjs_sep (visit_id) WHERE deleted_at IS NULL;
CREATE UNIQUE INDEX bpjs_sep_number ON integration.bpjs_sep (facility_id, number);
CREATE INDEX bpjs_sep_day ON integration.bpjs_sep (facility_id, sep_date);

CREATE TABLE integration.bpjs_control_letter (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    visit_id      uuid NOT NULL REFERENCES visit.visit (id),
    sep_number    text NOT NULL,
    number        text NOT NULL,
    planned_date  date NOT NULL,
    unit_id       uuid NOT NULL REFERENCES core.unit (id),
    employee_id   uuid NOT NULL REFERENCES core.employee (id),
    poli_code     text NOT NULL,
    dpjp_code     text NOT NULL,
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);

-- A BPJS visit is settled by the guarantee, not by the patient.
ALTER TABLE billing.payment DROP CONSTRAINT payment_method_check;
ALTER TABLE billing.payment ADD CONSTRAINT payment_method_check
    CHECK (method IN ('cash', 'edc', 'bpjs'));

INSERT INTO iam.permission (code, description) VALUES
    ('integration.bpjs.manage', 'Change BPJS settings and code mappings'),
    ('bpjs.participant.read', 'Check BPJS participants and referrals'),
    ('bpjs.sep.manage', 'Issue and delete SEP'),
    ('bpjs.control.create', 'Issue BPJS control letters');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'integration.bpjs.manage'), ('system_admin', 'bpjs.participant.read'),
    ('system_admin', 'bpjs.sep.manage'), ('system_admin', 'bpjs.control.create'),
    ('facility_admin', 'integration.bpjs.manage'),
    ('registration_officer', 'bpjs.participant.read'), ('registration_officer', 'bpjs.sep.manage'),
    ('registration_officer', 'bpjs.control.create'),
    ('nurse', 'bpjs.participant.read'),
    ('doctor', 'bpjs.participant.read'), ('doctor', 'bpjs.control.create'),
    ('cashier', 'bpjs.participant.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

GRANT SELECT ON integration.bpjs_sep TO rosela_billing;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'integration.bpjs_setting', 'integration.bpjs_poli', 'integration.bpjs_doctor',
        'integration.bpjs_sep', 'integration.bpjs_control_letter'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
