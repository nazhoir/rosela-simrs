-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Rebuilds audit.event as a table partitioned by month on occurred_at, so
-- old months can be archived and queries stay fast as the log grows. Rows,
-- sequence numbers and hashes are copied unchanged, so the hash chain stays
-- valid.

ALTER TABLE audit.event RENAME TO event_unpartitioned;
ALTER TABLE audit.event_unpartitioned RENAME CONSTRAINT event_pkey TO event_unpartitioned_pkey;
ALTER TABLE audit.event_unpartitioned RENAME CONSTRAINT event_id_key TO event_unpartitioned_id_key;
ALTER INDEX audit.event_facility_time RENAME TO event_unpartitioned_facility_time;
ALTER INDEX audit.event_actor_time RENAME TO event_unpartitioned_actor_time;

CREATE TABLE audit.event (
    seq           bigint GENERATED ALWAYS AS IDENTITY,
    id            uuid NOT NULL,
    occurred_at   timestamptz NOT NULL,
    actor_user_id uuid,
    facility_id   uuid,
    action        text NOT NULL,
    resource_type text NOT NULL,
    resource_id   text,
    outcome       text NOT NULL CHECK (outcome IN ('success', 'denied', 'failure')),
    ip            text,
    request_id    text,
    reason        text,
    details       jsonb NOT NULL DEFAULT '{}'::jsonb,
    prev_hash     bytea NOT NULL,
    hash          bytea NOT NULL,
    -- A partitioned table's keys must include the partition column.
    PRIMARY KEY (seq, occurred_at),
    UNIQUE (id, occurred_at)
) PARTITION BY RANGE (occurred_at);
CREATE INDEX event_facility_time ON audit.event (facility_id, occurred_at DESC);
CREATE INDEX event_actor_time ON audit.event (actor_user_id, occurred_at DESC);

-- Row triggers on a partitioned table are copied to every partition.
CREATE TRIGGER event_append_only
    BEFORE UPDATE OR DELETE ON audit.event
    FOR EACH ROW EXECUTE FUNCTION audit.forbid_mutation();
-- TRUNCATE triggers are per table, so each partition gets its own as well.
CREATE TRIGGER event_no_truncate
    BEFORE TRUNCATE ON audit.event
    FOR EACH STATEMENT EXECUTE FUNCTION audit.forbid_mutation();

-- Creates the partition for the month that contains `at` (UTC), if missing.
-- Called by the application before every insert (under the audit writer
-- lock) and ahead of time by the worker. SECURITY DEFINER so the runtime
-- role, which cannot create tables, can still add partitions.
CREATE FUNCTION audit.ensure_partition(at timestamptz) RETURNS void
LANGUAGE plpgsql SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
DECLARE
    month_start timestamptz := date_trunc('month', at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC';
    part_name   text := 'event_' || to_char(month_start AT TIME ZONE 'UTC', 'YYYY_MM');
BEGIN
    IF to_regclass('audit.' || part_name) IS NOT NULL THEN
        RETURN;
    END IF;
    EXECUTE format(
        'CREATE TABLE audit.%I PARTITION OF audit.event FOR VALUES FROM (%L) TO (%L)',
        part_name, month_start, month_start + interval '1 month');
    EXECUTE format(
        'CREATE TRIGGER event_no_truncate BEFORE TRUNCATE ON audit.%I
         FOR EACH STATEMENT EXECUTE FUNCTION audit.forbid_mutation()',
        part_name);
END;
$$;
REVOKE ALL ON FUNCTION audit.ensure_partition(timestamptz) FROM PUBLIC;

-- Hash of the newest event, or NULL for an empty log. SECURITY DEFINER so
-- row level security on audit.event never hides the chain's last link.
CREATE FUNCTION audit.last_hash() RETURNS bytea
LANGUAGE sql STABLE SECURITY DEFINER SET search_path = pg_catalog, pg_temp AS $$
    SELECT hash FROM audit.event ORDER BY seq DESC LIMIT 1
$$;
REVOKE ALL ON FUNCTION audit.last_hash() FROM PUBLIC;

DO $$
DECLARE
    m timestamptz;
BEGIN
    FOR m IN SELECT DISTINCT date_trunc('month', occurred_at AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
             FROM audit.event_unpartitioned
    LOOP
        PERFORM audit.ensure_partition(m);
    END LOOP;
    PERFORM audit.ensure_partition(now());
    PERFORM audit.ensure_partition(now() + interval '1 month');
END;
$$;

INSERT INTO audit.event
    (seq, id, occurred_at, actor_user_id, facility_id, action, resource_type, resource_id,
     outcome, ip, request_id, reason, details, prev_hash, hash)
OVERRIDING SYSTEM VALUE
SELECT seq, id, occurred_at, actor_user_id, facility_id, action, resource_type, resource_id,
       outcome, ip, request_id, reason, details, prev_hash, hash
FROM audit.event_unpartitioned
ORDER BY seq;

SELECT setval(pg_get_serial_sequence('audit.event', 'seq'), max(seq))
FROM audit.event
HAVING max(seq) IS NOT NULL;

-- DROP is not blocked by the append-only triggers; the rows live on above.
DROP TABLE audit.event_unpartitioned;
