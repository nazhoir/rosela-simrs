-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Drugs sold to someone without a visit: over the counter, or on a
-- prescription written elsewhere. Paid at once or later, and taken back in
-- part or whole.

CREATE TABLE pharmacy.sale (
    id                uuid PRIMARY KEY,
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    number            text NOT NULL,
    kind              text NOT NULL CHECK (kind IN ('otc', 'outside_prescription')),
    store_id          uuid NOT NULL REFERENCES pharmacy.store (id),
    buyer_name        text NOT NULL,
    buyer_phone       text,
    -- The prescription written elsewhere.
    prescriber        text,
    prescription_no   text,
    prescribed_on     date,
    -- Why a prescription-only drug was sold without one.
    pharmacist_reason text,
    note              text,
    items_total       numeric(18, 2) NOT NULL CHECK (items_total >= 0),
    -- Embalase and tuslah, and what compounding costs.
    service_fee       numeric(12, 2) NOT NULL DEFAULT 0 CHECK (service_fee >= 0),
    compounding_fee   numeric(12, 2) NOT NULL DEFAULT 0 CHECK (compounding_fee >= 0),
    discount          numeric(18, 2) NOT NULL DEFAULT 0 CHECK (discount >= 0),
    total             numeric(18, 2) NOT NULL CHECK (total >= 0),
    -- How it was paid; none while it stays owed.
    method            text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference         text,
    receivable_id     uuid UNIQUE REFERENCES billing.receivable (id),
    sold_by           uuid NOT NULL REFERENCES iam.user_account (id),
    sold_at           timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK (total = items_total + service_fee + compounding_fee - discount),
    CHECK (discount <= items_total),
    CHECK ((method IS NULL) = (receivable_id IS NOT NULL)),
    CHECK (kind = 'otc' OR prescriber IS NOT NULL)
);
CREATE INDEX sale_day ON pharmacy.sale (facility_id, sold_at);

CREATE TABLE pharmacy.sale_item (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    sale_id      uuid NOT NULL REFERENCES pharmacy.sale (id),
    position     smallint NOT NULL,
    drug_id      uuid NOT NULL REFERENCES pharmacy.drug (id),
    drug_name    text NOT NULL,
    unit         text NOT NULL,
    quantity     numeric(12, 2) NOT NULL CHECK (quantity > 0),
    unit_price   numeric(18, 2) NOT NULL CHECK (unit_price >= 0),
    -- Drugs with the same name here are mixed and share one label.
    compound     text,
    -- How to take it, printed on the label.
    instructions text
);
CREATE INDEX sale_item_of ON pharmacy.sale_item (sale_id);

-- What a drug sold was taken from, with what the facility paid for it.
CREATE TABLE pharmacy.sale_batch (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    sale_item_id uuid NOT NULL REFERENCES pharmacy.sale_item (id),
    batch_id     uuid NOT NULL REFERENCES pharmacy.batch (id),
    quantity     numeric(12, 2) NOT NULL CHECK (quantity > 0),
    unit_cost    numeric(18, 2) NOT NULL CHECK (unit_cost >= 0)
);
CREATE INDEX sale_batch_of ON pharmacy.sale_batch (sale_item_id);

CREATE TABLE pharmacy.sale_return (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    sale_id     uuid NOT NULL REFERENCES pharmacy.sale (id),
    reason      text NOT NULL,
    -- What the goods were sold for, less their part of the discount.
    amount      numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- Paid back; the rest came off what was still owed.
    refund      numeric(18, 2) NOT NULL CHECK (refund >= 0),
    method      text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference   text,
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, number),
    CHECK (refund <= amount),
    CHECK ((refund > 0) = (method IS NOT NULL))
);
CREATE INDEX sale_return_of ON pharmacy.sale_return (sale_id);
CREATE INDEX sale_return_day ON pharmacy.sale_return (facility_id, created_at);

CREATE TABLE pharmacy.sale_return_item (
    id            uuid PRIMARY KEY,
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    return_id     uuid NOT NULL REFERENCES pharmacy.sale_return (id),
    sale_batch_id uuid NOT NULL REFERENCES pharmacy.sale_batch (id),
    quantity      numeric(12, 2) NOT NULL CHECK (quantity > 0),
    amount        numeric(18, 2) NOT NULL CHECK (amount >= 0)
);
CREATE INDEX sale_return_item_of ON pharmacy.sale_return_item (return_id);
CREATE INDEX sale_return_item_batch ON pharmacy.sale_return_item (sale_batch_id);

ALTER TABLE pharmacy.stock_movement DROP CONSTRAINT stock_movement_kind_check;
ALTER TABLE pharmacy.stock_movement ADD CONSTRAINT stock_movement_kind_check
    CHECK (kind IN ('receipt', 'transfer_out', 'transfer_in', 'dispense', 'adjustment', 'grant',
                    'issue', 'disposal', 'supplier_return', 'visit_use', 'patient_return', 'sale',
                    'sale_return'));

-- ----- money -----------------------------------------------------------------------------------

ALTER TABLE billing.receivable DROP CONSTRAINT receivable_kind_check;
ALTER TABLE billing.receivable ADD CONSTRAINT receivable_kind_check
    CHECK (kind IN ('invoice', 'service', 'loan', 'drug_sale'));

CREATE OR REPLACE VIEW billing.cash_event WITH (security_invoker = true) AS
    SELECT p.facility_id, p.received_by AS user_id, p.received_at AS at, 'invoice'::text AS source,
           p.method, p.amount - p.deposit_amount - p.receivable_amount AS amount,
           i.number, i.patient_id
    FROM billing.payment p
    JOIN billing.invoice i ON i.id = p.invoice_id
    WHERE i.status = 'paid' AND p.method NOT IN ('deposit', 'receivable')
    UNION ALL
    SELECT d.facility_id, d.created_by, d.created_at, 'deposit', d.method, d.amount, d.number,
           d.patient_id
    FROM billing.deposit d
    WHERE d.method IS NOT NULL
    UNION ALL
    SELECT r.facility_id, r.received_by, r.created_at, 'receivable', r.method, r.amount, r.number,
           v.patient_id
    FROM billing.receivable_payment r
    JOIN billing.receivable v ON v.id = r.receivable_id
    WHERE r.method IS NOT NULL
    UNION ALL
    SELECT y.facility_id, y.paid_by, y.created_at, 'payable', y.method, -y.amount, y.number,
           NULL::uuid
    FROM finance.payable_payment y
    WHERE y.account_id IS NULL AND y.amount > 0
    UNION ALL
    SELECT c.facility_id, c.created_by, c.created_at, 'cash_book', c.method,
           CASE WHEN c.kind = 'income' THEN c.amount ELSE -c.amount END, c.number, NULL::uuid
    FROM finance.cash_entry c
    WHERE c.account_id IS NULL AND c.voided_at IS NULL
    UNION ALL
    SELECT s.facility_id, s.sold_by, s.sold_at, 'drug_sale', s.method, s.total, s.number, NULL::uuid
    FROM pharmacy.sale s
    WHERE s.method IS NOT NULL AND s.total > 0
    UNION ALL
    SELECT t.facility_id, t.created_by, t.created_at, 'drug_sale', t.method, -t.refund, t.number,
           NULL::uuid
    FROM pharmacy.sale_return t
    WHERE t.method IS NOT NULL;

ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check
    CHECK (source IN ('manual', 'invoice', 'invoice_void', 'reversal', 'deposit', 'receivable',
                      'receivable_payment', 'payable', 'payable_change', 'payable_payment',
                      'cash_entry', 'cash_entry_void', 'fee', 'fee_void', 'fee_payment',
                      'fee_payment_void', 'drug_sale', 'drug_sale_return'));

-- ----- rights ----------------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('pharmacy.sale.read', 'View drugs sold without a visit'),
    ('pharmacy.sale.manage', 'Sell drugs without a visit and take them back');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'pharmacy.sale.read' FROM iam.role_permission
WHERE permission_code IN ('pharmacy.prescription.dispense', 'finance.report.read')
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT role_id, 'pharmacy.sale.manage' FROM iam.role_permission
WHERE permission_code = 'pharmacy.prescription.dispense'
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['pharmacy.sale', 'pharmacy.sale_item', 'pharmacy.sale_batch',
                             'pharmacy.sale_return', 'pharmacy.sale_return_item'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT SELECT ON pharmacy.sale, pharmacy.sale_return TO rosela_billing, rosela_finance;
-- What was sold or taken back is never changed.
REVOKE UPDATE ON pharmacy.sale, pharmacy.sale_item, pharmacy.sale_batch, pharmacy.sale_return,
    pharmacy.sale_return_item FROM rosela_pharmacy;
