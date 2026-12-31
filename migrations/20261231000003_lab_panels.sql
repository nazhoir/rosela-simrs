-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Laboratory: reference ranges by sex and age, panels (Darah lengkap)
-- ordered as one, a suggestion next to the conclusion of a report, and the
-- doctor responsible for a supporting service, whose name is on its reports.

-- A list of ranges tried in order; the first that fits the patient is used,
-- else the test's own range. Shape: rosela_domain::lab::PatientRange.
ALTER TABLE lab.test ADD COLUMN ranges jsonb NOT NULL DEFAULT '[]'
    CHECK (jsonb_typeof(ranges) = 'array');

CREATE TABLE lab.panel (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    -- Charged once for the whole panel; without one, each test is charged
    -- at its own tariff.
    tariff_id   uuid REFERENCES core.tariff (id),
    -- Tests of the same facility, in the order they are reported.
    test_ids    uuid[] NOT NULL CHECK (cardinality(test_ids) > 0),
    position    integer NOT NULL DEFAULT 0,
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- The panels of an order, as they were when ordered.
CREATE TABLE lab.order_panel (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    order_id    uuid NOT NULL REFERENCES lab.order (id),
    panel_id    uuid NOT NULL REFERENCES lab.panel (id),
    panel_name  text NOT NULL,
    tariff_id   uuid REFERENCES core.tariff (id),
    position    smallint NOT NULL,
    UNIQUE (order_id, panel_id)
);

ALTER TABLE lab.order_item ADD COLUMN order_panel_id uuid REFERENCES lab.order_panel (id);
ALTER TABLE lab.order
    ADD COLUMN suggestion       text,
    -- The responsible doctor when the results were released.
    ADD COLUMN responsible_name text;

CREATE TABLE core.service_lead (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    service     text NOT NULL CHECK (service IN (
        'laboratory', 'pathology', 'microbiology', 'radiology', 'dialysis', 'blood_bank')),
    employee_id uuid NOT NULL REFERENCES core.employee (id),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (facility_id, service)
);
COMMENT ON TABLE core.service_lead IS 'The doctor responsible for each supporting service.';

GRANT SELECT ON lab.order_panel TO rosela_billing, rosela_integration;
GRANT SELECT ON core.service_lead TO rosela_lab;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['lab.panel', 'lab.order_panel', 'core.service_lead'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
