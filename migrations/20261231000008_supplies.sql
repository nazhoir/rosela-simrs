-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Supplies other than drugs (office, household, kitchen, equipment): items,
-- stock and the papers around them. Purchase proposals and orders are here
-- for drugs too; drugs themselves are received in the pharmacy store, by
-- batch. Every paper is one document with lines, so a request can be
-- followed to its issue and a proposal to its order and receipt.

CREATE SCHEMA supply;

CREATE TABLE supply.item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    domain      text NOT NULL CHECK (domain IN ('general', 'kitchen', 'asset')),
    code        text NOT NULL CHECK (code ~ '^[A-Z0-9][A-Z0-9-]{0,31}$'),
    name        text NOT NULL,
    -- The facility's own grouping: stationery, linen, dry goods.
    kind        text,
    unit        text NOT NULL,
    min_stock   numeric(14, 2) NOT NULL DEFAULT 0 CHECK (min_stock >= 0),
    is_active   boolean NOT NULL DEFAULT true,
    -- Kept with the item; every change is a movement.
    quantity    numeric(14, 2) NOT NULL DEFAULT 0 CHECK (quantity >= 0),
    -- Average purchase price of what is in stock.
    unit_cost   numeric(14, 2) NOT NULL DEFAULT 0 CHECK (unit_cost >= 0),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, domain, code)
);

CREATE TABLE supply.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL,
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, kind, year)
);

CREATE TABLE supply.document (
    id              uuid PRIMARY KEY,
    facility_id     uuid NOT NULL REFERENCES core.facility (id),
    domain          text NOT NULL CHECK (domain IN ('general', 'kitchen', 'asset', 'pharmacy')),
    kind            text NOT NULL CHECK (kind IN (
        -- Asked for and decided on.
        'request', 'proposal', 'order',
        -- Change the stock at once.
        'receipt', 'grant', 'issue', 'supplier_return', 'disposal', 'count')),
    number          text NOT NULL,
    status          text NOT NULL CHECK (status IN (
        'submitted', 'approved', 'rejected', 'open', 'done', 'cancelled')),
    document_date   date NOT NULL,
    -- The unit that asks for or gets the goods.
    unit_id         uuid REFERENCES core.unit (id),
    supplier_id     uuid REFERENCES pharmacy.supplier (id),
    -- The document this one follows: an issue its request, an order its
    -- proposal, a receipt its order.
    source_id       uuid REFERENCES supply.document (id),
    -- The supplier's invoice or the letter of a grant.
    reference_no    text,
    urgent          boolean NOT NULL DEFAULT false,
    note            text,
    created_by      uuid NOT NULL REFERENCES iam.user_account (id),
    created_by_name text NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    decided_by_name text,
    decided_at      timestamptz,
    decision_note   text,
    UNIQUE (facility_id, number),
    CHECK (domain <> 'pharmacy' OR kind IN ('proposal', 'order'))
);
CREATE INDEX document_list ON supply.document (facility_id, domain, kind, document_date);
CREATE INDEX document_source ON supply.document (source_id);

CREATE TABLE supply.line (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    document_id uuid NOT NULL REFERENCES supply.document (id),
    position    smallint NOT NULL,
    item_id     uuid REFERENCES supply.item (id),
    drug_id     uuid REFERENCES pharmacy.drug (id),
    -- Asked for, moved or, in a count, found.
    quantity    numeric(14, 2) NOT NULL CHECK (quantity >= 0),
    -- What was granted of a request or proposal.
    approved    numeric(14, 2) CHECK (approved >= 0),
    -- In stock before a count.
    before      numeric(14, 2),
    unit_cost   numeric(14, 2) NOT NULL DEFAULT 0 CHECK (unit_cost >= 0),
    CHECK ((item_id IS NULL) <> (drug_id IS NULL)),
    UNIQUE (document_id, position)
);
CREATE INDEX line_item ON supply.line (item_id);

CREATE TABLE supply.movement (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    item_id       uuid NOT NULL REFERENCES supply.item (id),
    document_id   uuid NOT NULL REFERENCES supply.document (id),
    quantity      numeric(14, 2) NOT NULL CHECK (quantity <> 0),
    balance_after numeric(14, 2) NOT NULL CHECK (balance_after >= 0),
    unit_cost     numeric(14, 2) NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX movement_item ON supply.movement (item_id, created_at);
CREATE INDEX movement_day ON supply.movement (facility_id, created_at);

INSERT INTO iam.permission (code, description) VALUES
    ('supply.stock.read', 'Read supplies, their stock and documents'),
    ('supply.stock.manage', 'Manage supplies, order, receive, issue and count them'),
    ('supply.request.create', 'Ask for supplies for a unit'),
    ('supply.document.approve', 'Decide on requests and purchase proposals');
INSERT INTO iam.role (id, code, name, is_system) VALUES
    ('01940000-0000-7000-8000-000000000032', 'logistics_officer', 'Petugas logistik', true)
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'supply.stock.read'), ('system_admin', 'supply.stock.manage'),
    ('system_admin', 'supply.request.create'), ('system_admin', 'supply.document.approve'),
    ('facility_admin', 'supply.stock.read'), ('facility_admin', 'supply.stock.manage'),
    ('facility_admin', 'supply.request.create'), ('facility_admin', 'supply.document.approve'),
    ('logistics_officer', 'supply.stock.read'), ('logistics_officer', 'supply.stock.manage'),
    ('logistics_officer', 'supply.request.create'), ('logistics_officer', 'core.facility.read'),
    ('logistics_officer', 'core.unit.read'), ('logistics_officer', 'pharmacy.stock.read'),
    ('logistics_officer', 'pharmacy.drug.read'), ('logistics_officer', 'hr.attendance.record'),
    ('pharmacist', 'supply.stock.read'), ('pharmacist', 'supply.stock.manage'),
    ('nutritionist', 'supply.stock.read'), ('nutritionist', 'supply.stock.manage'),
    ('accountant', 'supply.stock.read'),
    ('nurse', 'supply.request.create'), ('pharmacist', 'supply.request.create'),
    ('nutritionist', 'supply.request.create'), ('lab_analyst', 'supply.request.create'),
    ('radiographer', 'supply.request.create'), ('registration_officer', 'supply.request.create'),
    ('cashier', 'supply.request.create'), ('theatre_nurse', 'supply.request.create')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['item', 'document_counter', 'document', 'line', 'movement'] LOOP
        EXECUTE format('ALTER TABLE supply.%I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('CREATE POLICY facility_scope ON supply.%I
            USING (core.in_facility_scope(facility_id))
            WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'rosela_supply') THEN
        CREATE ROLE rosela_supply NOLOGIN;
    END IF;
EXCEPTION WHEN duplicate_object OR unique_violation THEN
    NULL;
END;
$$;
GRANT USAGE ON SCHEMA supply TO rosela_supply, rosela_readonly;
GRANT SELECT, INSERT, UPDATE ON supply.item, supply.document_counter, supply.document, supply.line
    TO rosela_supply;
-- What moved is never changed.
GRANT SELECT, INSERT ON supply.movement TO rosela_supply;
GRANT SELECT ON ALL TABLES IN SCHEMA supply TO rosela_readonly;
ALTER DEFAULT PRIVILEGES IN SCHEMA supply GRANT SELECT ON TABLES TO rosela_readonly;
GRANT rosela_supply TO rosela_runtime;
