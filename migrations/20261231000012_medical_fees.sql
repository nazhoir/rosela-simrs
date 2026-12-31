-- SPDX-License-Identifier: AGPL-3.0-or-later
-- Medical service fees: how a tariff is shared between the facility, the
-- people who do the work and others, who did the work on each invoice line,
-- the shares of paid invoices, and what was paid out of them. Also prices
-- of a tariff that differ per payer or care class.

-- ----- tariffs ---------------------------------------------------------------------------

-- What each part gets of the tariff's amount; the facility keeps the rest.
CREATE TABLE core.tariff_share (
    tariff_id   uuid NOT NULL REFERENCES core.tariff (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    part        text NOT NULL CHECK (part IN (
        'doctor', 'nurse', 'anaesthetist', 'referral', 'consumables', 'management', 'partner')),
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    PRIMARY KEY (tariff_id, part)
);

-- A price that differs for a payer, a care class or both. The most precise
-- one counts, a payer's before a class's; without one, the tariff's amount.
CREATE TABLE core.tariff_price (
    id          uuid PRIMARY KEY,
    tariff_id   uuid NOT NULL REFERENCES core.tariff (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    payer       text CHECK (payer IN ('self_pay', 'bpjs')),
    care_class  text,
    amount      numeric(18, 2) NOT NULL CHECK (amount >= 0),
    CHECK (payer IS NOT NULL OR care_class IS NOT NULL),
    UNIQUE NULLS NOT DISTINCT (tariff_id, payer, care_class)
);

-- ----- who did the work ------------------------------------------------------------------

-- The employee behind a user account of a facility.
CREATE FUNCTION iam.employee_of(facility uuid, account uuid) RETURNS uuid
LANGUAGE sql STABLE AS $$
    SELECT employee_id FROM iam.user_employee WHERE facility_id = facility AND user_id = account
$$;

ALTER TABLE emr.procedure
    ADD COLUMN doctor_id uuid REFERENCES core.employee (id),
    -- The nurse, midwife or other staff who did it or assisted.
    ADD COLUMN nurse_id uuid REFERENCES core.employee (id);

ALTER TABLE billing.invoice_line
    ADD COLUMN tariff_id uuid REFERENCES core.tariff (id),
    ADD COLUMN doctor_id uuid REFERENCES core.employee (id),
    ADD COLUMN nurse_id uuid REFERENCES core.employee (id),
    ADD COLUMN anaesthetist_id uuid REFERENCES core.employee (id),
    -- The doctor who asked for an examination or sent the patient in.
    ADD COLUMN referrer_id uuid REFERENCES core.employee (id);

-- ----- fees ------------------------------------------------------------------------------

CREATE TABLE finance.fee_payment (
    id           uuid PRIMARY KEY,
    facility_id  uuid NOT NULL REFERENCES core.facility (id),
    number       text NOT NULL,
    employee_id  uuid NOT NULL REFERENCES core.employee (id),
    -- The days whose fees it pays.
    period_from  date NOT NULL,
    period_to    date NOT NULL,
    paid_on      date NOT NULL,
    gross        numeric(18, 2) NOT NULL CHECK (gross > 0),
    -- Income tax the facility keeps back and pays for the employee.
    tax          numeric(18, 2) NOT NULL DEFAULT 0 CHECK (tax >= 0),
    method       text NOT NULL CHECK (method IN ('cash', 'transfer')),
    -- The account it went through; none for that of the method's rule.
    account_id   uuid REFERENCES finance.account (id),
    reference    text,
    note         text,
    paid_by      uuid NOT NULL REFERENCES iam.user_account (id),
    created_at   timestamptz NOT NULL DEFAULT now(),
    voided_by    uuid REFERENCES iam.user_account (id),
    voided_at    timestamptz,
    void_reason  text,
    UNIQUE (facility_id, number),
    CHECK (period_from <= period_to),
    CHECK (tax < gross),
    CHECK ((voided_at IS NULL) = (voided_by IS NULL)),
    CHECK ((voided_at IS NULL) = (void_reason IS NULL))
);
CREATE INDEX fee_payment_day ON finance.fee_payment (facility_id, paid_on);

-- The shares of a paid invoice line. A share below zero takes back one that
-- was paid out before its invoice was voided.
CREATE TABLE billing.fee (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    invoice_id  uuid NOT NULL REFERENCES billing.invoice (id),
    line_id     uuid NOT NULL REFERENCES billing.invoice_line (id),
    fee_date    date NOT NULL,
    part        text NOT NULL CHECK (part IN (
        'facility', 'doctor', 'nurse', 'anaesthetist', 'referral', 'consumables', 'management',
        'partner')),
    -- Whose it is, for a personal share; none until someone is named.
    employee_id uuid REFERENCES core.employee (id),
    amount      numeric(18, 2) NOT NULL CHECK (amount <> 0),
    payment_id  uuid REFERENCES finance.fee_payment (id),
    voided_at   timestamptz,
    CHECK (employee_id IS NULL OR part IN ('doctor', 'nurse', 'anaesthetist', 'referral'))
);
CREATE INDEX fee_day ON billing.fee (facility_id, fee_date) WHERE voided_at IS NULL;
CREATE INDEX fee_unpaid ON billing.fee (facility_id, employee_id, fee_date)
    WHERE payment_id IS NULL AND voided_at IS NULL;
CREATE INDEX fee_invoice ON billing.fee (invoice_id);
CREATE INDEX fee_payment_of ON billing.fee (payment_id);

-- Fees paid from the drawer belong to the shift too.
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
    SELECT g.facility_id, g.paid_by, g.created_at, 'fee', g.method, g.tax - g.gross, g.number,
           NULL::uuid
    FROM finance.fee_payment g
    WHERE g.account_id IS NULL AND g.voided_at IS NULL;

ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check
    CHECK (source IN ('manual', 'invoice', 'invoice_void', 'reversal', 'deposit', 'receivable',
                      'receivable_payment', 'payable', 'payable_change', 'payable_payment',
                      'cash_entry', 'cash_entry_void', 'fee', 'fee_void', 'fee_payment',
                      'fee_payment_void'));

-- ----- rights ----------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('finance.fee.read', 'View medical service fees and what was paid of them'),
    ('finance.fee.manage', 'Name who earned a fee and pay fees out'),
    ('emr.procedure.write', 'Record procedures of a visit and who did them');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT r.id, p.code
FROM iam.role r
JOIN (VALUES
    ('system_admin', 'finance.fee.read'), ('system_admin', 'finance.fee.manage'),
    ('facility_admin', 'finance.fee.read'),
    ('accountant', 'finance.fee.read'), ('accountant', 'finance.fee.manage'),
    -- To name whose a fee is.
    ('accountant', 'core.employee.read'),
    -- Nurses do procedures too, and pick what they cost.
    ('nurse', 'emr.procedure.write'), ('nurse', 'core.tariff.read')
) AS p (role, code) ON p.role = r.code
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT role_id, 'emr.procedure.write' FROM iam.role_permission
WHERE permission_code = 'emr.diagnosis.write'
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['core.tariff_share', 'core.tariff_price', 'billing.fee',
                             'finance.fee_payment'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT SELECT ON core.tariff_share, core.tariff_price TO rosela_billing;
GRANT SELECT ON finance.fee_payment TO rosela_billing;
GRANT SELECT, UPDATE ON billing.fee TO rosela_finance;
