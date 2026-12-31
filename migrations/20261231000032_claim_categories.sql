-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Where a tariff goes in an INA-CBG claim, the value added tax in the prices
-- of drugs, and when the kitchen serves.

ALTER TABLE core.tariff
    -- Without one, the kind of charge decides.
    ADD COLUMN claim_category text CHECK (claim_category IN (
        'non_surgical_procedure', 'surgical_procedure', 'consultation', 'specialist', 'nursing',
        'support', 'radiology', 'laboratory', 'blood', 'rehabilitation', 'room', 'intensive_care',
        'drug', 'chronic_drug', 'chemotherapy_drug', 'medical_device', 'consumable',
        'equipment_rental'));

ALTER TABLE pharmacy.price_setting
    -- Part of the prices already, never added to them.
    ADD COLUMN vat_percent numeric(5, 2) NOT NULL DEFAULT 0
        CHECK (vat_percent BETWEEN 0 AND 100);

CREATE TABLE nutrition.meal_time (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    meal        text NOT NULL CHECK (meal IN ('breakfast', 'lunch', 'dinner')),
    serves_at   time NOT NULL,
    PRIMARY KEY (facility_id, meal)
);
ALTER TABLE nutrition.meal_time ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON nutrition.meal_time
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));
