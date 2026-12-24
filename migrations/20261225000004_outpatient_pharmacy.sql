-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The outpatient pharmacy: the pharmacist reviews a prescription (telaah
-- resep: administrative, pharmaceutical and clinical checks, as the
-- pharmaceutical care standards ask), then dispenses and hands it over with
-- drug information. What was handed over, and at which price, is what the
-- cashier charges.

CREATE TABLE pharmacy.review (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    prescription_id uuid NOT NULL UNIQUE REFERENCES emr.prescription (id),
    -- Patient, prescriber, date and signature are complete.
    administrative  boolean NOT NULL,
    -- Dosage form, strength, stability and compatibility fit.
    pharmaceutical  boolean NOT NULL,
    -- Dose, duplication, interactions, allergies and contraindications.
    clinical        boolean NOT NULL,
    note            text,
    reviewed_by     uuid NOT NULL REFERENCES iam.user_account (id),
    reviewed_at     timestamptz NOT NULL DEFAULT now(),
    -- A review is only stored once every check passed.
    CHECK (administrative AND pharmaceutical AND clinical)
);

CREATE TABLE pharmacy.dispense (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    prescription_id   uuid NOT NULL UNIQUE REFERENCES emr.prescription (id),
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    dispensed_by      uuid NOT NULL REFERENCES iam.user_account (id),
    dispensed_at      timestamptz NOT NULL DEFAULT now(),
    -- Who took the drugs, as they said it.
    received_by       text NOT NULL,
    receiver_relation text NOT NULL CHECK (receiver_relation IN ('patient', 'family', 'other')),
    -- Drug information (PIO) was given at handover.
    counselled        boolean NOT NULL,
    note              text
);
CREATE INDEX dispense_visit ON pharmacy.dispense (visit_id);

CREATE TABLE pharmacy.dispense_item (
    id                   uuid PRIMARY KEY,
    facility_id          uuid NOT NULL REFERENCES core.facility (id),
    dispense_id          uuid NOT NULL REFERENCES pharmacy.dispense (id),
    prescription_item_id uuid NOT NULL UNIQUE REFERENCES emr.prescription_item (id),
    drug_id              uuid NOT NULL REFERENCES pharmacy.drug (id),
    drug_name            text NOT NULL,
    unit                 text NOT NULL,
    quantity             numeric(10, 2) NOT NULL CHECK (quantity >= 0),
    -- The drug's price when it was handed over.
    unit_price           numeric(18, 2) NOT NULL CHECK (unit_price >= 0),
    -- Why less than prescribed was given, for example "stok kosong".
    short_reason         text
);
CREATE INDEX dispense_item_dispense ON pharmacy.dispense_item (dispense_id);

CREATE INDEX prescription_queue ON emr.prescription (facility_id, status, submitted_at);

INSERT INTO iam.permission (code, description) VALUES
    ('pharmacy.prescription.read', 'View prescriptions sent to the pharmacy'),
    ('pharmacy.prescription.dispense', 'Review and dispense prescriptions');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'pharmacy.prescription.read'), ('system_admin', 'pharmacy.prescription.dispense'),
    ('pharmacist', 'pharmacy.prescription.read'), ('pharmacist', 'pharmacy.prescription.dispense'),
    ('doctor', 'pharmacy.prescription.read'),
    ('cashier', 'pharmacy.prescription.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

-- The pharmacy reads what the examination wrote and moves the
-- prescription on; it changes nothing else in the record.
GRANT USAGE ON SCHEMA emr, visit, patient TO rosela_pharmacy;
GRANT SELECT ON emr.prescription, emr.prescription_item, emr.allergy, emr.diagnosis
    TO rosela_pharmacy;
GRANT UPDATE (status) ON emr.prescription TO rosela_pharmacy;
GRANT SELECT ON visit.visit, patient.patient TO rosela_pharmacy;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['pharmacy.review', 'pharmacy.dispense', 'pharmacy.dispense_item'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
