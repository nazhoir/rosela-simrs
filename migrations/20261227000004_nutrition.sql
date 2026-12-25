-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: nutrition (gizi) for inpatients. The facility keeps a list of
-- diets. A doctor, nurse or dietitian orders a diet for an inpatient from a
-- meal on; the latest order in force is the patient's diet. The kitchen
-- works from the meal list of a day and meal, records each tray as served,
-- refused or not served, and later how much was eaten. Nurses screen for
-- malnutrition with the Malnutrition Screening Tool (MST); a patient at
-- risk is seen by a dietitian, whose nutrition care notes follow the
-- assessment, diagnosis, intervention and monitoring steps.

CREATE SCHEMA IF NOT EXISTS nutrition;

CREATE TABLE nutrition.diet (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    kind        text NOT NULL
        CHECK (kind IN ('regular', 'soft', 'liquid', 'therapeutic', 'nil_by_mouth')),
    energy_kcal integer CHECK (energy_kcal BETWEEN 0 AND 6000),
    description text,
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

CREATE TABLE nutrition.diet_order (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    visit_id     uuid NOT NULL REFERENCES inpatient.admission (visit_id),
    diet_id      uuid NOT NULL REFERENCES nutrition.diet (id),
    starts_on    date NOT NULL,
    starts_meal  text NOT NULL CHECK (starts_meal IN ('breakfast', 'lunch', 'dinner')),
    -- Allergies, dislikes and other things the kitchen must know.
    restrictions text,
    note         text,
    ordered_by   uuid NOT NULL REFERENCES iam.user_account (id),
    ordered_by_name text NOT NULL,
    ordered_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX diet_order_visit ON nutrition.diet_order (visit_id, starts_on);

CREATE TABLE nutrition.meal (
    visit_id    uuid NOT NULL REFERENCES inpatient.admission (visit_id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    day         date NOT NULL,
    meal        text NOT NULL CHECK (meal IN ('breakfast', 'lunch', 'dinner')),
    diet_id     uuid NOT NULL REFERENCES nutrition.diet (id),
    status      text NOT NULL CHECK (status IN ('served', 'refused', 'not_served')),
    served_by   uuid NOT NULL REFERENCES iam.user_account (id),
    served_at   timestamptz NOT NULL DEFAULT now(),
    -- How much of the tray was eaten, recorded when it is collected.
    intake      text CHECK (intake IN ('none', 'quarter', 'half', 'three_quarters', 'all')),
    intake_at   timestamptz,
    PRIMARY KEY (visit_id, day, meal),
    CHECK (intake IS NULL OR status = 'served')
);
CREATE INDEX meal_day ON nutrition.meal (facility_id, day);

CREATE TABLE nutrition.screening (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    visit_id      uuid NOT NULL REFERENCES inpatient.admission (visit_id),
    -- MST question 1: unintended weight loss lately, and how much.
    weight_loss   text NOT NULL CHECK (weight_loss IN (
        'no', 'unsure', 'kg_1_5', 'kg_6_10', 'kg_11_15', 'kg_over_15', 'amount_unsure')),
    -- MST question 2: eating poorly because of a decreased appetite.
    poor_appetite boolean NOT NULL,
    score         smallint NOT NULL CHECK (score BETWEEN 0 AND 5),
    at_risk       boolean NOT NULL,
    note          text,
    recorded_by   uuid NOT NULL REFERENCES iam.user_account (id),
    recorded_by_name text NOT NULL,
    recorded_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX screening_visit ON nutrition.screening (visit_id, recorded_at);

CREATE TABLE nutrition.care_note (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    visit_id     uuid NOT NULL REFERENCES inpatient.admission (visit_id),
    assessment   text NOT NULL,
    diagnosis    text NOT NULL,
    intervention text NOT NULL,
    monitoring   text,
    written_by   uuid NOT NULL REFERENCES iam.user_account (id),
    author_name  text NOT NULL,
    written_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX care_note_visit ON nutrition.care_note (visit_id, written_at);

INSERT INTO iam.permission (code, description) VALUES
    ('nutrition.diet.manage', 'Set up the list of diets'),
    ('nutrition.order.write', 'Order a diet for an inpatient'),
    ('nutrition.meal.serve', 'Work the meal list: serve trays and record intake'),
    ('nutrition.screening.record', 'Record malnutrition screening'),
    ('nutrition.care.write', 'Write nutrition care notes');

INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000020', 'nutritionist', 'Ahli gizi', true)
ON CONFLICT DO NOTHING;

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'nutrition.diet.manage'), ('system_admin', 'nutrition.order.write'),
    ('system_admin', 'nutrition.meal.serve'), ('system_admin', 'nutrition.screening.record'),
    ('system_admin', 'nutrition.care.write'),
    ('facility_admin', 'nutrition.diet.manage'), ('facility_admin', 'nutrition.order.write'),
    ('facility_admin', 'nutrition.meal.serve'), ('facility_admin', 'nutrition.screening.record'),
    ('facility_admin', 'nutrition.care.write'),
    ('doctor', 'nutrition.order.write'),
    ('nurse', 'nutrition.order.write'), ('nurse', 'nutrition.screening.record'),
    ('nutritionist', 'nutrition.diet.manage'), ('nutritionist', 'nutrition.order.write'),
    ('nutritionist', 'nutrition.meal.serve'), ('nutritionist', 'nutrition.screening.record'),
    ('nutritionist', 'nutrition.care.write'),
    ('nutritionist', 'core.facility.read'), ('nutritionist', 'core.unit.read'),
    ('nutritionist', 'patient.patient.read'), ('nutritionist', 'visit.visit.read'),
    ('nutritionist', 'emr.record.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_nutrition') THEN
        CREATE ROLE rosela_nutrition NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;

GRANT USAGE ON SCHEMA nutrition TO rosela_nutrition, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA nutrition TO rosela_nutrition;
ALTER DEFAULT PRIVILEGES IN SCHEMA nutrition GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_nutrition;
GRANT SELECT ON ALL TABLES IN SCHEMA nutrition TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA nutrition GRANT SELECT ON TABLES TO rosela_readonly;
-- Orders, screenings and care notes are never changed.
REVOKE UPDATE ON nutrition.diet_order, nutrition.screening, nutrition.care_note
    FROM rosela_nutrition;
GRANT USAGE ON SCHEMA inpatient, visit, patient TO rosela_nutrition;
GRANT SELECT ON inpatient.admission, inpatient.bed_stay, inpatient.bed, inpatient.room,
    visit.visit, patient.patient TO rosela_nutrition;
GRANT rosela_nutrition TO rosela_runtime;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['nutrition.diet', 'nutrition.diet_order', 'nutrition.meal',
                             'nutrition.screening', 'nutrition.care_note'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
