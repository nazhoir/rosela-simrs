-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Anatomical pathology and microbiology. Both report a specimen in words
-- and lists rather than in values against a range, so they have orders of
-- their own next to the clinical pathology orders: one order, one specimen,
-- one report.
--
-- The newest report of an order is in force. A report is a draft until it
-- is released; after that a change is a new report with a reason.

CREATE TABLE lab.study_exam (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('pathology', 'microbiology')),
    code        text NOT NULL,
    name        text NOT NULL,
    tariff_id   uuid REFERENCES core.tariff (id),
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE lab.study (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    kind             text NOT NULL CHECK (kind IN ('pathology', 'microbiology')),
    -- PA-2026-000001, MB-2026-000001.
    number           text NOT NULL,
    visit_id         uuid NOT NULL REFERENCES visit.visit (id),
    patient_id       uuid NOT NULL REFERENCES patient.patient (id),
    exam_id          uuid NOT NULL REFERENCES lab.study_exam (id),
    exam_name        text NOT NULL,
    tariff_id        uuid REFERENCES core.tariff (id),
    ordered_by       uuid NOT NULL REFERENCES iam.user_account (id),
    ordered_at       timestamptz NOT NULL DEFAULT now(),
    priority         text NOT NULL CHECK (priority IN ('routine', 'urgent')),
    clinical_note    text,
    -- The specimen: what it is, where it was taken and how.
    specimen         text NOT NULL,
    site             text,
    method           text,
    -- Pathology: what it was fixed in. Microbiology: antibiotics given
    -- before it was taken.
    preparation      text,
    status           text NOT NULL DEFAULT 'ordered'
        CHECK (status IN ('ordered', 'received', 'reported', 'cancelled')),
    received_at      timestamptz,
    received_by      uuid REFERENCES iam.user_account (id),
    -- State of the specimen when it came in.
    received_note    text,
    cancelled_at     timestamptz,
    cancelled_by     uuid REFERENCES iam.user_account (id),
    cancelled_reason text,
    UNIQUE (facility_id, number),
    CHECK ((status = 'cancelled') = (cancelled_at IS NOT NULL))
);
CREATE INDEX lab_study_open ON lab.study (facility_id, kind, ordered_at DESC);
CREATE INDEX lab_study_visit ON lab.study (visit_id);

CREATE TABLE lab.study_report (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    study_id          uuid NOT NULL REFERENCES lab.study (id),
    -- Shape: rosela_domain::lab_study::Findings.
    findings          jsonb NOT NULL,
    conclusion        text,
    suggestion        text,
    written_by        uuid NOT NULL REFERENCES iam.user_account (id),
    written_at        timestamptz NOT NULL DEFAULT now(),
    released_by       uuid REFERENCES iam.user_account (id),
    released_at       timestamptz,
    -- Set on a report that replaces a released one.
    correction_reason text,
    CHECK ((released_by IS NULL) = (released_at IS NULL))
);
CREATE INDEX lab_study_report_study ON lab.study_report (study_id, written_at DESC);

-- A released report stays as it is.
CREATE FUNCTION lab.keep_released_report() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.released_at IS NOT NULL THEN
        RAISE EXCEPTION 'a released report cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER keep_released_report BEFORE UPDATE ON lab.study_report
    FOR EACH ROW EXECUTE FUNCTION lab.keep_released_report();

-- What grew and how it reacted, from the released reports in force: rows
-- for the antibiogram, kept apart from the text of the report.
CREATE TABLE lab.isolate (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    study_id    uuid NOT NULL REFERENCES lab.study (id),
    report_id   uuid NOT NULL REFERENCES lab.study_report (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    specimen    text NOT NULL,
    organism    text NOT NULL,
    released_at timestamptz NOT NULL
);
CREATE INDEX lab_isolate_period ON lab.isolate (facility_id, released_at);
CREATE INDEX lab_isolate_report ON lab.isolate (report_id);

CREATE TABLE lab.susceptibility (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    isolate_id  uuid NOT NULL REFERENCES lab.isolate (id),
    antibiotic  text NOT NULL,
    result      text NOT NULL CHECK (result IN ('susceptible', 'intermediate', 'resistant')),
    PRIMARY KEY (isolate_id, antibiotic)
);

CREATE TABLE lab.study_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL,
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, kind, year)
);

REVOKE UPDATE ON lab.isolate, lab.susceptibility FROM rosela_lab;
GRANT SELECT ON lab.study TO rosela_billing;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'lab.study_exam', 'lab.study', 'lab.study_report', 'lab.isolate', 'lab.susceptibility',
        'lab.study_counter'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
