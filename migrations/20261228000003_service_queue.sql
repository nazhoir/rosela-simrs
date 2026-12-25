-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Queue numbers of service units (cashier, pharmacy, laboratory): a ticket
-- taken at a kiosk or given by staff, called to a counter and served. The
-- numbers count per unit and day in visit.queue_counter, like the
-- polyclinic queue. A ticket may belong to a visit; it never holds more
-- of the patient than that link.

CREATE TABLE visit.service_ticket (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    unit_id        uuid NOT NULL REFERENCES core.unit (id),
    ticket_date    date NOT NULL,
    number         integer NOT NULL,
    code           text NOT NULL,
    visit_id       uuid REFERENCES visit.visit (id),
    status         text NOT NULL DEFAULT 'waiting'
        CHECK (status IN ('waiting', 'called', 'served', 'skipped')),
    -- The counter it was called to, for example "2" (Loket 2).
    counter        text CHECK (char_length(counter) BETWEEN 1 AND 10),
    call_count     integer NOT NULL DEFAULT 0,
    source         text NOT NULL CHECK (source IN ('kiosk', 'staff')),
    issued_by      uuid REFERENCES iam.user_account (id),
    issued_device  uuid REFERENCES iam.device (id),
    issued_at      timestamptz NOT NULL DEFAULT now(),
    called_at      timestamptz,
    called_by      uuid REFERENCES iam.user_account (id),
    served_at      timestamptz,
    UNIQUE (facility_id, unit_id, ticket_date, number)
);
CREATE INDEX service_ticket_day ON visit.service_ticket (facility_id, ticket_date, unit_id, number);

ALTER TABLE visit.service_ticket ENABLE ROW LEVEL SECURITY;
CREATE POLICY facility_scope ON visit.service_ticket
    USING (core.in_facility_scope(facility_id))
    WITH CHECK (core.in_facility_scope(facility_id));

INSERT INTO iam.permission (code, description) VALUES
    ('visit.ticket.manage', 'Give, call and finish queue numbers of the cashier, pharmacy and laboratory');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, 'visit.ticket.manage'
FROM iam.role r
WHERE r.code IN ('system_admin', 'facility_admin', 'cashier', 'pharmacist', 'lab_analyst');
