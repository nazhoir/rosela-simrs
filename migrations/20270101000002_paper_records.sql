-- SPDX-License-Identifier: AGPL-3.0-or-later
--- Paper medical record folders: where each one is, who has it, and how long
--- it is kept. The electronic record is not touched by anything here.

CREATE SCHEMA filing;

CREATE TABLE filing.setting (
    facility_id  uuid PRIMARY KEY REFERENCES core.facility (id),
    -- Years without a visit before a folder leaves the active shelves.
    active_years smallint NOT NULL DEFAULT 5 CHECK (active_years BETWEEN 1 AND 100),
    -- Years without a visit before a folder may be destroyed.
    keep_years   smallint NOT NULL DEFAULT 25 CHECK (keep_years BETWEEN 1 AND 100),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    updated_by   uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK (keep_years >= active_years)
);

-- One per patient who has paper. Patients without a row have none, or none
-- that anyone registered.
CREATE TABLE filing.folder (
    patient_id  uuid PRIMARY KEY REFERENCES patient.patient (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    status      text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'destroyed')),
    -- Room, cabinet and shelf, as the facility calls them.
    place       text,
    -- Why the folder may not be destroyed, such as a case in court.
    hold_reason text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id)
);
CREATE INDEX folder_facility ON filing.folder (facility_id, status);

-- The way of the folder for one visit. The latest that is not undone says
-- where it is.
CREATE TABLE filing.movement (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    visit_id    uuid NOT NULL REFERENCES visit.visit (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    kind        text NOT NULL CHECK (kind IN ('sent', 'received', 'to_ward', 'returned', 'missing')),
    moved_at    timestamptz NOT NULL DEFAULT clock_timestamp(),
    moved_by    uuid NOT NULL REFERENCES iam.user_account (id),
    note        text,
    undone_at   timestamptz,
    undone_by   uuid REFERENCES iam.user_account (id),
    CHECK ((undone_at IS NULL) = (undone_by IS NULL))
);
CREATE INDEX movement_visit ON filing.movement (visit_id, moved_at);
CREATE INDEX movement_patient ON filing.movement (patient_id, moved_at);

CREATE TABLE filing.loan (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    borrower    text NOT NULL,
    unit_id     uuid REFERENCES core.unit (id),
    purpose     text NOT NULL,
    lent_at     timestamptz NOT NULL DEFAULT now(),
    lent_by     uuid NOT NULL REFERENCES iam.user_account (id),
    due_on      date NOT NULL,
    returned_at timestamptz,
    returned_by uuid REFERENCES iam.user_account (id),
    return_note text,
    CHECK ((returned_at IS NULL) = (returned_by IS NULL))
);
CREATE UNIQUE INDEX loan_open ON filing.loan (patient_id) WHERE returned_at IS NULL;
CREATE INDEX loan_list ON filing.loan (facility_id, lent_at);

-- Folders destroyed together, as the signed minutes (berita acara) say.
CREATE TABLE filing.disposal (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    destroyed_on date NOT NULL,
    method       text NOT NULL,
    team         text NOT NULL,
    -- What was taken out of the folders and kept.
    kept         text,
    -- The rule at the time.
    keep_years   smallint NOT NULL,
    recorded_at  timestamptz NOT NULL DEFAULT now(),
    recorded_by  uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number)
);

CREATE TABLE filing.disposal_folder (
    disposal_id uuid NOT NULL REFERENCES filing.disposal (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    -- The last visit it held, as the minutes need it.
    last_visit  date NOT NULL,
    place       text,
    PRIMARY KEY (disposal_id, patient_id)
);
CREATE INDEX disposal_folder_patient ON filing.disposal_folder (patient_id);

INSERT INTO iam.permission (code, description) VALUES
    ('filing.folder.read', 'See where paper medical record folders are'),
    ('filing.folder.manage', 'Send, receive, lend and shelve paper medical record folders'),
    ('filing.retention.manage', 'Set how long paper medical record folders are kept and record their destruction');
INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000034', 'records_officer', 'Petugas rekam medis', true)
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'filing.folder.read'), ('system_admin', 'filing.folder.manage'),
    ('system_admin', 'filing.retention.manage'),
    ('facility_admin', 'filing.folder.read'), ('facility_admin', 'filing.folder.manage'),
    ('facility_admin', 'filing.retention.manage'),
    ('registration_officer', 'filing.folder.read'),
    ('registration_officer', 'filing.folder.manage'),
    ('nurse', 'filing.folder.read'), ('nurse', 'filing.folder.manage'),
    ('records_officer', 'filing.folder.read'), ('records_officer', 'filing.folder.manage'),
    ('records_officer', 'filing.retention.manage'),
    ('records_officer', 'core.facility.read'), ('records_officer', 'core.unit.read'),
    ('records_officer', 'patient.patient.read'), ('records_officer', 'visit.visit.read'),
    ('records_officer', 'emr.file.manage'), ('records_officer', 'hr.attendance.record')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['setting', 'folder', 'movement', 'loan', 'disposal', 'disposal_folder'] LOOP
        EXECUTE format('ALTER TABLE filing.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('CREATE POLICY facility_scope ON filing.%I
            USING (core.in_facility_scope(facility_id))
            WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_filing') THEN
        CREATE ROLE rosela_filing NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA filing TO rosela_filing, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA filing TO rosela_filing;
ALTER DEFAULT PRIVILEGES IN SCHEMA filing GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_filing;
GRANT rosela_filing TO rosela_runtime;
GRANT SELECT ON ALL TABLES IN SCHEMA filing TO rosela_readonly;
