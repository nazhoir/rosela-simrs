-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Drugs from the prescription to the patient: compounded drugs, what a
-- prescription is for, doses given, goods used without a prescription,
-- returns from the ward, and what a drug costs per kind of care, payer and
-- class with the fees of the pharmacy.

-- ----- prescriptions -----------------------------------------------------------------------

ALTER TABLE emr.prescription
    -- Treatment now, stock kept on the ward for this patient, or drugs to
    -- take home at discharge.
    ADD COLUMN purpose text NOT NULL DEFAULT 'treatment'
        CHECK (purpose IN ('treatment', 'ward_stock', 'discharge'));

-- A compounded drug (racikan): several drugs mixed into so many capsules,
-- powders or pots. Its ingredients are items of the prescription.
CREATE TABLE emr.prescription_compound (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    prescription_id uuid NOT NULL REFERENCES emr.prescription (id),
    position        smallint NOT NULL,
    name            text NOT NULL,
    method          text NOT NULL,
    quantity        numeric(10, 2) NOT NULL CHECK (quantity > 0),
    unit            text NOT NULL,
    dose            text NOT NULL,
    frequency       text NOT NULL,
    route           text NOT NULL,
    instructions    text,
    -- Set when the draft is edited, as for items.
    removed_at      timestamptz
);
CREATE INDEX prescription_compound_of ON emr.prescription_compound (prescription_id)
    WHERE removed_at IS NULL;

ALTER TABLE emr.prescription_item
    ADD COLUMN compound_id uuid REFERENCES emr.prescription_compound (id),
    -- How much of it goes into one unit of the compound, as written.
    ADD COLUMN per_unit text;

-- Who a drug may be prescribed to; empty for everyone.
ALTER TABLE pharmacy.drug
    ADD COLUMN payers text[] NOT NULL DEFAULT '{}'
        CHECK (payers <@ ARRAY['self_pay', 'bpjs']);

-- ----- prices ------------------------------------------------------------------------------

CREATE TABLE pharmacy.price_setting (
    facility_id   uuid PRIMARY KEY REFERENCES core.facility (id),
    -- Prices go up to the next multiple of this; 0 keeps them as they are.
    round_to      numeric(10, 2) NOT NULL DEFAULT 0 CHECK (round_to >= 0),
    -- Embalase and tuslah, for each drug handed over.
    packaging_fee numeric(12, 2) NOT NULL DEFAULT 0 CHECK (packaging_fee >= 0),
    service_fee   numeric(12, 2) NOT NULL DEFAULT 0 CHECK (service_fee >= 0)
);

-- A drug costs its list price, or what these rules make of it. The most
-- precise rule counts: payer first, then class, kind of care and kind of
-- drug.
CREATE TABLE pharmacy.price_rule (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    care        text CHECK (care IN ('outpatient', 'emergency', 'inpatient', 'sale')),
    payer       text CHECK (payer IN ('self_pay', 'bpjs')),
    care_class  text,
    drug_kind   text CHECK (drug_kind IN ('drug', 'supply', 'device')),
    -- Counted from the list price or from the last price paid.
    basis       text NOT NULL CHECK (basis IN ('list', 'cost')),
    percent     numeric(6, 2) NOT NULL CHECK (percent >= -100),
    UNIQUE NULLS NOT DISTINCT (facility_id, care, payer, care_class, drug_kind)
);

CREATE TABLE pharmacy.compounding_method (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    -- What comes out of it, such as a capsule.
    unit        text NOT NULL,
    -- For each compounded drug.
    fee         numeric(12, 2) NOT NULL DEFAULT 0 CHECK (fee >= 0),
    UNIQUE (facility_id, name)
);

ALTER TABLE pharmacy.dispense
    ADD COLUMN service_fee numeric(12, 2) NOT NULL DEFAULT 0 CHECK (service_fee >= 0);

-- ----- used without a prescription -----------------------------------------------------------

CREATE TABLE pharmacy.visit_use (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    visit_id      uuid NOT NULL REFERENCES visit.visit (id),
    drug_id       uuid NOT NULL REFERENCES pharmacy.drug (id),
    drug_name     text NOT NULL,
    unit          text NOT NULL,
    quantity      numeric(12, 2) NOT NULL CHECK (quantity > 0),
    unit_price    numeric(18, 2) NOT NULL CHECK (unit_price >= 0),
    note          text,
    used_by       uuid NOT NULL REFERENCES iam.user_account (id),
    used_at       timestamptz NOT NULL DEFAULT now(),
    cancelled_by  uuid REFERENCES iam.user_account (id),
    cancelled_at  timestamptz,
    cancel_reason text,
    CHECK ((cancelled_at IS NULL) = (cancelled_by IS NULL)),
    CHECK ((cancelled_at IS NULL) = (cancel_reason IS NULL))
);
CREATE INDEX visit_use_visit ON pharmacy.visit_use (visit_id);

-- ----- returned from the ward ----------------------------------------------------------------

CREATE TABLE pharmacy.drug_return (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    visit_id    uuid NOT NULL REFERENCES visit.visit (id),
    reason      text NOT NULL,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);
CREATE INDEX drug_return_visit ON pharmacy.drug_return (visit_id);

CREATE TABLE pharmacy.drug_return_item (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    return_id        uuid NOT NULL REFERENCES pharmacy.drug_return (id),
    dispense_item_id uuid NOT NULL REFERENCES pharmacy.dispense_item (id),
    -- The store and batch it went back to; none when the facility kept no
    -- stock at the handover.
    store_id         uuid REFERENCES pharmacy.store (id),
    batch_id         uuid REFERENCES pharmacy.batch (id),
    quantity         numeric(12, 2) NOT NULL CHECK (quantity > 0)
);
CREATE INDEX drug_return_item_of ON pharmacy.drug_return_item (return_id);
CREATE INDEX drug_return_item_dispensed ON pharmacy.drug_return_item (dispense_item_id);

ALTER TABLE pharmacy.stock_movement DROP CONSTRAINT stock_movement_kind_check;
ALTER TABLE pharmacy.stock_movement ADD CONSTRAINT stock_movement_kind_check
    CHECK (kind IN ('receipt', 'transfer_out', 'transfer_in', 'dispense', 'adjustment', 'grant',
                    'issue', 'disposal', 'supplier_return', 'visit_use', 'patient_return'));
CREATE INDEX stock_movement_reference ON pharmacy.stock_movement (reference_id);

-- ----- doses given ---------------------------------------------------------------------------

-- One dose given to a patient, or not given and why. A mistake is
-- cancelled, never changed.
CREATE TABLE emr.medication_dose (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    visit_id         uuid NOT NULL REFERENCES visit.visit (id),
    patient_id       uuid NOT NULL REFERENCES patient.patient (id),
    -- What it was taken from: a drug handed over, or a compounded one.
    dispense_item_id uuid REFERENCES pharmacy.dispense_item (id),
    compound_id      uuid REFERENCES emr.prescription_compound (id),
    drug_name        text NOT NULL,
    dose             text NOT NULL,
    route            text NOT NULL,
    status           text NOT NULL CHECK (status IN ('given', 'held', 'refused', 'missed')),
    -- Taken from the patient's stock; nothing when it was not given.
    quantity         numeric(10, 2) NOT NULL CHECK (quantity >= 0),
    given_at         timestamptz NOT NULL,
    -- Why it was not given, or how the patient took it.
    note             text,
    recorded_by      uuid NOT NULL REFERENCES iam.user_account (id),
    -- The second person who checked a high alert drug.
    checked_by       uuid REFERENCES core.employee (id),
    created_at       timestamptz NOT NULL DEFAULT now(),
    cancelled_by     uuid REFERENCES iam.user_account (id),
    cancelled_at     timestamptz,
    cancel_reason    text,
    CHECK ((dispense_item_id IS NULL) <> (compound_id IS NULL)),
    CHECK ((status = 'given') = (quantity > 0)),
    CHECK (status = 'given' OR note IS NOT NULL),
    CHECK ((cancelled_at IS NULL) = (cancelled_by IS NULL)),
    CHECK ((cancelled_at IS NULL) = (cancel_reason IS NULL))
);
CREATE INDEX medication_dose_visit ON emr.medication_dose (visit_id, given_at);

-- ----- rights ----------------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('emr.medication.read', 'See the drugs of a visit and the doses given'),
    ('emr.medication.write', 'Record doses given and goods used for a patient');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'emr.medication.read' FROM iam.role_permission
WHERE permission_code IN ('emr.record.read', 'pharmacy.prescription.dispense')
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'emr.medication.write' FROM iam.role_permission
WHERE permission_code IN ('emr.procedure.write', 'pharmacy.prescription.dispense')
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['emr.prescription_compound', 'emr.medication_dose',
                             'pharmacy.price_setting', 'pharmacy.price_rule',
                             'pharmacy.compounding_method', 'pharmacy.visit_use',
                             'pharmacy.drug_return', 'pharmacy.drug_return_item'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT SELECT, INSERT, UPDATE ON emr.prescription_compound, emr.medication_dose TO rosela_emr;
GRANT SELECT ON emr.prescription_compound, emr.medication_dose TO rosela_pharmacy, rosela_readonly;
GRANT SELECT ON emr.prescription_compound, pharmacy.visit_use, pharmacy.drug_return,
    pharmacy.drug_return_item TO rosela_billing;
GRANT DELETE ON pharmacy.price_rule, pharmacy.compounding_method TO rosela_pharmacy;
REVOKE UPDATE ON pharmacy.drug_return, pharmacy.drug_return_item FROM rosela_pharmacy;
