-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Transactional outbox for messages to other systems (SATUSEHAT, BPJS,
-- banks, the registry). A use case inserts a row in the same transaction
-- as its change; the worker sends it afterwards and retries with backoff,
-- so nothing is sent for a change that was rolled back and nothing is lost
-- when the other system is down.

CREATE SCHEMA IF NOT EXISTS integration;

CREATE TABLE integration.outbox (
    id              uuid PRIMARY KEY,
    -- NULL for messages that belong to the installation, not a facility.
    facility_id     uuid REFERENCES core.facility (id),
    kind            text NOT NULL CHECK (kind ~ '^[a-z_]+\.[a-z_]+$'),
    payload         jsonb NOT NULL,
    status          text NOT NULL DEFAULT 'pending'
                    CHECK (status IN ('pending', 'sent', 'dead')),
    attempts        integer NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    -- A worker holds a message until this time while it sends it.
    locked_until    timestamptz,
    last_error      text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    sent_at         timestamptz
);
CREATE INDEX outbox_due ON integration.outbox (next_attempt_at) WHERE status = 'pending';
CREATE INDEX outbox_facility_time ON integration.outbox (facility_id, created_at DESC);

DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'rosela_integration') THEN
        CREATE ROLE rosela_integration NOLOGIN;
    END IF;
-- Another database on the same cluster may create it at the same moment.
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA integration TO rosela_integration, rosela_readonly;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA integration TO rosela_integration;
ALTER DEFAULT PRIVILEGES IN SCHEMA integration
    GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO rosela_integration;
GRANT SELECT ON ALL TABLES IN SCHEMA integration TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA integration GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_integration TO rosela_runtime;

-- Facility messages follow the same row level security as facility data;
-- the worker reads them with system scope.
ALTER TABLE integration.outbox ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON integration.outbox
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (facility_id IS NULL OR core.in_facility_scope(facility_id));
