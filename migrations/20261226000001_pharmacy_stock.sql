-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Phase 2: the pharmacy store and its stock. Drugs come in by batch with an
-- expiry date (penerimaan), move between stores (mutasi), are counted
-- (stok opname) and leave at the outpatient handover. Every change is a
-- row in the stock ledger (kartu stok), which is never changed or deleted;
-- pharmacy.stock holds the running balance per store and batch.

-- A store is the central warehouse (gudang) or a dispensing depot (depo).
-- At most one store per facility serves the outpatient pharmacy; while a
-- facility has none, handover does not touch stock, as in phase 1.
CREATE TABLE pharmacy.store (
    id                 uuid PRIMARY KEY,
    facility_id        uuid NOT NULL REFERENCES core.facility (id),
    code               text NOT NULL,
    name               text NOT NULL,
    kind               text NOT NULL CHECK (kind IN ('warehouse', 'dispensary')),
    serves_outpatient  boolean NOT NULL DEFAULT false,
    is_active          boolean NOT NULL DEFAULT true,
    created_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code),
    CHECK (NOT serves_outpatient OR is_active)
);
CREATE UNIQUE INDEX store_one_outpatient ON pharmacy.store (facility_id) WHERE serves_outpatient;

CREATE TABLE pharmacy.supplier (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    code        text NOT NULL,
    name        text NOT NULL,
    phone       text,
    address     text,
    is_active   boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- Below this quantity across all stores the drug shows as low.
ALTER TABLE pharmacy.drug ADD COLUMN min_stock numeric(12, 2) NOT NULL DEFAULT 0
    CHECK (min_stock >= 0);

-- One production batch of a drug, as printed on the pack.
CREATE TABLE pharmacy.batch (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    batch_no    text NOT NULL,
    expiry_date date NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, drug_id, batch_no, expiry_date)
);

CREATE TABLE pharmacy.stock (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    store_id    uuid NOT NULL REFERENCES pharmacy.store (id),
    batch_id    uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    quantity    numeric(12, 2) NOT NULL CHECK (quantity >= 0),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (store_id, batch_id)
);
CREATE INDEX stock_drug ON pharmacy.stock (facility_id, drug_id);

-- Goods received from a supplier, with the invoice they came with.
CREATE TABLE pharmacy.receipt (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    store_id     uuid NOT NULL REFERENCES pharmacy.store (id),
    supplier_id  uuid NOT NULL REFERENCES pharmacy.supplier (id),
    invoice_no   text NOT NULL,
    invoice_date date NOT NULL,
    note         text,
    received_by  uuid NOT NULL REFERENCES iam.user_account (id),
    received_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);

CREATE TABLE pharmacy.receipt_item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    receipt_id  uuid NOT NULL REFERENCES pharmacy.receipt (id),
    batch_id    uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    quantity    numeric(12, 2) NOT NULL CHECK (quantity > 0),
    -- Purchase price per unit, before the facility's sale price.
    unit_cost   numeric(18, 2) NOT NULL CHECK (unit_cost >= 0)
);
CREATE INDEX receipt_item_receipt ON pharmacy.receipt_item (receipt_id);

-- Drugs moved from one store to another, sent and received at once.
CREATE TABLE pharmacy.transfer (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    number        text NOT NULL,
    from_store_id uuid NOT NULL REFERENCES pharmacy.store (id),
    to_store_id   uuid NOT NULL REFERENCES pharmacy.store (id),
    note          text,
    created_by    uuid NOT NULL REFERENCES iam.user_account (id),
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK (from_store_id <> to_store_id)
);

CREATE TABLE pharmacy.transfer_item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    transfer_id uuid NOT NULL REFERENCES pharmacy.transfer (id),
    batch_id    uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    quantity    numeric(12, 2) NOT NULL CHECK (quantity > 0)
);
CREATE INDEX transfer_item_transfer ON pharmacy.transfer_item (transfer_id);

-- A stock count (stok opname) of some batches of one store. Each line keeps
-- what the system held and what was counted; the difference is booked as
-- an adjustment when the count is posted.
CREATE TABLE pharmacy.stock_count (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    store_id    uuid NOT NULL REFERENCES pharmacy.store (id),
    note        text,
    counted_by  uuid NOT NULL REFERENCES iam.user_account (id),
    posted_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number)
);

CREATE TABLE pharmacy.stock_count_item (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    stock_count_id uuid NOT NULL REFERENCES pharmacy.stock_count (id),
    batch_id       uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id        uuid NOT NULL REFERENCES pharmacy.drug (id),
    system_qty     numeric(12, 2) NOT NULL CHECK (system_qty >= 0),
    counted_qty    numeric(12, 2) NOT NULL CHECK (counted_qty >= 0),
    -- Required when the count differs: damaged, expired, lost.
    reason         text,
    CHECK (system_qty = counted_qty OR reason IS NOT NULL)
);
CREATE INDEX stock_count_item_count ON pharmacy.stock_count_item (stock_count_id);

-- The stock ledger (kartu stok). quantity is signed: in is positive.
CREATE TABLE pharmacy.stock_movement (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    store_id       uuid NOT NULL REFERENCES pharmacy.store (id),
    batch_id       uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id        uuid NOT NULL REFERENCES pharmacy.drug (id),
    kind           text NOT NULL
        CHECK (kind IN ('receipt', 'transfer_out', 'transfer_in', 'dispense', 'adjustment')),
    quantity       numeric(12, 2) NOT NULL CHECK (quantity <> 0),
    balance_after  numeric(12, 2) NOT NULL CHECK (balance_after >= 0),
    -- The receipt, transfer, stock count or dispense it came from.
    reference_id   uuid NOT NULL,
    reference_no   text NOT NULL,
    created_by     uuid NOT NULL REFERENCES iam.user_account (id),
    created_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX stock_movement_card ON pharmacy.stock_movement (facility_id, store_id, drug_id, created_at);

-- Document numbers per facility, kind and year: PB-2026-000001.
CREATE TABLE pharmacy.document_counter (
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    kind        text NOT NULL,
    year        integer NOT NULL,
    last_value  integer NOT NULL,
    PRIMARY KEY (facility_id, kind, year)
);

-- Which batches each dispensed item was taken from, first expiry first.
CREATE TABLE pharmacy.dispense_batch (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    dispense_item_id uuid NOT NULL REFERENCES pharmacy.dispense_item (id),
    store_id         uuid NOT NULL REFERENCES pharmacy.store (id),
    batch_id         uuid NOT NULL REFERENCES pharmacy.batch (id),
    quantity         numeric(12, 2) NOT NULL CHECK (quantity > 0)
);
CREATE INDEX dispense_batch_item ON pharmacy.dispense_batch (dispense_item_id);

-- The ledger and the documents behind it are append only.
REVOKE UPDATE ON pharmacy.stock_movement, pharmacy.receipt, pharmacy.receipt_item,
    pharmacy.transfer, pharmacy.transfer_item, pharmacy.stock_count,
    pharmacy.stock_count_item, pharmacy.dispense_batch FROM rosela_pharmacy;

INSERT INTO iam.permission (code, description) VALUES
    ('pharmacy.stock.read', 'View pharmacy stores, stock and the stock ledger'),
    ('pharmacy.stock.manage', 'Receive, transfer and count stock; set up stores and suppliers');

INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'pharmacy.stock.read'), ('system_admin', 'pharmacy.stock.manage'),
    ('facility_admin', 'pharmacy.stock.read'), ('facility_admin', 'pharmacy.stock.manage'),
    ('pharmacist', 'pharmacy.stock.read'), ('pharmacist', 'pharmacy.stock.manage'),
    ('doctor', 'pharmacy.stock.read')
) AS g (role_code, code) ON g.role_code = r.code
JOIN iam.permission p ON p.code = g.code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'pharmacy.store', 'pharmacy.supplier', 'pharmacy.batch', 'pharmacy.stock',
        'pharmacy.receipt', 'pharmacy.receipt_item', 'pharmacy.transfer', 'pharmacy.transfer_item',
        'pharmacy.stock_count', 'pharmacy.stock_count_item', 'pharmacy.stock_movement',
        'pharmacy.document_counter', 'pharmacy.dispense_batch'
    ] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
