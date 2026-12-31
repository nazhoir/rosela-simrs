-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Equipment, furniture and buildings: every piece with its number and
-- place, where it went, and the work done on it: repairs, maintenance,
-- calibration, and sterilization of instrument sets (CSSD).

CREATE SCHEMA asset;

CREATE TABLE asset.asset (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    -- The number on its label.
    number             text NOT NULL CHECK (length(number) BETWEEN 2 AND 40),
    name               text NOT NULL,
    kind               text NOT NULL CHECK (kind IN (
        'medical', 'instrument_set', 'office', 'computer', 'furniture', 'vehicle', 'building', 'other')),
    category           text,
    brand              text,
    maker              text,
    model              text,
    serial_no          text,
    source             text NOT NULL CHECK (source IN ('purchase', 'grant', 'other')),
    supplier_id        uuid REFERENCES pharmacy.supplier (id),
    acquired_on        date,
    price              numeric(16, 2) CHECK (price >= 0),
    warranty_until     date,
    -- Months between two rounds of maintenance and of calibration.
    maintenance_months smallint CHECK (maintenance_months BETWEEN 1 AND 120),
    maintenance_due    date,
    calibration_months smallint CHECK (calibration_months BETWEEN 1 AND 120),
    calibration_due    date,
    -- Days a set stays sterile once it was sterilized.
    sterile_days       smallint CHECK (sterile_days BETWEEN 1 AND 365),
    sterile_until      date,
    condition          text NOT NULL CHECK (condition IN ('good', 'minor_damage', 'broken')),
    status             text NOT NULL CHECK (status IN ('in_use', 'stored', 'lent', 'retired')),
    unit_id            uuid REFERENCES core.unit (id),
    place              text,
    note               text,
    created_at         timestamptz NOT NULL DEFAULT now(),
    created_by         uuid NOT NULL REFERENCES iam.user_account (id),
    UNIQUE (facility_id, number)
);
CREATE INDEX asset_place ON asset.asset (facility_id, unit_id);

-- Where a piece went. Never changed.
CREATE TABLE asset.movement (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    asset_id      uuid NOT NULL REFERENCES asset.asset (id),
    kind          text NOT NULL CHECK (kind IN ('move', 'lend', 'return', 'retire')),
    unit_id       uuid REFERENCES core.unit (id),
    place         text,
    -- Who borrowed it, and until when.
    borrower      text,
    due_back      date,
    note          text,
    recorded_by   text NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    CHECK ((kind = 'lend') = (borrower IS NOT NULL))
);
CREATE INDEX movement_asset ON asset.movement (asset_id, created_at);

CREATE TABLE asset.work_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, year)
);

CREATE TABLE asset.work (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    number          text NOT NULL,
    kind            text NOT NULL CHECK (kind IN (
        'repair', 'maintenance', 'calibration', 'sterilization')),
    -- Work without a registered piece, such as a leaking roof, names it.
    asset_id        uuid REFERENCES asset.asset (id),
    subject         text,
    unit_id         uuid REFERENCES core.unit (id),
    urgent          boolean NOT NULL DEFAULT false,
    description     text NOT NULL,
    status          text NOT NULL CHECK (status IN (
        'requested', 'in_progress', 'done', 'not_possible', 'cancelled')),
    requested_by    uuid NOT NULL REFERENCES iam.user_account (id),
    requested_by_name text NOT NULL,
    requested_at    timestamptz NOT NULL DEFAULT now(),
    started_at      timestamptz,
    finished_at     timestamptz,
    -- The facility's own staff, or a company.
    outside         boolean,
    done_by         text,
    cost            numeric(16, 2) CHECK (cost >= 0),
    result          text,
    UNIQUE (facility_id, number),
    CHECK (asset_id IS NOT NULL OR subject IS NOT NULL)
);
CREATE INDEX work_list ON asset.work (facility_id, status, requested_at);
CREATE INDEX work_asset ON asset.work (asset_id);

INSERT INTO iam.permission (code, description) VALUES
    ('asset.asset.read', 'Read the equipment register and the work done on it'),
    ('asset.asset.manage', 'Register, move, lend and retire equipment'),
    ('asset.work.request', 'Report broken equipment and ask for work or sterilization'),
    ('asset.work.manage', 'Do and record repairs, maintenance, calibration and sterilization');
INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000033', 'technician', 'Teknisi dan CSSD', true)
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'asset.asset.read'), ('system_admin', 'asset.asset.manage'),
    ('system_admin', 'asset.work.request'), ('system_admin', 'asset.work.manage'),
    ('facility_admin', 'asset.asset.read'), ('facility_admin', 'asset.asset.manage'),
    ('facility_admin', 'asset.work.request'), ('facility_admin', 'asset.work.manage'),
    ('logistics_officer', 'asset.asset.read'), ('logistics_officer', 'asset.asset.manage'),
    ('logistics_officer', 'asset.work.request'),
    ('technician', 'asset.asset.read'), ('technician', 'asset.work.request'),
    ('technician', 'asset.work.manage'), ('technician', 'core.facility.read'),
    ('technician', 'core.unit.read'), ('technician', 'hr.attendance.record'),
    ('technician', 'supply.request.create'),
    ('nurse', 'asset.work.request'), ('doctor', 'asset.work.request'),
    ('pharmacist', 'asset.work.request'), ('nutritionist', 'asset.work.request'),
    ('lab_analyst', 'asset.work.request'), ('radiographer', 'asset.work.request'),
    ('registration_officer', 'asset.work.request'), ('cashier', 'asset.work.request'),
    ('theatre_nurse', 'asset.work.request'), ('accountant', 'asset.asset.read')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['asset', 'movement', 'work_counter', 'work'] LOOP
        EXECUTE format('ALTER TABLE asset.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('CREATE POLICY facility_scope ON asset.%I
            USING (core.in_facility_scope(facility_id))
            WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_asset') THEN
        CREATE ROLE rosela_asset NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA asset TO rosela_asset, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON asset.asset, asset.work_counter, asset.work TO rosela_asset;
GRANT SELECT, INSERT ON asset.movement TO rosela_asset;
GRANT SELECT ON ALL TABLES IN SCHEMA asset TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA asset GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_asset TO rosela_runtime;
