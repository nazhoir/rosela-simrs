-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The office: the archive of letters that came in and went out, and the car
-- park.

CREATE SCHEMA office;

CREATE TABLE office.letter (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    direction      text NOT NULL CHECK (direction IN ('incoming', 'outgoing')),
    -- The number in the register of the facility.
    number         text NOT NULL,
    -- The number on the letter itself.
    letter_no      text NOT NULL,
    letter_on      date NOT NULL,
    -- When it came in or was sent.
    handled_on     date NOT NULL,
    sender         text NOT NULL,
    recipient      text NOT NULL,
    subject        text NOT NULL,
    classification text,
    secrecy        text NOT NULL CHECK (secrecy IN ('ordinary', 'restricted', 'confidential')),
    urgency        text NOT NULL CHECK (urgency IN ('normal', 'soon', 'immediate')),
    attachments    text,
    copies_to      text,
    reply_by       date,
    replied_on     date,
    -- The letter that answers this one.
    reply_id       uuid REFERENCES office.letter (id),
    room           text,
    cabinet        text,
    shelf          text,
    folder         text,
    status         text NOT NULL DEFAULT 'new' CHECK (status IN ('new', 'in_progress', 'done')),
    note           text,
    content        bytea,
    media_type     text,
    sha256         text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    remove_reason  text,
    UNIQUE (facility_id, number),
    CHECK ((content IS NULL) = (media_type IS NULL)),
    CHECK (reply_id IS NULL OR replied_on IS NOT NULL),
    CHECK ((removed_at IS NULL) = (remove_reason IS NULL))
);
CREATE INDEX letter_day ON office.letter (facility_id, direction, handled_on DESC);

CREATE TABLE office.parking_rate (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    unit        text NOT NULL CHECK (unit IN ('hour', 'day')),
    price       numeric(18, 2) NOT NULL CHECK (price >= 0),
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX parking_rate_name ON office.parking_rate (facility_id, lower(name));

-- Cards that are handed out and come back, with the barcode printed on them.
CREATE TABLE office.parking_card (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    barcode     text NOT NULL,
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX parking_card_number ON office.parking_card (facility_id, lower(number));
CREATE UNIQUE INDEX parking_card_barcode ON office.parking_card (facility_id, lower(barcode));

CREATE TABLE office.parking_stay (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    card_id     uuid REFERENCES office.parking_card (id),
    plate       text NOT NULL,
    rate_id     uuid NOT NULL REFERENCES office.parking_rate (id),
    -- As they were when the vehicle came in.
    unit        text NOT NULL,
    price       numeric(18, 2) NOT NULL,
    entered_at  timestamptz NOT NULL DEFAULT now(),
    entered_by  uuid NOT NULL REFERENCES iam.user_account (id),
    left_at     timestamptz,
    left_by     uuid REFERENCES iam.user_account (id),
    units       integer,
    amount      numeric(18, 2),
    note        text,
    UNIQUE (facility_id, number),
    CHECK ((left_at IS NULL) = (amount IS NULL)),
    CHECK (left_at IS NULL OR left_at >= entered_at)
);
CREATE INDEX parking_stay_time ON office.parking_stay (facility_id, entered_at DESC);
CREATE UNIQUE INDEX parking_card_once ON office.parking_stay (card_id) WHERE left_at IS NULL;
CREATE UNIQUE INDEX parking_plate_once ON office.parking_stay (facility_id, plate)
    WHERE left_at IS NULL;

INSERT INTO iam.permission (code, description) VALUES
    ('office.letter.read', 'View the letter archive, except confidential letters'),
    ('office.letter.manage', 'Register incoming and outgoing letters'),
    ('office.parking.manage', 'Let vehicles in and out of the car park and set its rates');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('core.employee.manage', 'office.letter.read'),
             ('core.employee.manage', 'office.letter.manage'),
             ('core.employee.manage', 'office.parking.manage')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['office.letter', 'office.parking_rate', 'office.parking_card',
                             'office.parking_stay'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_office') THEN
        CREATE ROLE rosela_office NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA office TO rosela_office, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON ALL TABLES IN SCHEMA office TO rosela_office;
ALTER DEFAULT PRIVILEGES IN SCHEMA office GRANT SELECT, INSERT, UPDATE ON TABLES TO rosela_office;
GRANT rosela_office TO rosela_runtime;
-- What letters say is not for reports.
GRANT SELECT ON office.parking_rate, office.parking_card, office.parking_stay TO rosela_readonly;
