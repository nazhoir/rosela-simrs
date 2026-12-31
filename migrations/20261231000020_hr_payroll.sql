-- SPDX-License-Identifier: AGPL-3.0-or-later
-- What is kept of an employee besides the name, and the monthly payroll.

CREATE TABLE hr.profile (
    employee_id       uuid PRIMARY KEY REFERENCES core.employee (id),
    facility_id       uuid NOT NULL REFERENCES core.facility (id),
    birth_place       text,
    birth_date        date,
    sex               text CHECK (sex IN ('male', 'female')),
    phone             text,
    email             text,
    address           text,
    education         text CHECK (education IN ('primary', 'junior_high', 'senior_high', 'diploma',
                                                'bachelor', 'profession', 'master', 'specialist',
                                                'doctorate')),
    -- Where they work and as what, in the words of the facility.
    unit_id           uuid REFERENCES core.unit (id),
    division          text,
    position          text,
    position_group    text,
    position_level    text,
    employment        text CHECK (employment IN ('permanent', 'contract', 'honorary', 'part_time',
                                                 'outsourced', 'internship')),
    -- Single or married with up to three dependants, as income tax counts.
    tax_status        text CHECK (tax_status IN ('tk0', 'tk1', 'tk2', 'tk3', 'k0', 'k1', 'k2',
                                                 'k3')),
    risk_group        text,
    emergency_group   text,
    joined_on         date,
    left_on           date,
    registration_no   text,
    registration_until date,
    licence_no        text,
    licence_until     date,
    note              text,
    updated_at        timestamptz NOT NULL DEFAULT now(),
    updated_by        uuid NOT NULL REFERENCES iam.user_account (id),
    CHECK (left_on IS NULL OR joined_on IS NULL OR left_on >= joined_on)
);
CREATE INDEX profile_facility ON hr.profile (facility_id);

CREATE TABLE hr.career (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    employee_id    uuid NOT NULL REFERENCES core.employee (id),
    kind           text NOT NULL CHECK (kind IN ('position', 'education', 'pay_raise', 'training',
                                                 'research', 'award', 'warning')),
    title          text NOT NULL,
    -- The school, the organiser, or who signed the letter.
    given_by       text,
    letter_no      text,
    starts_on      date NOT NULL,
    ends_on        date,
    amount         numeric(18, 2) CHECK (amount >= 0),
    note           text,
    recorded_at    timestamptz NOT NULL DEFAULT now(),
    recorded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text,
    CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CHECK ((removed_at IS NULL) = (removed_reason IS NULL))
);
CREATE INDEX career_employee ON hr.career (employee_id, starts_on DESC) WHERE removed_at IS NULL;

-- The papers the facility keeps of everyone, such as a diploma or a licence.
CREATE TABLE hr.document_kind (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    name        text NOT NULL,
    is_required boolean NOT NULL DEFAULT false,
    is_active   boolean NOT NULL DEFAULT true
);
CREATE UNIQUE INDEX document_kind_name ON hr.document_kind (facility_id, lower(name));

CREATE TABLE hr.document (
    id             uuid PRIMARY KEY,
    facility_id    uuid NOT NULL REFERENCES core.facility (id),
    employee_id    uuid NOT NULL REFERENCES core.employee (id),
    kind_id        uuid REFERENCES hr.document_kind (id),
    title          text NOT NULL,
    media_type     text NOT NULL,
    size           integer NOT NULL,
    sha256         text NOT NULL,
    valid_until    date,
    uploaded_at    timestamptz NOT NULL DEFAULT now(),
    uploaded_by    uuid NOT NULL REFERENCES iam.user_account (id),
    removed_at     timestamptz,
    removed_by     uuid REFERENCES iam.user_account (id),
    removed_reason text,
    CHECK ((removed_at IS NULL) = (removed_reason IS NULL))
);
CREATE UNIQUE INDEX document_once ON hr.document (employee_id, sha256) WHERE removed_at IS NULL;
CREATE TABLE hr.document_content (
    document_id uuid PRIMARY KEY REFERENCES hr.document (id),
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    content     bytea NOT NULL
);
ALTER TABLE hr.document_content ALTER COLUMN content SET STORAGE EXTERNAL;

-- ----- payroll --------------------------------------------------------------------------

-- What an employee gets, or has kept back, every month.
CREATE TABLE hr.pay_item (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    employee_id uuid NOT NULL REFERENCES core.employee (id),
    kind        text NOT NULL CHECK (kind IN ('earning', 'deduction')),
    name        text NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    position    smallint NOT NULL
);
CREATE INDEX pay_item_employee ON hr.pay_item (employee_id, position);

CREATE TABLE hr.payroll (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    number      text NOT NULL,
    -- The first day of the month it is for.
    month       date NOT NULL CHECK (extract(day FROM month) = 1),
    title       text NOT NULL,
    status      text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'paid', 'voided')),
    created_at  timestamptz NOT NULL DEFAULT now(),
    created_by  uuid NOT NULL REFERENCES iam.user_account (id),
    paid_on     date,
    paid_at     timestamptz,
    paid_by     uuid REFERENCES iam.user_account (id),
    method      text CHECK (method IN ('cash', 'transfer')),
    account_id  uuid REFERENCES finance.account (id),
    reference   text,
    voided_at   timestamptz,
    voided_by   uuid REFERENCES iam.user_account (id),
    void_reason text,
    UNIQUE (facility_id, number),
    CHECK (status <> 'paid' OR (paid_on IS NOT NULL AND paid_by IS NOT NULL AND method IS NOT NULL)),
    CHECK ((status = 'voided') = (void_reason IS NOT NULL))
);
CREATE UNIQUE INDEX payroll_once ON hr.payroll (facility_id, month, lower(title))
    WHERE status <> 'voided';

CREATE TABLE hr.payslip (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    payroll_id  uuid NOT NULL REFERENCES hr.payroll (id),
    employee_id uuid NOT NULL REFERENCES core.employee (id),
    -- As they were when the payroll was made.
    full_name   text NOT NULL,
    position    text,
    note        text,
    UNIQUE (payroll_id, employee_id)
);
CREATE INDEX payslip_employee ON hr.payslip (employee_id);
CREATE TABLE hr.payslip_line (
    id          uuid PRIMARY KEY,
    facility_id uuid NOT NULL REFERENCES core.facility (id),
    payslip_id  uuid NOT NULL REFERENCES hr.payslip (id),
    kind        text NOT NULL CHECK (kind IN ('earning', 'deduction')),
    name        text NOT NULL,
    amount      numeric(18, 2) NOT NULL CHECK (amount > 0),
    position    smallint NOT NULL
);
CREATE INDEX payslip_line_of ON hr.payslip_line (payslip_id, position);

-- A payslip only changes while its payroll is a draft.
CREATE FUNCTION hr.keep_payslip() RETURNS trigger
    LANGUAGE plpgsql AS $$
DECLARE
    slip uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.payslip_id ELSE NEW.payslip_id END;
BEGIN
    IF (SELECT r.status FROM hr.payslip s JOIN hr.payroll r ON r.id = s.payroll_id
        WHERE s.id = slip) <> 'draft' THEN
        RAISE EXCEPTION 'a payslip of a closed payroll cannot be changed'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$;
CREATE TRIGGER keep_payslip BEFORE INSERT OR UPDATE OR DELETE ON hr.payslip_line
    FOR EACH ROW EXECUTE FUNCTION hr.keep_payslip();

-- Salaries paid from the drawer belong to the shift too.
DO $$
BEGIN
    EXECUTE 'CREATE OR REPLACE VIEW billing.cash_event WITH (security_invoker = true) AS '
        || rtrim(pg_get_viewdef('billing.cash_event'::regclass), '; ')
        || ' UNION ALL SELECT r.facility_id, r.paid_by, r.paid_at, ''payroll''::text, r.method,'
        || ' -(SELECT coalesce(sum(CASE WHEN l.kind = ''earning'' THEN l.amount ELSE -l.amount END), 0)'
        || ' FROM hr.payslip s JOIN hr.payslip_line l ON l.payslip_id = s.id'
        || ' WHERE s.payroll_id = r.id), r.number, NULL::uuid'
        || ' FROM hr.payroll r WHERE r.status = ''paid'' AND r.account_id IS NULL';
END;
$$;

DO $$
DECLARE
    d text;
BEGIN
    SELECT pg_get_constraintdef(oid) INTO d FROM pg_constraint
    WHERE conname = 'journal_source_check' AND conrelid = 'finance.journal'::regclass;
    ALTER TABLE finance.journal DROP CONSTRAINT journal_source_check;
    EXECUTE 'ALTER TABLE finance.journal ADD CONSTRAINT journal_source_check '
        || replace(d, '''manual''::text', '''manual''::text, ''payroll''::text, ''payroll_void''::text');
END;
$$;

-- ----- rights ---------------------------------------------------------------------------

INSERT INTO iam.permission (code, description) VALUES
    ('hr.personnel.read', 'View the files of employees'),
    ('hr.personnel.manage', 'Change the files of employees'),
    ('hr.payroll.manage', 'Set what employees earn, make the payroll and pay it');
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT DISTINCT p.role_id, g.new
FROM iam.role_permission p
JOIN (VALUES ('hr.roster.manage', 'hr.personnel.read'),
             ('hr.roster.manage', 'hr.personnel.manage'),
             ('finance.fee.manage', 'hr.payroll.manage'),
             ('finance.fee.manage', 'hr.personnel.read')) AS g (has, new)
    ON g.has = p.permission_code
ON CONFLICT DO NOTHING;
INSERT INTO iam.role_permission (role_id, permission_code)
SELECT id, 'hr.payroll.manage' FROM iam.role WHERE code = 'hr_officer'
ON CONFLICT DO NOTHING;

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['hr.profile', 'hr.career', 'hr.document_kind', 'hr.document', 'hr.document_content',
                             'hr.pay_item', 'hr.payroll', 'hr.payslip', 'hr.payslip_line'] LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY facility_scope ON %s USING (core.in_facility_scope(facility_id)) '
            'WITH CHECK (core.in_facility_scope(facility_id))', t);
    END LOOP;
END;
$$;
GRANT DELETE ON hr.pay_item, hr.payslip, hr.payslip_line TO rosela_hr;
REVOKE UPDATE ON hr.document_content FROM rosela_hr;
-- What people earn and their papers are not for reports.
REVOKE ALL ON hr.profile, hr.career, hr.document, hr.document_content, hr.pay_item, hr.payroll,
    hr.payslip, hr.payslip_line FROM rosela_readonly;
