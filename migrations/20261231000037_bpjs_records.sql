-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The medical record that goes with a BPJS claim (e-RM of Smart Klaim), and
-- the SNOMED CT terms for the codes of diagnoses and procedures.

ALTER TABLE integration.bpjs_service DROP CONSTRAINT bpjs_service_service_check;
ALTER TABLE integration.bpjs_service ADD CONSTRAINT bpjs_service_service_check
    CHECK (service IN ('icare', 'pcare', 'primary_queue', 'pharmacy', 'medical_record'));

CREATE TABLE integration.snomed_code (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('diagnosis', 'procedure')),
    -- ICD-10 or ICD-9-CM.
    code        text NOT NULL,
    snomed_code text NOT NULL CHECK (snomed_code ~ '^[0-9]{6,18}$'),
    snomed_name text NOT NULL,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, kind, code)
);

-- What BPJS said of the record of a visit, the last time it was sent.
CREATE TABLE integration.bpjs_record (
    sep_id      uuid PRIMARY KEY REFERENCES integration.bpjs_sep (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    state       text NOT NULL CHECK (state IN ('sent', 'refused')),
    message     text,
    sent_at     timestamptz NOT NULL DEFAULT now(),
    sent_by     uuid NOT NULL REFERENCES iam.user_account (id)
);

GRANT SELECT ON integration.snomed_code, integration.bpjs_record TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.snomed_code', 'integration.bpjs_record'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
