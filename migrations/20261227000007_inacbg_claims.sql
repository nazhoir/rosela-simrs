-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: INA-CBG claims. BPJS inpatients get their own SEP, issued on
-- the admission's order letter (SPRI) and referred from the SEP of the
-- emergency or outpatient visit they came from. The casemix coder then
-- prepares one claim per SEP visit from the record (diagnoses, procedures,
-- charges grouped into the E-Klaim tariff categories), groups it with the
-- hospital's own E-Klaim (INA-CBG grouper), finalises it and sends it to
-- BPJS Kesehatan through E-Klaim. The E-Klaim encryption key is sealed with
-- the installation's data key.

ALTER TABLE integration.bpjs_sep DROP CONSTRAINT bpjs_sep_service_check;
ALTER TABLE integration.bpjs_sep ADD CONSTRAINT bpjs_sep_service_check
    CHECK (service IN ('outpatient', 'emergency', 'inpatient'));
ALTER TABLE integration.bpjs_sep DROP CONSTRAINT bpjs_sep_basis_check;
ALTER TABLE integration.bpjs_sep ADD CONSTRAINT bpjs_sep_basis_check
    CHECK (basis IN ('primary_referral', 'hospital_referral', 'control', 'emergency', 'admission'));
-- An admission SEP keeps the earlier SEP as its referral and the order
-- letter (SPRI) as its control number.
ALTER TABLE integration.bpjs_sep ADD CONSTRAINT bpjs_sep_admission_check
    CHECK (basis <> 'admission' OR (referral_number IS NOT NULL AND control_number IS NOT NULL));

CREATE SCHEMA claim;

CREATE TABLE claim.eklaim_setting (
    facility_id    uuid PRIMARY KEY REFERENCES core.facility (id),
    enabled        boolean NOT NULL DEFAULT false,
    url            text NOT NULL,
    -- AES-GCM with the facility id as associated data; never returned.
    encryption_key bytea NOT NULL,
    -- NIK of the coder E-Klaim records as having coded the claims.
    coder_nik      text NOT NULL CHECK (coder_nik ~ '^[0-9]{16}$'),
    -- Tariff code of the hospital (kode tarif INA-CBG), for example CS.
    tariff_code    text NOT NULL CHECK (tariff_code ~ '^[A-Z]{2}$'),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    updated_by     uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE claim.claim (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    visit_id         uuid NOT NULL UNIQUE REFERENCES visit.visit (id),
    patient_id       uuid NOT NULL REFERENCES patient.patient (id),
    sep_number       text NOT NULL,
    card_number      text NOT NULL CHECK (card_number ~ '^[0-9]{13}$'),
    care_kind        text NOT NULL CHECK (care_kind IN ('inpatient', 'outpatient')),
    -- draft: data prepared or changed; grouped: E-Klaim gave a CBG;
    -- final: the coder confirmed it; sent: E-Klaim sent it to BPJS.
    status           text NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'grouped', 'final', 'sent')),
    -- Whether E-Klaim already holds this claim (new_claim was called).
    registered       boolean NOT NULL DEFAULT false,
    admitted_on      date NOT NULL,
    discharged_on    date NOT NULL CHECK (discharged_on >= admitted_on),
    -- 1 kelas 1, 2 kelas 2, 3 kelas 3.
    care_class       smallint NOT NULL CHECK (care_class BETWEEN 1 AND 3),
    -- Cara pulang: 1 atas persetujuan dokter, 2 dirujuk, 3 atas permintaan
    -- sendiri, 4 meninggal, 5 lain-lain.
    discharge_status smallint NOT NULL CHECK (discharge_status BETWEEN 1 AND 5),
    dpjp_name        text NOT NULL,
    -- ICD-10 codes, primary first, and ICD-9-CM codes, as E-Klaim takes
    -- them: joined with '#'.
    diagnoses        text NOT NULL,
    procedures       text NOT NULL DEFAULT '',
    -- The hospital's charges per E-Klaim tariff category.
    tariffs          jsonb NOT NULL,
    total            numeric(18, 2) NOT NULL CHECK (total >= 0),
    cbg_code         text,
    cbg_description  text,
    cbg_tariff       numeric(18, 2),
    grouped_at       timestamptz,
    final_at         timestamptz,
    final_by         uuid REFERENCES iam.user_account (id),
    sent_at          timestamptz,
    sent_by          uuid REFERENCES iam.user_account (id),
    created_by       uuid NOT NULL REFERENCES iam.user_account (id),
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (status = 'draft' OR (cbg_code IS NOT NULL AND cbg_tariff IS NOT NULL)),
    CHECK (status NOT IN ('final', 'sent') OR final_at IS NOT NULL),
    CHECK (status <> 'sent' OR sent_at IS NOT NULL)
);
CREATE INDEX claim_status ON claim.claim (facility_id, status, discharged_on);
CREATE UNIQUE INDEX claim_sep ON claim.claim (facility_id, sep_number);

INSERT INTO iam.permission (code, description) VALUES
    ('claim.claim.read', 'See INA-CBG claims'),
    ('claim.claim.code', 'Prepare and group INA-CBG claims'),
    ('claim.claim.submit', 'Finalise INA-CBG claims and send them to BPJS'),
    ('claim.setting.manage', 'Set up the connection to E-Klaim');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000022', 'casemix_coder', 'Koder casemix', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'claim.claim.read'), ('system_admin', 'claim.claim.code'),
    ('system_admin', 'claim.claim.submit'), ('system_admin', 'claim.setting.manage'),
    ('facility_admin', 'claim.claim.read'), ('facility_admin', 'claim.claim.code'),
    ('facility_admin', 'claim.claim.submit'), ('facility_admin', 'claim.setting.manage'),
    ('casemix_coder', 'claim.claim.read'), ('casemix_coder', 'claim.claim.code'),
    ('casemix_coder', 'claim.claim.submit'),
    ('casemix_coder', 'core.facility.read'), ('casemix_coder', 'core.unit.read'),
    ('casemix_coder', 'patient.patient.read'), ('casemix_coder', 'visit.visit.read'),
    ('casemix_coder', 'emr.record.read'), ('casemix_coder', 'billing.invoice.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_claim') THEN
        CREATE ROLE rosela_claim NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA claim TO rosela_claim, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA claim TO rosela_claim;
ALTER DEFAULT PRIVILEGES IN SCHEMA claim GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_claim;
GRANT SELECT ON ALL TABLES IN SCHEMA claim TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA claim GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_claim TO rosela_runtime;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['claim.eklaim_setting', 'claim.claim'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
