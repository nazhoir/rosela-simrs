-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Mandiri Inhealth: guarantee letters (SJP), the codes it uses for what the
-- facility has, and the bill of a visit in those codes.

CREATE TABLE integration.inhealth_setting (
    facility_id   uuid PRIMARY KEY REFERENCES core.facility (id),
    enabled       boolean NOT NULL DEFAULT false,
    base_url      text NOT NULL,
    provider_code text NOT NULL,
    -- Encrypted; never returned.
    token         bytea NOT NULL,
    updated_at    timestamptz NOT NULL DEFAULT now(),
    updated_by    uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE integration.inhealth_code (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL CHECK (kind IN ('polyclinic', 'doctor', 'tariff')),
    local_id    uuid NOT NULL,
    code        text NOT NULL,
    name        text,
    -- What was agreed with the insurer, when it is not the facility's tariff.
    price       numeric(18, 2) CHECK (price >= 0),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    updated_by  uuid NOT NULL REFERENCES iam.user_account (id),
    PRIMARY KEY (facility_id, kind, local_id),
    CHECK (price IS NULL OR kind = 'tariff')
);

CREATE TABLE integration.inhealth_letter (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    visit_id           uuid NOT NULL REFERENCES visit.visit (id),
    number             text NOT NULL,
    care               text NOT NULL CHECK (care IN (
        'primary_outpatient', 'primary_inpatient', 'referred_outpatient', 'referred_inpatient')),
    card_number        text NOT NULL,
    member_name        text NOT NULL,
    served_on          date NOT NULL,
    polyclinic_code    text NOT NULL,
    referral_number    text,
    referral_provider  text,
    referred_on        date,
    diagnosis_code     text NOT NULL,
    second_diagnosis   text,
    class_code         text NOT NULL,
    room_service_code  text,
    accident           text NOT NULL CHECK (accident IN ('none', 'work', 'traffic')),
    note               text,
    -- As the insurer answered.
    plan               text,
    company            text,
    created_at         timestamptz NOT NULL DEFAULT now(),
    created_by         uuid NOT NULL REFERENCES iam.user_account (id),
    deleted_at         timestamptz,
    deleted_by         uuid REFERENCES iam.user_account (id),
    delete_reason      text,
    CHECK ((deleted_at IS NULL) = (delete_reason IS NULL))
);
CREATE UNIQUE INDEX inhealth_letter_once ON integration.inhealth_letter (visit_id)
    WHERE deleted_at IS NULL;
CREATE INDEX inhealth_letter_day ON integration.inhealth_letter (facility_id, served_on);

GRANT SELECT ON integration.inhealth_setting, integration.inhealth_code,
    integration.inhealth_letter TO rosela_integration;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['integration.inhealth_setting', 'integration.inhealth_code',
                             'integration.inhealth_letter'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

INSERT INTO iam.permission (code, description) VALUES
    ('integration.inhealth.manage', 'Connect Mandiri Inhealth and match its codes'),
    ('inhealth.letter.manage', 'Check Inhealth members, issue guarantee letters and see their bills');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, n.code
FROM iam.role_permission p
JOIN (VALUES ('integration.bpjs.manage', 'integration.inhealth.manage'),
             ('bpjs.sep.manage', 'inhealth.letter.manage')) AS n (has, code)
    ON n.has = p.permission_code
ON CONFLICT DO NOTHING;
