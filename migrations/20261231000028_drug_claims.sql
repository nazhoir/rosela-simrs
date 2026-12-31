-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Apotek Online: medicines claimed from BPJS besides the package of the
-- visit (chronic disease, back-referral programme, chemotherapy).

-- A prescription claimed there. The row goes when it is deleted there; the
-- audit trail keeps that it was.
CREATE TABLE integration.drug_claim (
    prescription_id uuid PRIMARY KEY REFERENCES emr.prescription (id),
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    visit_id        uuid NOT NULL REFERENCES visit.visit (id),
    -- The SEP of the visit, and the number the claim got.
    sep_number      text NOT NULL,
    claim_number    text NOT NULL,
    -- Five digits the pharmacy gives.
    receipt_number  text NOT NULL,
    kind            text NOT NULL CHECK (kind IN ('back_referral', 'chronic', 'chemotherapy')),
    -- May be handed over again without a new prescription (iterasi).
    repeatable      boolean NOT NULL,
    handed_on       date NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    created_by      uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, claim_number)
);
CREATE INDEX drug_claim_day ON integration.drug_claim (facility_id, handed_on DESC);

CREATE TABLE integration.drug_claim_item (
    prescription_id  uuid NOT NULL REFERENCES integration.drug_claim (prescription_id)
                         ON DELETE CASCADE,
    dispense_item_id uuid NOT NULL REFERENCES pharmacy.dispense_item (id),
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    name             text NOT NULL,
    quantity         integer NOT NULL CHECK (quantity > 0),
    -- How many days it lasts.
    days             integer NOT NULL CHECK (days > 0),
    state            text NOT NULL CHECK (state IN ('sent', 'refused', 'unmapped')),
    message          text,
    updated_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (prescription_id, dispense_item_id)
);

GRANT SELECT ON integration.drug_claim, integration.drug_claim_item TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.drug_claim', 'integration.drug_claim_item'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
