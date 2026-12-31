-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What the facility tells patients in the portal, and what patients write
-- back.

CREATE TABLE portal.announcement (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    title       text NOT NULL,
    body        text NOT NULL,
    starts_on   date NOT NULL,
    -- The last day it shows; empty for no end.
    ends_on     date,
    created_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at  timestamptz,
    CHECK (ends_on IS NULL OR ends_on >= starts_on)
);
CREATE INDEX announcement_days ON portal.announcement (facility_id, starts_on DESC)
    WHERE removed_at IS NULL;

CREATE TABLE portal.conversation (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    patient_id  uuid NOT NULL REFERENCES patient.patient (id),
    kind        text NOT NULL CHECK (kind IN ('question', 'complaint', 'suggestion')),
    subject     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    -- The latest message, for lists.
    last_at     timestamptz NOT NULL DEFAULT now(),
    -- True while the patient waits for an answer.
    waiting     boolean NOT NULL DEFAULT true,
    closed_at   timestamptz,
    closed_by   uuid REFERENCES iam.user_account (id),
    CHECK ((closed_at IS NULL) = (closed_by IS NULL))
);
CREATE INDEX conversation_open ON portal.conversation (facility_id, waiting DESC, last_at DESC);
CREATE INDEX conversation_patient ON portal.conversation (patient_id, last_at DESC);

CREATE TABLE portal.message (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    conversation_id uuid NOT NULL REFERENCES portal.conversation (id),
    -- Empty for a message of the patient.
    author_id       uuid REFERENCES iam.user_account (id),
    author_name     text NOT NULL,
    body            text NOT NULL,
    sent_at         timestamptz NOT NULL DEFAULT now(),
    -- When the other side opened it.
    read_at         timestamptz
);
CREATE INDEX message_conversation ON portal.message (conversation_id, sent_at);

-- What was said stays as it was said.
CREATE FUNCTION portal.keep_message() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.body <> OLD.body OR NEW.author_id IS DISTINCT FROM OLD.author_id
        OR NEW.conversation_id <> OLD.conversation_id OR NEW.sent_at <> OLD.sent_at THEN
        RAISE EXCEPTION 'a message cannot be changed' USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER keep_message BEFORE UPDATE ON portal.message
    FOR EACH ROW EXECUTE FUNCTION portal.keep_message();

INSERT INTO iam.permission (code, description) VALUES
    ('portal.message.answer', 'Read and answer messages from the patient portal'),
    ('portal.announcement.manage', 'Write announcements for the patient portal');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('portal.access.manage', 'portal.message.answer'),
             ('portal.access.manage', 'portal.announcement.manage')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

GRANT SELECT, INSERT, UPDATE ON portal.announcement, portal.conversation, portal.message
    TO rosela_portal;
-- Reports count conversations; what was written in them stays out.
GRANT SELECT ON portal.announcement TO rosela_readonly;
GRANT SELECT (id, facility_id, patient_id, kind, created_at, last_at, waiting, closed_at, closed_by)
    ON portal.conversation TO rosela_readonly;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['portal.announcement', 'portal.conversation', 'portal.message'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
