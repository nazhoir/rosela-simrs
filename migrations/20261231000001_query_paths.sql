-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Faster reads under row level security.

-- Row level security adds core.in_facility_scope() to every query of a
-- facility's data. The function had a SET clause, which keeps PostgreSQL
-- from inlining it: it was called, with a new search_path, for each row a
-- query looked at. With a standard SQL body (names are resolved when the
-- function is created) it needs no search_path of its own and is inlined.
-- What it answers is unchanged.
CREATE OR REPLACE FUNCTION core.in_facility_scope(facility uuid) RETURNS boolean
LANGUAGE sql STABLE PARALLEL SAFE
RETURN coalesce(current_setting('rosela.scope', true), '') = 'system'
    OR facility = nullif(current_setting('rosela.facility_id', true), '')::uuid;

-- The instant a day starts in the facility's time zone. Compare a timestamp
-- with the start of the day and of the next one: unlike converting each
-- row's timestamp to a date, that can use an index on the timestamp.
CREATE FUNCTION core.day_start(facility uuid, day date) RETURNS timestamptz
LANGUAGE sql STABLE PARALLEL SAFE
RETURN (SELECT day::timestamp AT TIME ZONE f.time_zone FROM core.facility f WHERE f.id = facility);

-- A pattern match is not leakproof, so under row level security it only
-- runs on rows that passed the policy and patient_name_trgm was never used:
-- each search by name read every patient. This looks the names up as the
-- owner and checks the facility itself.
CREATE FUNCTION patient.ids_by_name(facility uuid, needle text) RETURNS SETOF uuid
LANGUAGE sql STABLE STRICT SECURITY DEFINER SET search_path = pg_catalog, pg_temp ROWS 100 AS $$
    SELECT id FROM patient.patient
    WHERE facility_id = facility
      AND core.in_facility_scope(facility)
      AND full_name ILIKE '%' || needle || '%'
$$;
REVOKE ALL ON FUNCTION patient.ids_by_name(uuid, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION patient.ids_by_name(uuid, text) TO rosela_patient, rosela_readonly;

-- The visits of a day whatever the unit, and those of one schedule: quota,
-- calls ahead in the queue, vital signs and prescriptions of the day.
CREATE INDEX visit_date_schedule ON visit.visit (visit_date, schedule_id);

-- Revenue and dispensing of a period.
CREATE INDEX invoice_paid ON billing.invoice (facility_id, paid_at) WHERE status = 'paid';
CREATE INDEX dispense_day ON pharmacy.dispense (facility_id, dispensed_at);

-- One patient's own records: the patient portal and the FHIR API.
CREATE INDEX invoice_patient ON billing.invoice (patient_id, created_at DESC);
CREATE INDEX lab_order_patient ON lab.order (patient_id, ordered_at DESC);
CREATE INDEX radiology_order_patient ON radiology.order (patient_id, ordered_at DESC);
