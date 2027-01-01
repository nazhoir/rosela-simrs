-- SPDX-License-Identifier: AGPL-3.0-or-later
-- More for SATUSEHAT: the pharmacist's review of a prescription and what a
-- patient takes. A tariff can carry its code in KPTL, the ministry's
-- classification of procedures and services.

ALTER TABLE integration.satusehat_report
    DROP CONSTRAINT satusehat_report_kind_check,
    ADD CONSTRAINT satusehat_report_kind_check CHECK (kind IN (
        'laboratory', 'radiology', 'microbiology', 'pathology', 'allergies', 'impression',
        'care_plan', 'coverage', 'summary', 'dispense', 'immunization', 'diets', 'review',
        'statement'));

ALTER TABLE core.tariff
    ADD COLUMN kptl_code text;
