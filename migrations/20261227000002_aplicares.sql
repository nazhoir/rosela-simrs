-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 3: bed availability for BPJS Kesehatan (Aplicares). Every room is
-- registered at BPJS with its class code, its capacity and the beds free
-- now; whenever a bed of the room changes, the worker sends the new
-- numbers through the outbox. A room taken out of use is deleted there.

ALTER TABLE integration.bpjs_setting
    ADD COLUMN aplicares_enabled boolean NOT NULL DEFAULT false,
    ADD COLUMN aplicares_url text,
    -- Encrypted like the VClaim user key; empty means the VClaim one.
    ADD COLUMN aplicares_user_key bytea,
    ADD CONSTRAINT bpjs_setting_aplicares CHECK (NOT aplicares_enabled OR aplicares_url IS NOT NULL);

-- The BPJS class code of each care class, when it differs from the one
-- Rosela assumes (see docs/bpjs.md).
CREATE TABLE integration.aplicares_class (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    care_class  text NOT NULL,
    code        text NOT NULL,
    PRIMARY KEY (facility_id, care_class)
);

-- What BPJS knows of each room.
CREATE TABLE integration.aplicares_room (
    room_id      uuid PRIMARY KEY REFERENCES inpatient.room (id),
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    -- Created at BPJS (bed/create done); later changes use bed/update.
    registered   boolean NOT NULL DEFAULT false,
    -- The class code and room code BPJS has, to delete or move it.
    class_code   text,
    status       text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed', 'deleted')),
    capacity     integer,
    available    integer,
    sent_at      timestamptz,
    last_error   text,
    updated_at   timestamptz NOT NULL DEFAULT now()
);

GRANT SELECT, INSERT, UPDATE ON integration.aplicares_room TO rosela_integration, rosela_inpatient;
GRANT SELECT, INSERT, UPDATE, DELETE ON integration.aplicares_class TO rosela_integration;
GRANT SELECT ON integration.aplicares_class, integration.aplicares_room TO rosela_readonly;
GRANT USAGE ON SCHEMA integration TO rosela_inpatient;
GRANT SELECT ON integration.bpjs_setting TO rosela_inpatient;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.aplicares_class', 'integration.aplicares_room'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
