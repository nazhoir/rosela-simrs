-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: importing a facility's data from its SIMRS-Khanza database
-- (`roselactl import-khanza`).
--
-- Every imported row is remembered by its key in the old database, so a
-- second run adds only what is new and never duplicates. Imported visits
-- keep their old dates and are marked as imported.

CREATE TABLE integration.import_key (
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    source       text NOT NULL CHECK (source IN ('khanza')),
    -- patient, employee, unit, drug, visit, diagnosis, vitals, note, allergy
    entity       text NOT NULL,
    source_key   text NOT NULL,
    target_id    uuid NOT NULL,
    imported_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (facility_id, source, entity, source_key)
);
GRANT SELECT, INSERT ON integration.import_key TO rosela_integration;
ALTER TABLE integration.import_key ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON integration.import_key
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

-- A patient from the old system without a valid NIK: the desk completes
-- it at the next visit.
ALTER TABLE patient.patient DROP CONSTRAINT patient_nik_absent_reason_check;
ALTER TABLE patient.patient ADD CONSTRAINT patient_nik_absent_reason_check
    CHECK (nik_absent_reason IN ('newborn', 'foreign_national', 'unidentified', 'not_recorded'));

ALTER TABLE visit.visit DROP CONSTRAINT visit_source_check;
ALTER TABLE visit.visit ADD CONSTRAINT visit_source_check
    CHECK (source IN ('desk', 'kiosk', 'mobile_jkn', 'import'));
