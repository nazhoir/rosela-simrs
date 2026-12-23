-- SPDX-License-Identifier: AGPL-3.0-or-later
-- User and role management: accounts made by an admin start with a
-- temporary password that must be changed, roles can be made per facility,
-- and password changes are announced to the user.

ALTER TABLE iam.user_account
    ADD COLUMN must_change_password boolean NOT NULL DEFAULT false,
    ADD COLUMN last_login_at timestamptz;

-- System roles (facility_id NULL) exist in every facility; custom roles
-- belong to one facility and are only granted there.
ALTER TABLE iam.role
    ADD COLUMN facility_id uuid REFERENCES core.facility (id),
    ADD COLUMN created_at timestamptz NOT NULL DEFAULT now(),
    ADD CHECK (is_system = (facility_id IS NULL));
CREATE UNIQUE INDEX role_facility_name ON iam.role (facility_id, lower(name)) WHERE facility_id IS NOT NULL;

INSERT INTO iam.permission (code, description) VALUES
    ('iam.role.manage', 'Create and change the roles of a facility');
INSERT INTO iam.role_permission (role_id, permission_code) VALUES
    ('01940000-0000-7000-8000-000000000001', 'iam.role.manage'),
    ('01940000-0000-7000-8000-000000000002', 'iam.role.manage');

ALTER TABLE iam.notification DROP CONSTRAINT notification_kind_check;
ALTER TABLE iam.notification ADD CONSTRAINT notification_kind_check CHECK (kind IN (
    'new_device_login', 'refresh_token_reused', 'account_locked',
    'password_changed', 'password_reset'
));
