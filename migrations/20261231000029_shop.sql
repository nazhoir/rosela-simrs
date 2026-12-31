-- SPDX-License-Identifier: AGPL-3.0-or-later
-- The shop of the facility: goods sold at the counter to visitors and staff.
-- Its goods are bought, counted and followed like the other supplies; a sale
-- and what comes back are documents of the store that also hold money.

DO $$
DECLARE
    c record;
BEGIN
    -- The shop is one more domain, and has two more kinds of document.
    FOR c IN
        SELECT conrelid::regclass AS t, conname, pg_get_constraintdef(oid) AS def
        FROM pg_constraint
        WHERE (conrelid, conname) IN (
            ('supply.item'::regclass, 'item_domain_check'),
            ('supply.document'::regclass, 'document_domain_check'),
            ('supply.document'::regclass, 'document_kind_check'),
            ('finance.payable'::regclass, 'payable_domain_check'),
            ('billing.receivable'::regclass, 'receivable_kind_check'),
            ('finance.journal'::regclass, 'journal_source_check'))
    LOOP
        EXECUTE format('ALTER TABLE %s DROP CONSTRAINT %I', c.t, c.conname);
        EXECUTE format('ALTER TABLE %s ADD CONSTRAINT %I %s', c.t, c.conname,
            CASE c.conname
                WHEN 'document_kind_check' THEN
                    replace(c.def, '''count''::text',
                            '''count''::text, ''sale''::text, ''sale_return''::text')
                WHEN 'receivable_kind_check' THEN
                    replace(c.def, '''drug_sale''::text', '''drug_sale''::text, ''shop_sale''::text')
                WHEN 'journal_source_check' THEN
                    replace(c.def, '''manual''::text',
                            '''manual''::text, ''shop_sale''::text, ''shop_sale_return''::text')
                ELSE replace(c.def, '''general''::text', '''general''::text, ''shop''::text')
            END);
    END LOOP;
END;
$$;
ALTER TABLE supply.document ADD CONSTRAINT document_sold_in_shop
    CHECK (kind NOT IN ('sale', 'sale_return') OR domain = 'shop');

ALTER TABLE supply.item
    -- Without one, the price follows the average purchase price.
    ADD COLUMN sell_price numeric(14, 2) CHECK (sell_price >= 0);
ALTER TABLE supply.line
    -- What one was sold for.
    ADD COLUMN unit_price numeric(14, 2) CHECK (unit_price >= 0);

CREATE TABLE supply.shop_setting (
    facility_id    uuid PRIMARY KEY REFERENCES core.facility (id),
    -- Added to the average purchase price of goods without a price.
    markup_percent numeric(5, 2) NOT NULL CHECK (markup_percent BETWEEN 0 AND 500),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    updated_by     uuid NOT NULL REFERENCES iam.user_account (id)
);

CREATE TABLE supply.shop_member (
    id               uuid PRIMARY KEY,
    facility_id      uuid NOT NULL REFERENCES core.facility (id),
    code             text NOT NULL,
    name             text NOT NULL,
    phone            text,
    address          text,
    -- Off every sale.
    discount_percent numeric(5, 2) NOT NULL DEFAULT 0 CHECK (discount_percent BETWEEN 0 AND 100),
    is_active        boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (facility_id, code)
);

-- The money of a sale; its goods are the lines of the document.
CREATE TABLE supply.shop_sale (
    document_id   uuid PRIMARY KEY REFERENCES supply.document (id),
    facility_id   uuid NOT NULL REFERENCES core.facility (id),
    member_id     uuid REFERENCES supply.shop_member (id),
    buyer_name    text NOT NULL,
    items_total   numeric(18, 2) NOT NULL CHECK (items_total >= 0),
    discount      numeric(18, 2) NOT NULL DEFAULT 0 CHECK (discount >= 0),
    total         numeric(18, 2) NOT NULL CHECK (total >= 0),
    -- How it was paid; none while it stays owed.
    method        text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference     text,
    receivable_id uuid UNIQUE REFERENCES billing.receivable (id),
    CHECK (total = items_total - discount),
    CHECK ((method IS NULL) = (receivable_id IS NOT NULL))
);
CREATE INDEX shop_sale_member ON supply.shop_sale (member_id);

CREATE TABLE supply.shop_return (
    document_id uuid PRIMARY KEY REFERENCES supply.document (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    sale_id     uuid NOT NULL REFERENCES supply.shop_sale (document_id),
    -- What the goods were sold for, less their part of the discount.
    amount      numeric(18, 2) NOT NULL CHECK (amount >= 0),
    -- Paid back; the rest came off what was still owed.
    refund      numeric(18, 2) NOT NULL CHECK (refund >= 0),
    method      text CHECK (method IN ('cash', 'edc', 'transfer')),
    reference   text,
    CHECK (refund <= amount),
    CHECK ((refund > 0) = (method IS NOT NULL))
);
CREATE INDEX shop_return_of ON supply.shop_return (sale_id);

-- Money taken and given at the shop counts in the shift of whoever did it.
DO $$
BEGIN
    EXECUTE 'CREATE OR REPLACE VIEW billing.cash_event WITH (security_invoker = true) AS '
        || rtrim(pg_get_viewdef('billing.cash_event'::regclass), '; ' || chr(10))
        || ' UNION ALL
            SELECT s.facility_id, d.created_by, d.created_at, ''shop_sale''::text, s.method,
                   s.total, d.number, NULL::uuid
            FROM supply.shop_sale s JOIN supply.document d ON d.id = s.document_id
            WHERE s.method IS NOT NULL AND s.total > 0
            UNION ALL
            SELECT r.facility_id, d.created_by, d.created_at, ''shop_sale''::text, r.method,
                   -r.refund, d.number, NULL::uuid
            FROM supply.shop_return r JOIN supply.document d ON d.id = r.document_id
            WHERE r.method IS NOT NULL';
END;
$$;

-- ----- rights ---------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('shop.sale.read', 'View the sales of the shop'),
    ('shop.sale.manage', 'Sell in the shop and take goods back'),
    ('shop.price.manage', 'Set prices and members of the shop');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('finance.report.read', 'shop.sale.read'),
             ('supply.stock.manage', 'shop.sale.read'),
             ('supply.stock.manage', 'shop.sale.manage'),
             ('supply.stock.manage', 'shop.price.manage')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['supply.shop_setting', 'supply.shop_member', 'supply.shop_sale',
                             'supply.shop_return'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT SELECT, INSERT, UPDATE ON supply.shop_setting, supply.shop_member TO rosela_supply;
-- What was sold is never changed.
GRANT SELECT, INSERT ON supply.shop_sale, supply.shop_return TO rosela_supply;
GRANT USAGE ON SCHEMA supply TO rosela_billing, rosela_finance;
GRANT SELECT ON supply.shop_sale, supply.shop_return TO rosela_billing, rosela_finance;
GRANT SELECT ON supply.document TO rosela_billing, rosela_finance;
