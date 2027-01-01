-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Services of the Ministry of Health beside SATUSEHAT: referrals between
-- facilities (Sisrute) and the beds of a hospital (SIRS Online).

CREATE TABLE integration.kemkes_service (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    service     text NOT NULL CHECK (service IN ('sisrute', 'sirs_online')),
    enabled     boolean NOT NULL DEFAULT false,
    base_url    text NOT NULL,
    -- The code the ministry gave the facility for this service.
    user_code   text NOT NULL,
    -- Encrypted; never returned.
    password    bytea NOT NULL,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, service)
);

-- An outgoing referral that Sisrute knows, with what was sent.
CREATE TABLE integration.sisrute_referral (
    referral_id  uuid PRIMARY KEY REFERENCES visit.referral (id),
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    sent         jsonb NOT NULL,
    sent_at      timestamptz NOT NULL DEFAULT now(),
    sent_by      uuid NOT NULL REFERENCES iam.user_account (id),
    cancelled_at timestamptz,
    cancelled_by uuid REFERENCES iam.user_account (id),
    CHECK ((cancelled_at IS NULL) = (cancelled_by IS NULL))
);

-- What a room is called at SIRS Online and what it was last told.
CREATE TABLE integration.sirs_room (
    room_id     uuid PRIMARY KEY REFERENCES inpatient.room (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    -- Kind of bed there; a room without one is not sent.
    bed_type    text,
    bed_type_name text,
    status      text CHECK (status IN ('pending', 'sent', 'failed', 'deleted')),
    capacity    integer,
    occupied    integer,
    sent_at     timestamptz,
    last_error  text,
    CHECK ((bed_type IS NULL) = (bed_type_name IS NULL))
);
CREATE INDEX sirs_room_facility ON integration.sirs_room (facility_id);

GRANT SELECT ON integration.kemkes_service, integration.sisrute_referral, integration.sirs_room
    TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.kemkes_service', 'integration.sisrute_referral',
                             'integration.sirs_room'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

INSERT INTO iam.permission (code, description) VALUES
    ('integration.kemkes.manage', 'Connect Sisrute and SIRS Online, and match rooms to them');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'integration.kemkes.manage'
FROM iam.role_permission WHERE permission_code = 'integration.bpjs.manage'
ON CONFLICT DO NOTHING;
