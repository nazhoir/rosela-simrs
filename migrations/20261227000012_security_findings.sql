-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Fixes from the security review of the patient portal, the single sign-on
-- provider and the FHIR API.

-- Applications that are not the hospital's own ask the user before they
-- get a code; the user's answer is kept per application.
ALTER TABLE iam.sso_client ADD COLUMN first_party boolean NOT NULL DEFAULT true;
GRANT SELECT (first_party) ON iam.sso_client TO rosela_readonly;

CREATE TABLE iam.sso_consent (
    user_id    uuid NOT NULL REFERENCES iam.user_account (id),
    client_id  uuid NOT NULL REFERENCES iam.sso_client (id),
    scope      text NOT NULL,
    granted_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, client_id)
);

-- Tokens remember the code they came from, so that a code presented twice
-- ends the tokens it already gave.
ALTER TABLE iam.sso_token ADD COLUMN code_digest text;
CREATE INDEX sso_token_code ON iam.sso_token (code_digest);

-- Telephone numbers and addresses of patients go only to parties that
-- were given them.
ALTER TABLE fhir.client ADD COLUMN include_contact boolean NOT NULL DEFAULT false;
GRANT SELECT (include_contact) ON fhir.client TO rosela_readonly;
