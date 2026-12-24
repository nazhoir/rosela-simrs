-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: which employee a user account is, per facility. A doctor who
-- works in two facilities of one installation has an employee record in
-- each. The mobile app's round list ("my patients") and the author of a
-- CPPT note come from this link. It replaces the single
-- iam.user_account.employee_id, which was never set through the API.

CREATE TABLE iam.user_employee (
    user_id     uuid NOT NULL REFERENCES iam.user_account (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    employee_id uuid NOT NULL UNIQUE REFERENCES core.employee (id),
    linked_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, facility_id)
);
GRANT SELECT, INSERT, UPDATE, DELETE ON iam.user_employee TO rosela_iam;

INSERT INTO iam.user_employee (user_id, facility_id, employee_id)
SELECT u.id, e.facility_id, e.id
FROM iam.user_account u
JOIN core.employee e ON e.id = u.employee_id;

ALTER TABLE iam.user_account DROP COLUMN employee_id;
