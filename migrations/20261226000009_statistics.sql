-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: basic statistics of a facility (visits, patients, diagnoses,
-- the emergency department, orders and receipts), computed from the
-- records on request. No new data is stored.

INSERT INTO iam.permission (code, description) VALUES
    ('report.statistics.read', 'View the facility''s basic statistics');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, 'report.statistics.read'
FROM iam.role r
WHERE r.code IN ('system_admin', 'facility_admin')
ON CONFLICT DO NOTHING;
