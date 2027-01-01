-- SPDX-License-Identifier: AGPL-3.0-or-later
-- More of BPJS: letters made there for a visit (order letter for admission,
-- outgoing referral, special referral, back-referral programme), and the
-- connections beside VClaim.

-- What BPJS issued for a visit besides the SEP and the control letter.
CREATE TABLE integration.bpjs_letter (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    visit_id      uuid NOT NULL REFERENCES visit.visit (id),
    kind          text NOT NULL CHECK (kind IN ('admission_order', 'referral', 'special_referral',
                                                'back_referral')),
    -- The number BPJS gave.
    number        text NOT NULL,
    card_number   text NOT NULL,
    -- The day it is for.
    planned_date  date,
    -- Shape: rosela_domain::bpjs::LetterContent.
    content       jsonb NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    deleted_at    timestamptz,
    deleted_by    uuid REFERENCES iam.user_account (id),
    delete_reason text,
    CHECK ((deleted_at IS NULL) = (delete_reason IS NULL)),
    UNIQUE (facility_id, kind, number)
);
CREATE INDEX bpjs_letter_visit ON integration.bpjs_letter (visit_id);

-- Gateways with an address and a user key of their own. The consumer id and
-- the secret are those of VClaim unless given here.
CREATE TABLE integration.bpjs_service (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    service     text NOT NULL CHECK (service IN ('icare', 'pcare', 'pharmacy')),
    enabled     boolean NOT NULL DEFAULT false,
    base_url    text NOT NULL,
    cons_id     text,
    -- Encrypted like the VClaim secret; never returned.
    secret      bytea,
    user_key    bytea NOT NULL,
    -- PCare signs in as a user of the facility.
    username    text,
    password    bytea,
    -- The facility's code there, when it differs from the VClaim one.
    ppk_code    text,
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, service)
);

GRANT SELECT ON integration.bpjs_letter, integration.bpjs_service TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.bpjs_letter', 'integration.bpjs_service'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
