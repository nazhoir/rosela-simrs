-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Updating the installation from the app. It stops every facility's work for
-- a moment, so only the system administrator role has it, and it counts only
-- when held in every active facility.
INSERT INTO iam.permission (code, description) VALUES
    ('core.system.update', 'Update the Rosela installation to a new release');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'core.system.update' FROM iam.role WHERE code = 'system_admin' AND is_system;
