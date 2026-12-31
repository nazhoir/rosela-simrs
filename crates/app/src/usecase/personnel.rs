// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files of employees and the monthly payroll.
//!
//! A payroll starts as a draft copied from what each employee gets every
//! month. Its payslips can change until it is paid; from then on only
//! voiding it is left. What is kept back, such as income tax and insurance,
//! is entered by hand: nothing here works out what the law asks for.

use super::cashier::number;
use super::consultation::scanned;
use super::payable::{money_day, money_through, pay_reference};
use super::{audit_for, validate};
use crate::dto::{
    CareerEntry, CareerInput, DocumentKind, DocumentKindInput, EmployeeDocument,
    EmployeeDocumentInput, EmployeeProfile, PayItemsInput, PayLine, Payroll, PayrollDetail,
    PayrollInput, PayrollPayment, Payslip, PayslipInput, Personnel, PersonnelMember,
    PersonnelRemoval,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, record, undo};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::personnel::{
    self as repo, DocumentKindRow, NewCareer, NewDocument, PayLineRow, PayrollPaid, PayrollRow,
    PayslipRow, PersonnelRow, ProfileRow,
};
use rosela_db::repo::{audit, core, emr};
use rosela_domain::finance::{JournalSource, PayMethod, SALARY_DEDUCTION, SALARY_EXPENSE};
use rosela_domain::hr::{
    CareerKind, EducationLevel, Employment, PayKind, PayrollStatus, TaxStatus,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashMap;
use time::Date;
use uuid::Uuid;

/// The most lines a payslip has.
const MAX_LINES: usize = 40;

// ----- files of employees --------------------------------------------------------------------

fn member_dto(r: PersonnelRow) -> PersonnelMember {
    PersonnelMember {
        id: r.id,
        employee_number: r.employee_number,
        full_name: r.full_name,
        profession: r.profession,
        is_active: r.is_active,
        sex: r.sex.as_deref().and_then(Sex::parse),
        education: r.education.as_deref().and_then(EducationLevel::parse),
        unit_name: r.unit_name,
        division: r.division,
        position: r.position,
        position_group: r.position_group,
        position_level: r.position_level,
        employment: r.employment.as_deref().and_then(Employment::parse),
        tax_status: r.tax_status.as_deref().and_then(TaxStatus::parse),
        risk_group: r.risk_group,
        emergency_group: r.emergency_group,
        joined_on: r.joined_on,
        left_on: r.left_on,
        registration_until: r.registration_until,
        licence_until: r.licence_until,
        missing_documents: r.missing_documents,
    }
}

pub async fn personnel(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<PersonnelMember>> {
    p.require(FacilityId(facility), codes::PERSONNEL_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::list(&mut tx, facility).await?;
    Ok(rows.into_iter().map(member_dto).collect())
}

fn profile_dto(r: ProfileRow) -> EmployeeProfile {
    EmployeeProfile {
        birth_place: r.birth_place,
        birth_date: r.birth_date,
        sex: r.sex.as_deref().and_then(Sex::parse),
        phone: r.phone,
        email: r.email,
        address: r.address,
        education: r.education.as_deref().and_then(EducationLevel::parse),
        unit_id: r.unit_id,
        division: r.division,
        position: r.position,
        position_group: r.position_group,
        position_level: r.position_level,
        employment: r.employment.as_deref().and_then(Employment::parse),
        tax_status: r.tax_status.as_deref().and_then(TaxStatus::parse),
        risk_group: r.risk_group,
        emergency_group: r.emergency_group,
        joined_on: r.joined_on,
        left_on: r.left_on,
        registration_no: r.registration_no,
        registration_until: r.registration_until,
        licence_no: r.licence_no,
        licence_until: r.licence_until,
        note: r.note,
    }
}

async fn file_of(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Personnel> {
    let e = core::get_employee(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("core.employee_not_found"))?;
    let profile = repo::profile(tx, facility, id).await?.unwrap_or_default();
    let career = repo::career(tx, facility, id).await?;
    let documents = repo::documents(tx, facility, Some(id), None).await?;
    Ok(Personnel {
        id: e.id,
        employee_number: e.employee_number,
        full_name: e.full_name,
        profession: e.profession,
        is_active: e.is_active,
        profile: profile_dto(profile),
        career: career
            .into_iter()
            .map(|r| CareerEntry {
                id: r.id,
                kind: CareerKind::parse(&r.kind).unwrap_or(CareerKind::Position),
                title: r.title,
                given_by: r.given_by,
                letter_no: r.letter_no,
                starts_on: r.starts_on,
                ends_on: r.ends_on,
                amount: r.amount,
                note: r.note,
                recorded_by_name: r.recorded_by_name,
            })
            .collect(),
        documents: documents
            .into_iter()
            .map(|d| EmployeeDocument {
                id: d.id,
                kind_id: d.kind_id,
                kind_name: d.kind_name,
                title: d.title,
                media_type: d.media_type,
                size: d.size,
                valid_until: d.valid_until,
                uploaded_at: d.uploaded_at,
                uploaded_by_name: d.uploaded_by_name,
            })
            .collect(),
    })
}

/// An employee's file. Looking at it is recorded.
pub async fn member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<Personnel> {
    p.require(FacilityId(facility), codes::PERSONNEL_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = file_of(&mut tx, facility, id).await?;
    let r = audit_for(meta, p, facility, "hr.personnel.read", "employee", id);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn save_profile(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EmployeeProfile,
) -> AppResult<Personnel> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    if let (Some(from), Some(to)) = (input.joined_on, input.left_on)
        && to < from
    {
        return Err(AppError::invalid("left_on", "stats.range_reversed"));
    }
    let text = |field, v: &Option<String>, max| validate::optional(field, v.as_deref(), max);
    let row = ProfileRow {
        birth_place: text("birth_place", &input.birth_place, 100)?,
        birth_date: input.birth_date,
        sex: input
            .sex
            .filter(|s| *s != Sex::Unknown)
            .map(|s| s.as_str().to_owned()),
        phone: text("phone", &input.phone, 30)?,
        email: validate::email(input.email.as_deref())?,
        address: text("address", &input.address, 500)?,
        education: input.education.map(|v| v.as_str().to_owned()),
        unit_id: input.unit_id,
        division: text("division", &input.division, 100)?,
        position: text("position", &input.position, 100)?,
        position_group: text("position_group", &input.position_group, 100)?,
        position_level: text("position_level", &input.position_level, 100)?,
        employment: input.employment.map(|v| v.as_str().to_owned()),
        tax_status: input.tax_status.map(|v| v.as_str().to_owned()),
        risk_group: text("risk_group", &input.risk_group, 100)?,
        emergency_group: text("emergency_group", &input.emergency_group, 100)?,
        joined_on: input.joined_on,
        left_on: input.left_on,
        registration_no: text("registration_no", &input.registration_no, 60)?,
        registration_until: input.registration_until,
        licence_no: text("licence_no", &input.licence_no, 60)?,
        licence_until: input.licence_until,
        note: text("note", &input.note, 1000)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    employee(&mut tx, facility, id).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.birth_date.is_some_and(|d| d > today) {
        return Err(AppError::invalid(
            "birth_date",
            "patient.birth_date_invalid",
        ));
    }
    if let Some(unit) = input.unit_id {
        core::get_unit(&mut tx, facility, unit)
            .await?
            .ok_or(AppError::invalid("unit_id", "core.unit_not_found"))?;
    }
    repo::save_profile(&mut tx, facility, id, &row, p.user_id.0).await?;
    let r = audit_for(meta, p, facility, "hr.personnel.save", "employee", id);
    audit::append(&mut tx, &r).await?;
    let out = file_of(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn employee(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    core::get_employee(tx, facility, id)
        .await?
        .map(|_| ())
        .ok_or(AppError::NotFound("core.employee_not_found"))
}

pub async fn add_career(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee_id: Uuid,
    input: &CareerInput,
) -> AppResult<Personnel> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    if input.ends_on.is_some_and(|d| d < input.starts_on) {
        return Err(AppError::invalid("ends_on", "stats.range_reversed"));
    }
    if let Some(a) = input.amount {
        check_amount("amount", a)?;
    }
    let title = validate::required("title", &input.title, 200)?;
    let given_by = validate::optional("given_by", input.given_by.as_deref(), 200)?;
    let letter_no = validate::optional("letter_no", input.letter_no.as_deref(), 100)?;
    let note = validate::optional("note", input.note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    employee(&mut tx, facility, employee_id).await?;
    let id = Uuid::now_v7();
    let row = NewCareer {
        id,
        employee_id,
        kind: input.kind.as_str(),
        title: &title,
        given_by: given_by.as_deref(),
        letter_no: letter_no.as_deref(),
        starts_on: input.starts_on,
        ends_on: input.ends_on,
        amount: input.amount,
        note: note.as_deref(),
    };
    repo::insert_career(&mut tx, facility, &row, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "hr.career.create", "career", id);
    r.details = json!({ "employee_id": employee_id, "kind": input.kind });
    audit::append(&mut tx, &r).await?;
    let out = file_of(&mut tx, facility, employee_id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn remove_career(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PersonnelRemoval,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::remove_career(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("hr.career_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "hr.career.remove", "career", id);
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- documents -------------------------------------------------------------------------

pub async fn document_kinds(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<DocumentKind>> {
    p.require(FacilityId(facility), codes::PERSONNEL_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::document_kinds(&mut tx, facility).await?;
    Ok(rows
        .into_iter()
        .map(|k| DocumentKind {
            id: k.id,
            name: k.name,
            is_required: k.is_required,
            is_active: k.is_active,
        })
        .collect())
}

pub async fn add_document_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DocumentKindInput,
) -> AppResult<()> {
    put_kind(app, meta, p, facility, None, input).await
}

pub async fn save_document_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DocumentKindInput,
) -> AppResult<()> {
    put_kind(app, meta, p, facility, Some(id), input).await
}

async fn put_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &DocumentKindInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    let name = validate::required("name", &input.name, 100)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        kind_exists(&mut tx, facility, id).await?;
    }
    let row = DocumentKindRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name,
        is_required: input.is_required,
        is_active: input.is_active,
    };
    if !repo::save_document_kind(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("hr.document_kind_exists"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "hr.document_kind.save",
        "document_kind",
        row.id,
    );
    r.details = json!({ "name": row.name });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

async fn kind_exists(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    if repo::document_kinds(tx, facility)
        .await?
        .iter()
        .any(|k| k.id == id)
    {
        Ok(())
    } else {
        Err(AppError::NotFound("hr.document_kind_not_found"))
    }
}

pub async fn add_document(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee_id: Uuid,
    input: &EmployeeDocumentInput,
) -> AppResult<Personnel> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    let title = validate::required("title", &input.title, 200)?;
    let scan = scanned(&input.content)?;
    let mut tx = app.facility_tx(facility).await?;
    employee(&mut tx, facility, employee_id).await?;
    if let Some(kind) = input.kind_id {
        kind_exists(&mut tx, facility, kind).await?;
    }
    let id = Uuid::now_v7();
    let new = NewDocument {
        id,
        employee_id,
        kind_id: input.kind_id,
        title: &title,
        media_type: scan.media_type,
        sha256: &scan.sha256,
        valid_until: input.valid_until,
    };
    if !repo::insert_document(&mut tx, facility, &new, &scan.content, p.user_id.0).await? {
        return Err(AppError::Conflict("hr.document_exists"));
    }
    let mut r = audit_for(meta, p, facility, "hr.document.create", "document", id);
    r.details = json!({ "employee_id": employee_id });
    audit::append(&mut tx, &r).await?;
    let out = file_of(&mut tx, facility, employee_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Opens a document: its media type and content. Recorded as a read.
pub async fn open_document(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<(String, Vec<u8>)> {
    p.require(FacilityId(facility), codes::PERSONNEL_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let d = repo::documents(&mut tx, facility, None, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("hr.document_not_found"))?;
    let content = repo::document_content(&mut tx, facility, id).await?;
    let mut r = audit_for(meta, p, facility, "hr.document.read", "document", id);
    r.details = json!({ "employee_id": d.employee_id });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok((d.media_type, content))
}

pub async fn remove_document(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PersonnelRemoval,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::PERSONNEL_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::remove_document(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::NotFound("hr.document_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "hr.document.remove", "document", id);
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- payroll ---------------------------------------------------------------------------

fn check_amount(field: &'static str, amount: Decimal) -> AppResult<()> {
    if amount <= Decimal::ZERO
        || amount.round_dp(2) != amount
        || amount >= Decimal::from(10_i64.pow(12))
    {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(())
}

/// Checks the lines of a payslip: nobody ends up owing their salary.
fn check_lines(field: &'static str, lines: &[PayLine], of: Uuid) -> AppResult<Vec<PayLineRow>> {
    if lines.len() > MAX_LINES {
        return Err(AppError::invalid(field, "hr.too_many_pay_lines"));
    }
    let rows = lines
        .iter()
        .map(|l| {
            check_amount(field, l.amount)?;
            Ok(PayLineRow {
                of,
                kind: l.kind.as_str().to_owned(),
                name: validate::required(field, &l.name, 100)?,
                amount: l.amount,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;
    let (earnings, deductions) = totals(lines);
    if deductions > earnings {
        return Err(AppError::invalid(field, "hr.deductions_above_earnings"));
    }
    Ok(rows)
}

fn totals(lines: &[PayLine]) -> (Decimal, Decimal) {
    let sum = |kind| {
        lines
            .iter()
            .filter(|l| l.kind == kind)
            .map(|l| l.amount)
            .sum()
    };
    (sum(PayKind::Earning), sum(PayKind::Deduction))
}

fn line_dto(l: PayLineRow) -> PayLine {
    PayLine {
        kind: PayKind::parse(&l.kind).unwrap_or(PayKind::Deduction),
        name: l.name,
        amount: l.amount,
    }
}

pub async fn pay_items(
    app: &App,
    p: &Principal,
    facility: Uuid,
    employee_id: Uuid,
) -> AppResult<Vec<PayLine>> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::pay_items(&mut tx, facility, employee_id).await?;
    Ok(rows.into_iter().map(line_dto).collect())
}

pub async fn save_pay_items(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    employee_id: Uuid,
    input: &PayItemsInput,
) -> AppResult<Vec<PayLine>> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let rows = check_lines("items", &input.items, employee_id)?;
    let mut tx = app.facility_tx(facility).await?;
    employee(&mut tx, facility, employee_id).await?;
    repo::replace_pay_items(&mut tx, facility, employee_id, &rows).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "hr.pay_items.save",
        "employee",
        employee_id,
    );
    r.details = json!({ "items": rows.len() });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(rows.into_iter().map(line_dto).collect())
}

fn payroll_dto(r: PayrollRow) -> Payroll {
    Payroll {
        id: r.id,
        number: r.number,
        month: r.month,
        title: r.title,
        status: PayrollStatus::parse(&r.status).unwrap_or(PayrollStatus::Voided),
        created_by_name: r.created_by_name,
        paid_on: r.paid_on,
        paid_by_name: r.paid_by_name,
        method: r.method.as_deref().and_then(PayMethod::parse),
        account_name: r.account_name,
        reference: r.reference,
        void_reason: r.void_reason,
        employees: r.employees,
        earnings: r.earnings,
        deductions: r.deductions,
        net: r.earnings - r.deductions,
    }
}

pub async fn payrolls(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Payroll>> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::payrolls(&mut tx, facility, None).await?;
    Ok(rows.into_iter().map(payroll_dto).collect())
}

async fn slips(tx: &mut Tx, facility: Uuid, rows: Vec<PayslipRow>) -> AppResult<Vec<Payslip>> {
    let ids: Vec<Uuid> = rows.iter().map(|s| s.id).collect();
    let mut lines: HashMap<Uuid, Vec<PayLine>> = HashMap::new();
    for l in repo::payslip_lines(tx, facility, &ids).await? {
        lines.entry(l.of).or_default().push(line_dto(l));
    }
    Ok(rows
        .into_iter()
        .map(|s| {
            let lines = lines.remove(&s.id).unwrap_or_default();
            let (earnings, deductions) = totals(&lines);
            Payslip {
                id: s.id,
                payroll_id: s.payroll_id,
                employee_id: s.employee_id,
                employee_number: s.employee_number,
                full_name: s.full_name,
                position: s.position,
                number: s.number,
                title: s.title,
                month: s.month,
                paid_on: s.paid_on,
                lines,
                earnings,
                deductions,
                net: earnings - deductions,
                note: s.note,
            }
        })
        .collect())
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PayrollDetail> {
    let payroll = repo::payrolls(tx, facility, Some(id))
        .await?
        .pop()
        .map(payroll_dto)
        .ok_or(AppError::NotFound("hr.payroll_not_found"))?;
    let rows = repo::payslips(tx, facility, Some(id), None).await?;
    let payslips = slips(tx, facility, rows).await?;
    Ok(PayrollDetail { payroll, payslips })
}

pub async fn payroll(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<PayrollDetail> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

fn first_of_month(day: Date) -> Date {
    day - time::Duration::days(i64::from(day.day()) - 1)
}

/// Makes a payroll in draft from what everyone gets every month.
pub async fn create_payroll(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PayrollInput,
) -> AppResult<PayrollDetail> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let title = validate::required("title", &input.title, 100)?;
    let month = first_of_month(input.month);
    let mut tx = app.facility_tx(facility).await?;
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "GJ").await?;
    let made = repo::create_payroll(&mut tx, facility, id, &no, month, &title, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("hr.payroll_exists"))?;
    if made == 0 {
        return Err(AppError::Conflict("hr.no_pay_items"));
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.payroll.create",
        id,
        &no,
        None,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &'static str,
    id: Uuid,
    number: &str,
    reason: Option<String>,
) -> AppResult<()> {
    let mut r = audit_for(meta, p, facility, action, "payroll", id);
    r.details = json!({ "number": number });
    r.reason = reason;
    audit::append(tx, &r).await?;
    Ok(())
}

async fn locked(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PayrollStatus> {
    let status = repo::lock_payroll(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("hr.payroll_not_found"))?;
    Ok(PayrollStatus::parse(&status).unwrap_or(PayrollStatus::Voided))
}

async fn in_draft(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<()> {
    if locked(tx, facility, id).await? == PayrollStatus::Draft {
        Ok(())
    } else {
        Err(AppError::Conflict("hr.payroll_closed"))
    }
}

pub async fn save_payslip(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    payroll_id: Uuid,
    id: Uuid,
    input: &PayslipInput,
) -> AppResult<PayrollDetail> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let lines = check_lines("lines", &input.lines, id)?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    in_draft(&mut tx, facility, payroll_id).await?;
    if !repo::replace_payslip(&mut tx, facility, payroll_id, id, &lines, note.as_deref()).await? {
        return Err(AppError::NotFound("hr.payslip_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "hr.payslip.save", "payslip", id);
    r.details = json!({ "payroll_id": payroll_id, "lines": lines.len() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, payroll_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Pays everyone on the payroll. If the total is no longer what was shown,
/// nothing is paid.
pub async fn pay_payroll(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PayrollPayment,
) -> AppResult<PayrollDetail> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    in_draft(&mut tx, facility, id).await?;
    let before = detail(&mut tx, facility, id).await?.payroll;
    if before.net != input.expected_net {
        return Err(AppError::Conflict("hr.payroll_changed"));
    }
    if before.net <= Decimal::ZERO {
        return Err(AppError::Conflict("hr.payroll_empty"));
    }
    let paid_on: Date = money_day(&mut tx, facility, "paid_on", input.paid_on).await?;
    let from = money_through(&mut tx, facility, input.method, input.account_id).await?;
    let paid = PayrollPaid {
        paid_on,
        method: input.method.as_str(),
        account_id: input.account_id,
        reference: reference.as_deref(),
        by: p.user_id.0,
    };
    repo::pay_payroll(&mut tx, facility, id, &paid).await?;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::Payroll,
            source_id: id,
            date: paid_on,
            description: &format!("Gaji {} ({})", before.number, before.title),
            lines: vec![
                (SALARY_EXPENSE.into(), before.earnings),
                (from, -before.net),
                (SALARY_DEDUCTION.into(), -before.deductions),
            ],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.payroll.pay",
        id,
        &before.number,
        None,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn void_payroll(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PersonnelRemoval,
) -> AppResult<PayrollDetail> {
    p.require(FacilityId(facility), codes::PAYROLL_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = locked(&mut tx, facility, id).await?;
    if status == PayrollStatus::Voided {
        return Err(AppError::Conflict("hr.payroll_closed"));
    }
    let before = detail(&mut tx, facility, id).await?.payroll;
    repo::void_payroll(&mut tx, facility, id, &reason, p.user_id.0).await?;
    if status == PayrollStatus::Paid {
        undo(
            &mut tx,
            facility,
            JournalSource::Payroll,
            JournalSource::PayrollVoid,
            id,
            &format!("Pembatalan gaji {} ({})", before.number, before.title),
            p.user_id.0,
        )
        .await?;
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "hr.payroll.void",
        id,
        &before.number,
        Some(reason),
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// The signed-in employee's own payslips, once they were paid.
pub async fn my_payslips(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Payslip>> {
    p.require(FacilityId(facility), codes::HR_RECORD)?;
    let mut tx = app.facility_tx(facility).await?;
    let (me, ..) = emr::employee_of_user(&mut tx, facility, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("hr.no_employee"))?;
    let rows = repo::payslips(&mut tx, facility, None, Some(me)).await?;
    slips(&mut tx, facility, rows).await
}
