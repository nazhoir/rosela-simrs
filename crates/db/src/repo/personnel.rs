// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files of employees and the monthly payroll.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// One employee in the list, with what the head counts go by.
#[derive(Debug, Clone)]
pub struct PersonnelRow {
    pub id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub profession: String,
    pub is_active: bool,
    pub sex: Option<String>,
    pub education: Option<String>,
    pub unit_name: Option<String>,
    pub division: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub position_level: Option<String>,
    pub employment: Option<String>,
    pub tax_status: Option<String>,
    pub risk_group: Option<String>,
    pub emergency_group: Option<String>,
    pub joined_on: Option<Date>,
    pub left_on: Option<Date>,
    pub registration_until: Option<Date>,
    pub licence_until: Option<Date>,
    pub missing_documents: i64,
}

pub async fn list(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<PersonnelRow>> {
    sqlx::query_as!(
        PersonnelRow,
        r#"SELECT e.id, e.employee_number, e.full_name, e.profession, e.is_active,
                  p.sex AS "sex?", p.education AS "education?", u.name AS "unit_name?",
                  p.division AS "division?", p.position AS "position?",
                  p.position_group AS "position_group?", p.position_level AS "position_level?",
                  p.employment AS "employment?", p.tax_status AS "tax_status?",
                  p.risk_group AS "risk_group?", p.emergency_group AS "emergency_group?",
                  p.joined_on AS "joined_on?", p.left_on AS "left_on?",
                  p.registration_until AS "registration_until?",
                  p.licence_until AS "licence_until?",
                  (SELECT count(*) FROM hr.document_kind k
                   WHERE k.facility_id = e.facility_id AND k.is_required AND k.is_active
                     AND NOT EXISTS (SELECT FROM hr.document d
                                     WHERE d.employee_id = e.id AND d.kind_id = k.id
                                       AND d.removed_at IS NULL)) AS "missing_documents!"
           FROM core.employee e
           LEFT JOIN hr.profile p ON p.employee_id = e.id
           LEFT JOIN core.unit u ON u.id = p.unit_id
           WHERE e.facility_id = $1
           ORDER BY e.is_active DESC, e.full_name, e.id"#,
        facility_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone, Default)]
pub struct ProfileRow {
    pub birth_place: Option<String>,
    pub birth_date: Option<Date>,
    pub sex: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub education: Option<String>,
    pub unit_id: Option<Uuid>,
    pub division: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub position_level: Option<String>,
    pub employment: Option<String>,
    pub tax_status: Option<String>,
    pub risk_group: Option<String>,
    pub emergency_group: Option<String>,
    pub joined_on: Option<Date>,
    pub left_on: Option<Date>,
    pub registration_no: Option<String>,
    pub registration_until: Option<Date>,
    pub licence_no: Option<String>,
    pub licence_until: Option<Date>,
    pub note: Option<String>,
}

pub async fn profile(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Option<ProfileRow>> {
    sqlx::query_as!(
        ProfileRow,
        "SELECT birth_place, birth_date, sex, phone, email, address, education, unit_id, division,
                position, position_group, position_level, employment, tax_status, risk_group,
                emergency_group, joined_on, left_on, registration_no, registration_until,
                licence_no, licence_until, note
         FROM hr.profile WHERE facility_id = $1 AND employee_id = $2",
        facility_id,
        employee_id
    )
    .fetch_optional(c)
    .await
}

pub async fn save_profile(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    r: &ProfileRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.profile (employee_id, facility_id, birth_place, birth_date, sex, phone,
                email, address, education, unit_id, division, position, position_group,
                position_level, employment, tax_status, risk_group, emergency_group, joined_on,
                left_on, registration_no, registration_until, licence_no, licence_until, note,
                updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
                 $19, $20, $21, $22, $23, $24, $25, $26)
         ON CONFLICT (employee_id) DO UPDATE SET
             birth_place = EXCLUDED.birth_place, birth_date = EXCLUDED.birth_date,
             sex = EXCLUDED.sex, phone = EXCLUDED.phone, email = EXCLUDED.email,
             address = EXCLUDED.address, education = EXCLUDED.education,
             unit_id = EXCLUDED.unit_id, division = EXCLUDED.division,
             position = EXCLUDED.position, position_group = EXCLUDED.position_group,
             position_level = EXCLUDED.position_level, employment = EXCLUDED.employment,
             tax_status = EXCLUDED.tax_status, risk_group = EXCLUDED.risk_group,
             emergency_group = EXCLUDED.emergency_group, joined_on = EXCLUDED.joined_on,
             left_on = EXCLUDED.left_on, registration_no = EXCLUDED.registration_no,
             registration_until = EXCLUDED.registration_until, licence_no = EXCLUDED.licence_no,
             licence_until = EXCLUDED.licence_until, note = EXCLUDED.note,
             updated_by = EXCLUDED.updated_by, updated_at = now()",
        employee_id,
        facility_id,
        r.birth_place,
        r.birth_date,
        r.sex,
        r.phone,
        r.email,
        r.address,
        r.education,
        r.unit_id,
        r.division,
        r.position,
        r.position_group,
        r.position_level,
        r.employment,
        r.tax_status,
        r.risk_group,
        r.emergency_group,
        r.joined_on,
        r.left_on,
        r.registration_no,
        r.registration_until,
        r.licence_no,
        r.licence_until,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- career ----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CareerRow {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub given_by: Option<String>,
    pub letter_no: Option<String>,
    pub starts_on: Date,
    pub ends_on: Option<Date>,
    pub amount: Option<Decimal>,
    pub note: Option<String>,
    pub recorded_by_name: String,
}

pub async fn career(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Vec<CareerRow>> {
    sqlx::query_as!(
        CareerRow,
        "SELECT r.id, r.kind, r.title, r.given_by, r.letter_no, r.starts_on, r.ends_on, r.amount,
                r.note, u.display_name AS recorded_by_name
         FROM hr.career r JOIN iam.user_account u ON u.id = r.recorded_by
         WHERE r.facility_id = $1 AND r.employee_id = $2 AND r.removed_at IS NULL
         ORDER BY r.starts_on DESC, r.recorded_at DESC",
        facility_id,
        employee_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug)]
pub struct NewCareer<'a> {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub kind: &'a str,
    pub title: &'a str,
    pub given_by: Option<&'a str>,
    pub letter_no: Option<&'a str>,
    pub starts_on: Date,
    pub ends_on: Option<Date>,
    pub amount: Option<Decimal>,
    pub note: Option<&'a str>,
}

pub async fn insert_career(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &NewCareer<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO hr.career (id, facility_id, employee_id, kind, title, given_by, letter_no,
                                starts_on, ends_on, amount, note, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
        r.id,
        facility_id,
        r.employee_id,
        r.kind,
        r.title,
        r.given_by,
        r.letter_no,
        r.starts_on,
        r.ends_on,
        r.amount,
        r.note,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Takes an entry out of the list; the row stays with the reason.
pub async fn remove_career(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE hr.career SET removed_at = now(), removed_by = $4, removed_reason = $3
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- documents -------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DocumentKindRow {
    pub id: Uuid,
    pub name: String,
    pub is_required: bool,
    pub is_active: bool,
}

pub async fn document_kinds(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<DocumentKindRow>> {
    sqlx::query_as!(
        DocumentKindRow,
        "SELECT id, name, is_required, is_active FROM hr.document_kind
         WHERE facility_id = $1 ORDER BY is_active DESC, name",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a kind. False when another one has the name already.
pub async fn save_document_kind(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &DocumentKindRow,
) -> sqlx::Result<bool> {
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM hr.document_kind
           WHERE facility_id = $1 AND lower(name) = lower($2) AND id <> $3) AS "taken!""#,
        facility_id,
        r.name,
        r.id
    )
    .fetch_one(&mut *c)
    .await?;
    if taken {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO hr.document_kind (id, facility_id, name, is_required, is_active)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, is_required = EXCLUDED.is_required,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.name,
        r.is_required,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(true)
}

#[derive(Debug, Clone)]
pub struct DocumentRow {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub kind_id: Option<Uuid>,
    pub kind_name: Option<String>,
    pub title: String,
    pub media_type: String,
    pub size: i32,
    pub valid_until: Option<Date>,
    pub uploaded_at: OffsetDateTime,
    pub uploaded_by_name: String,
}

/// Documents of an employee, or the one asked for.
pub async fn documents(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Option<Uuid>,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<DocumentRow>> {
    sqlx::query_as!(
        DocumentRow,
        r#"SELECT d.id, d.employee_id, d.kind_id, k.name AS "kind_name?", d.title, d.media_type,
                  d.size, d.valid_until, d.uploaded_at, u.display_name AS uploaded_by_name
           FROM hr.document d
           JOIN iam.user_account u ON u.id = d.uploaded_by
           LEFT JOIN hr.document_kind k ON k.id = d.kind_id
           WHERE d.facility_id = $1 AND d.removed_at IS NULL
             AND ($2::uuid IS NULL OR d.employee_id = $2) AND ($3::uuid IS NULL OR d.id = $3)
           ORDER BY k.name NULLS LAST, d.uploaded_at DESC"#,
        facility_id,
        employee_id,
        id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug)]
pub struct NewDocument<'a> {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub kind_id: Option<Uuid>,
    pub title: &'a str,
    pub media_type: &'a str,
    pub sha256: &'a str,
    pub valid_until: Option<Date>,
}

/// False when the employee has this very document already.
pub async fn insert_document(
    c: &mut PgConnection,
    facility_id: Uuid,
    d: &NewDocument<'_>,
    content: &[u8],
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO hr.document (id, facility_id, employee_id, kind_id, title, media_type, size,
                                  sha256, valid_until, uploaded_by)
         VALUES ($1, $2, $3, $4, $5, $6, length($7::bytea), $8, $9, $10)
         ON CONFLICT (employee_id, sha256) WHERE removed_at IS NULL DO NOTHING",
        d.id,
        facility_id,
        d.employee_id,
        d.kind_id,
        d.title,
        d.media_type,
        content,
        d.sha256,
        d.valid_until,
        by
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO hr.document_content (document_id, facility_id, content) VALUES ($1, $2, $3)",
        d.id,
        facility_id,
        content
    )
    .execute(c)
    .await?;
    Ok(true)
}

pub async fn document_content(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Vec<u8>> {
    sqlx::query_scalar!(
        "SELECT content FROM hr.document_content WHERE facility_id = $1 AND document_id = $2",
        facility_id,
        id
    )
    .fetch_one(c)
    .await
}

pub async fn remove_document(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE hr.document SET removed_at = now(), removed_by = $4, removed_reason = $3
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- payroll ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PayLineRow {
    /// The employee for a pay item, the payslip for a payslip line.
    pub of: Uuid,
    pub kind: String,
    pub name: String,
    pub amount: Decimal,
}

pub async fn pay_items(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Vec<PayLineRow>> {
    sqlx::query_as!(
        PayLineRow,
        "SELECT employee_id AS of, kind, name, amount FROM hr.pay_item
         WHERE facility_id = $1 AND employee_id = $2 ORDER BY position",
        facility_id,
        employee_id
    )
    .fetch_all(c)
    .await
}

pub async fn replace_pay_items(
    c: &mut PgConnection,
    facility_id: Uuid,
    employee_id: Uuid,
    lines: &[PayLineRow],
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM hr.pay_item WHERE facility_id = $1 AND employee_id = $2",
        facility_id,
        employee_id
    )
    .execute(&mut *c)
    .await?;
    let (kinds, names, amounts) = columns(lines);
    sqlx::query!(
        "INSERT INTO hr.pay_item (id, facility_id, employee_id, kind, name, amount, position)
         SELECT gen_random_uuid(), $1, $2, l.kind, l.name, l.amount, l.n
         FROM unnest($3::text[], $4::text[], $5::numeric[]) WITH ORDINALITY
              AS l (kind, name, amount, n)",
        facility_id,
        employee_id,
        &kinds,
        &names,
        &amounts
    )
    .execute(c)
    .await?;
    Ok(())
}

fn columns(lines: &[PayLineRow]) -> (Vec<String>, Vec<String>, Vec<Decimal>) {
    (
        lines.iter().map(|l| l.kind.clone()).collect(),
        lines.iter().map(|l| l.name.clone()).collect(),
        lines.iter().map(|l| l.amount).collect(),
    )
}

#[derive(Debug, Clone)]
pub struct PayrollRow {
    pub id: Uuid,
    pub number: String,
    pub month: Date,
    pub title: String,
    pub status: String,
    pub created_by_name: String,
    pub paid_on: Option<Date>,
    pub paid_by_name: Option<String>,
    pub method: Option<String>,
    pub account_name: Option<String>,
    pub reference: Option<String>,
    pub void_reason: Option<String>,
    pub employees: i64,
    pub earnings: Decimal,
    pub deductions: Decimal,
}

/// Payrolls of a facility, newest month first, or the one asked for.
pub async fn payrolls(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<PayrollRow>> {
    sqlx::query_as!(
        PayrollRow,
        r#"SELECT r.id, r.number, r.month, r.title, r.status, u.display_name AS created_by_name,
                  r.paid_on, b.display_name AS "paid_by_name?", r.method,
                  a.name AS "account_name?", r.reference, r.void_reason,
                  t.employees AS "employees!", t.earnings AS "earnings!",
                  t.deductions AS "deductions!"
           FROM hr.payroll r
           JOIN iam.user_account u ON u.id = r.created_by
           LEFT JOIN iam.user_account b ON b.id = r.paid_by
           LEFT JOIN finance.account a ON a.id = r.account_id
           CROSS JOIN LATERAL (
               SELECT count(DISTINCT s.id) AS employees,
                      coalesce(sum(l.amount) FILTER (WHERE l.kind = 'earning'), 0) AS earnings,
                      coalesce(sum(l.amount) FILTER (WHERE l.kind = 'deduction'), 0) AS deductions
               FROM hr.payslip s LEFT JOIN hr.payslip_line l ON l.payslip_id = s.id
               WHERE s.payroll_id = r.id) t
           WHERE r.facility_id = $1 AND ($2::uuid IS NULL OR r.id = $2)
           ORDER BY r.month DESC, r.created_at DESC
           LIMIT 240"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

/// Locks a payroll and returns its status.
pub async fn lock_payroll(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM hr.payroll WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Makes a payroll in draft with a payslip for every active employee who
/// has pay items. None when the month has one by that title, otherwise how
/// many payslips it has.
pub async fn create_payroll(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    number: &str,
    month: Date,
    title: &str,
    by: Uuid,
) -> sqlx::Result<Option<u64>> {
    let made = sqlx::query!(
        "INSERT INTO hr.payroll (id, facility_id, number, month, title, created_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (facility_id, month, lower(title)) WHERE status <> 'voided' DO NOTHING",
        id,
        facility_id,
        number,
        month,
        title,
        by
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if made == 0 {
        return Ok(None);
    }
    let slips = sqlx::query!(
        "INSERT INTO hr.payslip (id, facility_id, payroll_id, employee_id, full_name, position)
         SELECT gen_random_uuid(), e.facility_id, $2, e.id, e.full_name,
                coalesce(p.position, e.profession)
         FROM core.employee e
         LEFT JOIN hr.profile p ON p.employee_id = e.id
         WHERE e.facility_id = $1 AND e.is_active
           AND (p.left_on IS NULL OR p.left_on >= $3::date)
           AND EXISTS (SELECT FROM hr.pay_item i WHERE i.employee_id = e.id)",
        facility_id,
        id,
        month
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    sqlx::query!(
        "INSERT INTO hr.payslip_line (id, facility_id, payslip_id, kind, name, amount, position)
         SELECT gen_random_uuid(), s.facility_id, s.id, i.kind, i.name, i.amount, i.position
         FROM hr.payslip s JOIN hr.pay_item i ON i.employee_id = s.employee_id
         WHERE s.facility_id = $1 AND s.payroll_id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(Some(slips))
}

#[derive(Debug, Clone)]
pub struct PayslipRow {
    pub id: Uuid,
    pub payroll_id: Uuid,
    pub employee_id: Uuid,
    pub employee_number: String,
    pub full_name: String,
    pub position: Option<String>,
    pub note: Option<String>,
    pub number: String,
    pub title: String,
    pub month: Date,
    pub paid_on: Option<Date>,
}

/// Payslips of a payroll, or the paid ones of an employee.
pub async fn payslips(
    c: &mut PgConnection,
    facility_id: Uuid,
    payroll_id: Option<Uuid>,
    paid_to: Option<Uuid>,
) -> sqlx::Result<Vec<PayslipRow>> {
    sqlx::query_as!(
        PayslipRow,
        "SELECT s.id, s.payroll_id, s.employee_id, e.employee_number, s.full_name, s.position,
                s.note, r.number, r.title, r.month, r.paid_on
         FROM hr.payslip s
         JOIN hr.payroll r ON r.id = s.payroll_id
         JOIN core.employee e ON e.id = s.employee_id
         WHERE s.facility_id = $1 AND ($2::uuid IS NULL OR s.payroll_id = $2)
           AND ($3::uuid IS NULL OR (s.employee_id = $3 AND r.status = 'paid'))
         ORDER BY r.month DESC, s.full_name, s.id
         LIMIT 5000",
        facility_id,
        payroll_id,
        paid_to
    )
    .fetch_all(c)
    .await
}

pub async fn payslip_lines(
    c: &mut PgConnection,
    facility_id: Uuid,
    payslips: &[Uuid],
) -> sqlx::Result<Vec<PayLineRow>> {
    sqlx::query_as!(
        PayLineRow,
        "SELECT payslip_id AS of, kind, name, amount FROM hr.payslip_line
         WHERE facility_id = $1 AND payslip_id = ANY($2) ORDER BY payslip_id, position",
        facility_id,
        payslips
    )
    .fetch_all(c)
    .await
}

/// Changes a payslip of a payroll in draft; without lines it is taken out.
/// False when the payroll has no such payslip.
pub async fn replace_payslip(
    c: &mut PgConnection,
    facility_id: Uuid,
    payroll_id: Uuid,
    id: Uuid,
    lines: &[PayLineRow],
    note: Option<&str>,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE hr.payslip SET note = $4 WHERE facility_id = $1 AND payroll_id = $2 AND id = $3",
        facility_id,
        payroll_id,
        id,
        note
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "DELETE FROM hr.payslip_line WHERE facility_id = $1 AND payslip_id = $2",
        facility_id,
        id
    )
    .execute(&mut *c)
    .await?;
    if lines.is_empty() {
        sqlx::query!(
            "DELETE FROM hr.payslip WHERE facility_id = $1 AND id = $2",
            facility_id,
            id
        )
        .execute(c)
        .await?;
        return Ok(true);
    }
    let (kinds, names, amounts) = columns(lines);
    sqlx::query!(
        "INSERT INTO hr.payslip_line (id, facility_id, payslip_id, kind, name, amount, position)
         SELECT gen_random_uuid(), $1, $2, l.kind, l.name, l.amount, l.n
         FROM unnest($3::text[], $4::text[], $5::numeric[]) WITH ORDINALITY
              AS l (kind, name, amount, n)",
        facility_id,
        id,
        &kinds,
        &names,
        &amounts
    )
    .execute(c)
    .await?;
    Ok(true)
}

#[derive(Debug)]
pub struct PayrollPaid<'a> {
    pub paid_on: Date,
    pub method: &'a str,
    pub account_id: Option<Uuid>,
    pub reference: Option<&'a str>,
    pub by: Uuid,
}

pub async fn pay_payroll(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    p: &PayrollPaid<'_>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE hr.payroll SET status = 'paid', paid_on = $3, paid_at = now(), paid_by = $4,
                method = $5, account_id = $6, reference = $7
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        p.paid_on,
        p.by,
        p.method,
        p.account_id,
        p.reference
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn void_payroll(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE hr.payroll SET status = 'voided', voided_at = now(), voided_by = $4,
                void_reason = $3
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}
