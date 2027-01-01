-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Births and deaths, immunisations, and the radiation dose of an exam.

-- ----- births ---------------------------------------------------------------

CREATE TABLE patient.birth (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    -- The mother's visit; she is the patient of it.
    visit_id          uuid NOT NULL REFERENCES visit.visit (id),
    -- The record made for a child born alive.
    child_id          uuid UNIQUE REFERENCES patient.patient (id),
    outcome           text NOT NULL CHECK (outcome IN ('live', 'stillborn')),
    born_at           timestamptz NOT NULL,
    sex               text NOT NULL CHECK (sex IN ('male', 'female', 'unknown')),
    delivery          text NOT NULL
        CHECK (delivery IN ('spontaneous', 'assisted_breech', 'vacuum', 'forceps', 'caesarean')),
    gestation_weeks   smallint CHECK (gestation_weeks BETWEEN 20 AND 45),
    -- Which child of the mother, and which of a multiple birth.
    child_number      smallint CHECK (child_number BETWEEN 1 AND 25),
    birth_order       smallint NOT NULL DEFAULT 1 CHECK (birth_order BETWEEN 1 AND 9),
    weight_g          integer CHECK (weight_g BETWEEN 200 AND 8000),
    length_cm         numeric(4, 1) CHECK (length_cm BETWEEN 15 AND 70),
    head_cm           numeric(4, 1) CHECK (head_cm BETWEEN 10 AND 60),
    apgar_1           smallint CHECK (apgar_1 BETWEEN 0 AND 10),
    apgar_5           smallint CHECK (apgar_5 BETWEEN 0 AND 10),
    apgar_10          smallint CHECK (apgar_10 BETWEEN 0 AND 10),
    father_name       text,
    attendant_id      uuid REFERENCES core.employee (id),
    complication      text,
    note              text,
    recorded_at       timestamptz NOT NULL DEFAULT now(),
    recorded_by       uuid NOT NULL REFERENCES iam.user_account (id),
    voided_at         timestamptz,
    voided_by         uuid REFERENCES iam.user_account (id),
    void_reason       text,
    CHECK ((outcome = 'live') = (child_id IS NOT NULL)),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL))
);
CREATE INDEX birth_day ON patient.birth (facility_id, born_at);
CREATE INDEX birth_visit ON patient.birth (visit_id);
CREATE UNIQUE INDEX birth_once ON patient.birth (visit_id, birth_order) WHERE voided_at IS NULL;

-- ----- deaths ---------------------------------------------------------------

CREATE TABLE patient.death (
    patient_id        uuid PRIMARY KEY REFERENCES patient.patient (id),
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    -- The visit it happened in, if any.
    visit_id          uuid REFERENCES visit.visit (id),
    died_at           timestamptz NOT NULL,
    place             text NOT NULL
        CHECK (place IN ('here', 'before_arrival', 'home', 'other_facility', 'other')),
    -- From what led to it directly, down to what it began with.
    immediate_cause   text,
    antecedent_cause  text,
    underlying_cause  text,
    underlying_code   text,
    other_conditions  text,
    note              text,
    recorded_at       timestamptz NOT NULL DEFAULT now(),
    recorded_by       uuid NOT NULL REFERENCES iam.user_account (id),
    updated_at        timestamptz NOT NULL DEFAULT now(),
    updated_by        uuid NOT NULL REFERENCES iam.user_account (id)
);
CREATE INDEX death_day ON patient.death (facility_id, died_at);

-- Those who died before this register existed.
INSERT INTO patient.death (patient_id, facility_id, visit_id, died_at, place, recorded_by, updated_by)
SELECT DISTINCT ON (x.patient_id) x.patient_id, x.facility_id, x.visit_id, x.died_at, x.place, x.by, x.by
FROM (SELECT ad.patient_id, ad.facility_id, ad.visit_id, ad.time_of_death AS died_at, 'here' AS place,
             ad.discharged_by AS by
      FROM inpatient.admission ad WHERE ad.discharge_kind = 'died'
      UNION ALL
      SELECT v.patient_id, er.facility_id, er.visit_id, coalesce(er.time_of_death, er.arrived_at),
             CASE er.disposition WHEN 'died' THEN 'here' ELSE 'before_arrival' END, er.disposition_by
      FROM emergency.arrival er JOIN visit.visit v ON v.id = er.visit_id
      WHERE er.disposition IN ('died', 'dead_on_arrival')) x
WHERE x.by IS NOT NULL AND x.died_at IS NOT NULL
ORDER BY x.patient_id, x.died_at;

-- ----- immunisations --------------------------------------------------------

CREATE TABLE emr.immunization (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    patient_id     uuid NOT NULL REFERENCES patient.patient (id),
    vaccine        text NOT NULL,
    given_on       date NOT NULL,
    dose_number    smallint CHECK (dose_number BETWEEN 1 AND 20),
    batch_no       text,
    site           text,
    -- Given somewhere else and copied from a card.
    elsewhere      boolean NOT NULL DEFAULT false,
    given_by       text,
    reaction       text,
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text,
    CHECK ((removed_at IS NULL) = (removed_reason IS NULL))
);
CREATE INDEX immunization_patient ON emr.immunization (patient_id, given_on);
CREATE INDEX immunization_day ON emr.immunization (facility_id, given_on);

-- ----- radiation dose ---------------------------------------------------------

ALTER TABLE radiology."order"
    ADD COLUMN tube_voltage   numeric(6, 1) CHECK (tube_voltage > 0),
    ADD COLUMN tube_charge    numeric(8, 2) CHECK (tube_charge > 0),
    ADD COLUMN exposures      smallint CHECK (exposures BETWEEN 1 AND 1000),
    ADD COLUMN dose           numeric(12, 4) CHECK (dose >= 0),
    ADD COLUMN dose_unit      text
        CHECK (dose_unit IN ('mgy', 'mgy_cm', 'gy_cm2', 'mgy_cm2', 'msv')),
    ADD CONSTRAINT order_dose_unit CHECK ((dose IS NULL) = (dose_unit IS NULL));

-- ----- rights -----------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('patient.birth.manage', 'Record births and make the record of the child'),
    ('patient.death.manage', 'Record deaths and their causes'),
    ('emr.immunization.write', 'Record immunisations');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('emr.note.write', 'patient.birth.manage'),
             ('emr.note.write', 'patient.death.manage'),
             ('emr.note.write', 'emr.immunization.write')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['patient.birth', 'patient.death', 'emr.immunization'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
-- A death recorded for the wrong patient is taken back; the audit trail keeps
-- that it was there.
GRANT DELETE ON patient.death TO rosela_patient;
