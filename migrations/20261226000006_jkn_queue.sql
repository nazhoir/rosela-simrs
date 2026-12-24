-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: the Mobile JKN online queue (Antrean Online). Two directions:
--
-- * Rosela tells BPJS about each JKN outpatient visit (antrean/add once
--   the SEP is issued) and its steps (task ids 3 to 7: admission done,
--   doctor starts, doctor finishes, pharmacy starts, medicine handed
--   over), through the outbox.
-- * Mobile JKN calls Rosela to see the queue of a doctor, take a queue
--   number for a day, see how many are ahead, cancel, and check in. These
--   calls sign in with a user name and password the facility gives BPJS.

ALTER TABLE integration.bpjs_setting
    ADD COLUMN antrean_enabled boolean NOT NULL DEFAULT false,
    ADD COLUMN antrean_url text,
    -- Encrypted like the VClaim user key.
    ADD COLUMN antrean_user_key bytea,
    -- Credentials Mobile JKN uses to call Rosela; the password is an
    -- Argon2id hash.
    ADD COLUMN ws_username text,
    ADD COLUMN ws_password_hash text,
    ADD CONSTRAINT bpjs_setting_antrean CHECK (
        NOT antrean_enabled OR (antrean_url IS NOT NULL AND antrean_user_key IS NOT NULL));

ALTER TABLE visit.visit DROP CONSTRAINT visit_source_check;
ALTER TABLE visit.visit ADD CONSTRAINT visit_source_check
    CHECK (source IN ('desk', 'kiosk', 'mobile_jkn'));

CREATE TABLE integration.jkn_queue (
    visit_id        uuid PRIMARY KEY REFERENCES visit.visit (id),
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    -- The booking code BPJS and the patient know the visit by.
    booking_code    text NOT NULL,
    -- Who made the booking: Rosela at the desk, or Mobile JKN.
    origin          text NOT NULL CHECK (origin IN ('rosela', 'mobile_jkn')),
    status          text NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'added', 'failed', 'cancelled')),
    card_number     text,
    nik             text,
    phone           text,
    referral_number text,
    -- jeniskunjungan: 1 primary referral, 2 internal referral, 3 control,
    -- 4 referral from another hospital.
    visit_kind      smallint NOT NULL CHECK (visit_kind BETWEEN 1 AND 4),
    -- The highest task id queued and the highest one BPJS accepted.
    last_task       smallint NOT NULL DEFAULT 0,
    sent_task       smallint NOT NULL DEFAULT 0,
    problem         text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, booking_code)
);

DO $$
BEGIN
    ALTER TABLE integration.jkn_queue ENABLE ROW LEVEL SECURITY;
    CREATE POLICY facility_scope ON integration.jkn_queue
        USING (core.in_facility_scope(facility_id))
        WITH CHECK (core.in_facility_scope(facility_id));
END;
$$;
