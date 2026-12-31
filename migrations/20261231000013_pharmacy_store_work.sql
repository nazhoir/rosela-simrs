-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The work of the pharmacy store beyond receiving and moving: more about
-- each drug, goods given to the facility, handed to a unit, returned to
-- the supplier or destroyed, requests for stock, the check of receipts,
-- and which store serves which unit.

ALTER TABLE pharmacy.drug
    ADD COLUMN kind text NOT NULL DEFAULT 'drug' CHECK (kind IN ('drug', 'supply', 'device')),
    -- Golongan: who may get it and how.
    ADD COLUMN drug_class text CHECK (drug_class IN (
        'otc', 'limited_otc', 'prescription', 'psychotropic', 'narcotic', 'precursor',
        'traditional')),
    ADD COLUMN category text,
    ADD COLUMN manufacturer text,
    -- What it is bought in, such as a box of 100 tablets.
    ADD COLUMN purchase_unit text,
    ADD COLUMN per_purchase numeric(12, 2) NOT NULL DEFAULT 1 CHECK (per_purchase > 0),
    ADD COLUMN high_alert boolean NOT NULL DEFAULT false;

-- The store that dispenses for a unit; units not named here are served by
-- the store that serves outpatients.
CREATE TABLE pharmacy.store_unit (
    unit_id     uuid PRIMARY KEY REFERENCES core.unit (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    store_id    uuid NOT NULL REFERENCES pharmacy.store (id)
);
CREATE INDEX store_unit_store ON pharmacy.store_unit (store_id);

-- A receipt is checked by someone other than who received it.
ALTER TABLE pharmacy.receipt
    ADD COLUMN verified_by uuid REFERENCES iam.user_account (id),
    ADD COLUMN verified_at timestamptz,
    ADD COLUMN verify_note text,
    ADD CONSTRAINT receipt_verified_check CHECK ((verified_by IS NULL) = (verified_at IS NULL));

-- ----- requests ----------------------------------------------------------------------------

CREATE TABLE pharmacy.stock_request (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    number        text NOT NULL,
    -- The store asked.
    store_id      uuid NOT NULL REFERENCES pharmacy.store (id),
    -- Who gets it: another store, or a unit that uses it up.
    to_store_id   uuid REFERENCES pharmacy.store (id),
    unit_id       uuid REFERENCES core.unit (id),
    urgent        boolean NOT NULL DEFAULT false,
    note          text,
    status        text NOT NULL DEFAULT 'submitted'
        CHECK (status IN ('submitted', 'done', 'rejected', 'cancelled')),
    requested_by  uuid NOT NULL REFERENCES iam.user_account (id),
    requested_at  timestamptz NOT NULL DEFAULT now(),
    decided_by    uuid REFERENCES iam.user_account (id),
    decided_at    timestamptz,
    decision_note text,
    UNIQUE (facility_id, number),
    CHECK ((to_store_id IS NULL) <> (unit_id IS NULL)),
    CHECK (to_store_id IS NULL OR to_store_id <> store_id),
    CHECK ((status = 'submitted') = (decided_at IS NULL)),
    CHECK (status <> 'rejected' OR decision_note IS NOT NULL)
);
CREATE INDEX stock_request_list ON pharmacy.stock_request (facility_id, status, requested_at);

CREATE TABLE pharmacy.stock_request_item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    request_id  uuid NOT NULL REFERENCES pharmacy.stock_request (id),
    position    smallint NOT NULL,
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    quantity    numeric(12, 2) NOT NULL CHECK (quantity > 0),
    -- What was handed over; none until the request is dealt with.
    granted     numeric(12, 2) CHECK (granted >= 0)
);
CREATE INDEX stock_request_item_of ON pharmacy.stock_request_item (request_id);
ALTER TABLE pharmacy.transfer
    ADD COLUMN request_id uuid REFERENCES pharmacy.stock_request (id);

-- ----- other documents ---------------------------------------------------------------------

CREATE TABLE pharmacy.stock_document (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    kind        text NOT NULL CHECK (kind IN ('grant', 'issue', 'disposal', 'supplier_return')),
    store_id    uuid NOT NULL REFERENCES pharmacy.store (id),
    -- The unit goods were handed to.
    unit_id     uuid REFERENCES core.unit (id),
    -- Who gave them to the facility.
    party       text,
    -- The receipt that goods go back on.
    receipt_id  uuid REFERENCES pharmacy.receipt (id),
    request_id  uuid REFERENCES pharmacy.stock_request (id),
    reason      text,
    note        text,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK ((kind = 'issue') = (unit_id IS NOT NULL)),
    CHECK ((kind = 'grant') = (party IS NOT NULL)),
    CHECK ((kind = 'supplier_return') = (receipt_id IS NOT NULL)),
    CHECK (kind NOT IN ('disposal', 'supplier_return') OR reason IS NOT NULL)
);
CREATE INDEX stock_document_list ON pharmacy.stock_document (facility_id, created_at);
CREATE INDEX stock_document_receipt ON pharmacy.stock_document (receipt_id);

CREATE TABLE pharmacy.stock_document_item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    document_id uuid NOT NULL REFERENCES pharmacy.stock_document (id),
    batch_id    uuid NOT NULL REFERENCES pharmacy.batch (id),
    drug_id     uuid NOT NULL REFERENCES pharmacy.drug (id),
    quantity    numeric(12, 2) NOT NULL CHECK (quantity > 0),
    unit_cost   numeric(18, 2) NOT NULL CHECK (unit_cost >= 0)
);
CREATE INDEX stock_document_item_of ON pharmacy.stock_document_item (document_id);
CREATE INDEX stock_document_item_batch ON pharmacy.stock_document_item (batch_id);
CREATE INDEX receipt_item_batch ON pharmacy.receipt_item (batch_id);

ALTER TABLE pharmacy.stock_movement DROP CONSTRAINT stock_movement_kind_check;
ALTER TABLE pharmacy.stock_movement ADD CONSTRAINT stock_movement_kind_check
    CHECK (kind IN ('receipt', 'transfer_out', 'transfer_in', 'dispense', 'adjustment', 'grant',
                    'issue', 'disposal', 'supplier_return'));

-- What a unit of a batch cost when it came in last; nothing when it was
-- only ever counted in.
CREATE FUNCTION pharmacy.batch_cost(batch uuid) RETURNS numeric
LANGUAGE sql STABLE AS $$
    SELECT coalesce((
        SELECT x.unit_cost FROM (
            SELECT i.unit_cost, r.received_at AS at
            FROM pharmacy.receipt_item i JOIN pharmacy.receipt r ON r.id = i.receipt_id
            WHERE i.batch_id = batch
            UNION ALL
            SELECT i.unit_cost, d.created_at
            FROM pharmacy.stock_document_item i JOIN pharmacy.stock_document d ON d.id = i.document_id
            WHERE i.batch_id = batch AND d.kind = 'grant'
        ) x ORDER BY x.at DESC LIMIT 1), 0)
$$;

-- ----- rights ----------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('pharmacy.stock.request', 'Ask a pharmacy store for drugs and supplies'),
    ('pharmacy.receipt.verify', 'Check goods another person received');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT role_id, 'pharmacy.stock.request' FROM iam.role_permission
WHERE permission_code = 'supply.request.create'
ON CONFLICT DO NOTHING;
-- Whoever asks for a drug has to find it.
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT role_id, 'pharmacy.drug.read' FROM iam.role_permission
WHERE permission_code = 'supply.request.create'
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT role_id, 'pharmacy.receipt.verify' FROM iam.role_permission
WHERE permission_code = 'pharmacy.stock.manage'
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['pharmacy.store_unit', 'pharmacy.stock_request',
                             'pharmacy.stock_request_item', 'pharmacy.stock_document',
                             'pharmacy.stock_document_item'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT DELETE ON pharmacy.store_unit TO rosela_pharmacy;
REVOKE UPDATE ON pharmacy.stock_document, pharmacy.stock_document_item FROM rosela_pharmacy;
GRANT UPDATE (verified_by, verified_at, verify_note) ON pharmacy.receipt TO rosela_pharmacy;
