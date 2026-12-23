-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Database roles per module and row level security on facility data.
--
-- The schema owner (the account that runs migrations) is not used at run
-- time. `rosela-api migrate` creates a login role for the API and worker
-- (ROSELA__DATABASE__RUNTIME_ROLE) that is a member of rosela_runtime and
-- can only read and write data: no DDL, and audit.event is insert-only.
--
-- Roles are shared by the whole PostgreSQL cluster; grants are per database.

DO $$
DECLARE
    r text;
BEGIN
    FOREACH r IN ARRAY ARRAY[
        'rosela_core',          -- core: facilities, units, employees, tariffs
        'rosela_iam',           -- iam: accounts, roles, MFA
        'rosela_audit_writer',  -- audit: append events, read for verification
        'rosela_audit_reader',  -- audit: read only
        'rosela_terminology',   -- terminology: code systems
        'rosela_telemetry',     -- telemetry: registry and statistics settings
        'rosela_readonly',      -- every schema, read only (reports, checks)
        'rosela_runtime'        -- what the API and worker log in as
    ] LOOP
        -- Another database on the same cluster may create the role at the
        -- same moment (parallel test databases, two installations).
        BEGIN
            IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = r) THEN
                EXECUTE format('CREATE ROLE %I NOLOGIN', r);
            END IF;
        EXCEPTION WHEN duplicate_object OR unique_violation THEN
            NULL;
        END;
    END LOOP;
END;
$$;

-- Module roles ---------------------------------------------------------------

GRANT USAGE ON SCHEMA core TO rosela_core;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA core TO rosela_core;
ALTER DEFAULT PRIVILEGES IN SCHEMA core
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO rosela_core;

GRANT USAGE ON SCHEMA iam TO rosela_iam;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA iam TO rosela_iam;
ALTER DEFAULT PRIVILEGES IN SCHEMA iam
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO rosela_iam;

GRANT USAGE ON SCHEMA terminology TO rosela_terminology;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA terminology TO rosela_terminology;
ALTER DEFAULT PRIVILEGES IN SCHEMA terminology
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO rosela_terminology;

GRANT USAGE ON SCHEMA telemetry TO rosela_telemetry;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA telemetry TO rosela_telemetry;
ALTER DEFAULT PRIVILEGES IN SCHEMA telemetry
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO rosela_telemetry;

-- The audit log is append-only: no UPDATE or DELETE for anyone at run time.
GRANT USAGE ON SCHEMA audit TO rosela_audit_writer, rosela_audit_reader;
GRANT SELECT, INSERT ON audit.event TO rosela_audit_writer;
GRANT SELECT ON audit.event TO rosela_audit_reader;
GRANT EXECUTE ON FUNCTION audit.ensure_partition(timestamptz), audit.last_hash()
    TO rosela_audit_writer;

GRANT USAGE ON SCHEMA core, iam, audit, terminology, telemetry TO rosela_readonly;
GRANT SELECT ON ALL TABLES IN SCHEMA core, iam, terminology, telemetry TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA core, iam, terminology, telemetry
    GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_audit_reader TO rosela_readonly;

GRANT rosela_core, rosela_iam, rosela_audit_writer, rosela_terminology, rosela_telemetry
    TO rosela_runtime;

-- Row level security ---------------------------------------------------------
--
-- Every use case already checks the facility in its query and its permission
-- check. As a second guard, rows of facility-owned tables are only visible
-- to a transaction that names their facility:
--   SELECT set_config('rosela.facility_id', '<uuid>', true)
-- Work that spans facilities (setup, registry counts, audit verification)
-- sets rosela.scope = 'system' instead. A transaction that sets neither
-- sees no facility rows at all. The schema owner and superusers bypass
-- these policies, which is why the API must not run as the owner.

CREATE FUNCTION core.in_facility_scope(facility uuid) RETURNS boolean
LANGUAGE sql STABLE SET search_path = pg_catalog, pg_temp AS $$
    SELECT coalesce(current_setting('rosela.scope', true), '') = 'system'
        OR facility = nullif(current_setting('rosela.facility_id', true), '')::uuid
$$;

ALTER TABLE core.unit ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON core.unit
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE core.employee ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON core.employee
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE core.tariff ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON core.tariff
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

ALTER TABLE telemetry.facility_setting ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON telemetry.facility_setting
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

-- Audit events may always be appended; reading them needs the scope.
-- Events without a facility (sign-ins) are visible to system scope only.
ALTER TABLE audit.event ENABLE ROW LEVEL SECURITY;
CREATE POLICY append ON audit.event FOR INSERT WITH CHECK (true);
CREATE POLICY facility_scope ON audit.event FOR SELECT
    USING (core.in_facility_scope(facility_id));
