// SPDX-License-Identifier: AGPL-3.0-or-later
//! The library: titles and their copies, members, loans and fines.
//!
//! A fine is money of the facility once it is paid; until then it is only
//! written down.

use super::cashier::{money_key, number, reference};
use super::consultation::scanned;
use super::finance::{Record, record};
use super::{audit_for, lookup, validate};
use crate::dto::{
    LibraryCopy, LibraryCopyInput, LibraryExtension, LibraryFile, LibraryFine, LibraryFinePayment,
    LibraryFineQuery, LibraryFineWaiver, LibraryLoan, LibraryLoanInput, LibraryLoanQuery,
    LibraryMember, LibraryMemberInput, LibraryMemberQuery, LibraryReturn, LibraryReturnInput,
    LibrarySetting, LibraryTitle, LibraryTitleInput, LibraryTitleQuery, LibraryWords,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::library::{
    self as repo, CopyRow, FineRow, LoanFilter, LoanRow, MemberRow, NewFine, NewLoan, SettingRow,
    TitleRow,
};
use rosela_db::repo::{audit, core};
use rosela_domain::billing::MoneyMethod;
use rosela_domain::finance::{JournalSource, SERVICE_INCOME};
use rosela_domain::ids::FacilityId;
use rosela_domain::library::{
    LibraryCondition, LibraryFineReason, LibraryKind, LibraryMemberKind, LibrarySource, days_late,
    late_fine,
};
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use time::{Date, Duration};
use uuid::Uuid;

const MAX_AMOUNT: i64 = 1_000_000_000;
/// Until the facility sets its own.
const USUAL: SettingRow = SettingRow {
    loan_days: 7,
    max_loans: 3,
    daily_fine: Decimal::ZERO,
};

async fn log(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    on: (&str, Uuid),
    details: Value,
) -> AppResult<()> {
    let mut r = audit_for(meta, p, facility, action, on.0, on.1);
    r.details = details;
    audit::append(tx, &r).await?;
    Ok(())
}

fn reads(p: &Principal, facility: Uuid) -> AppResult<()> {
    Ok(p.require(FacilityId(facility), codes::LIBRARY_READ)?)
}

fn runs(p: &Principal, facility: Uuid) -> AppResult<()> {
    Ok(p.require(FacilityId(facility), codes::LIBRARY_MANAGE)?)
}

fn money(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v.is_sign_negative() || v.round_dp(2) != v || v >= Decimal::from(MAX_AMOUNT) {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

fn asked(search: Option<&str>) -> Option<&str> {
    search.map(str::trim).filter(|s| !s.is_empty())
}

// ----- rules -----------------------------------------------------------------------------

async fn rules(tx: &mut Tx, facility: Uuid) -> AppResult<SettingRow> {
    Ok(repo::setting(tx, facility).await?.unwrap_or(USUAL))
}

pub async fn setting(app: &App, p: &Principal, facility: Uuid) -> AppResult<LibrarySetting> {
    reads(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let s = rules(&mut tx, facility).await?;
    Ok(LibrarySetting {
        loan_days: s.loan_days,
        max_loans: s.max_loans,
        daily_fine: s.daily_fine,
    })
}

pub async fn save_setting(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LibrarySetting,
) -> AppResult<LibrarySetting> {
    runs(p, facility)?;
    if !(1..=365).contains(&input.loan_days) {
        return Err(AppError::invalid("loan_days", "library.rule_invalid"));
    }
    if !(1..=100).contains(&input.max_loans) {
        return Err(AppError::invalid("max_loans", "library.rule_invalid"));
    }
    let s = SettingRow {
        loan_days: input.loan_days,
        max_loans: input.max_loans,
        daily_fine: money("daily_fine", input.daily_fine)?,
    };
    let mut tx = app.facility_tx(facility).await?;
    repo::save_setting(&mut tx, facility, s, p.user_id.0).await?;
    let details = json!({ "days": s.loan_days, "loans": s.max_loans,
                          "daily_fine": s.daily_fine.to_string() });
    let on = ("facility", facility);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.setting.set",
        on,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(LibrarySetting {
        loan_days: s.loan_days,
        max_loans: s.max_loans,
        daily_fine: s.daily_fine,
    })
}

// ----- titles ----------------------------------------------------------------------------

fn title_dto(t: TitleRow) -> LibraryTitle {
    LibraryTitle {
        id: t.id,
        code: t.code,
        kind: LibraryKind::parse(&t.kind).unwrap_or(LibraryKind::Other),
        name: t.name,
        author: t.author,
        publisher: t.publisher,
        category: t.category,
        published_in: t.published_in,
        isbn: t.isbn,
        pages: t.pages,
        note: t.note,
        is_active: t.is_active,
        has_file: t.has_file,
        copies: t.copies,
        available: t.available,
    }
}

pub async fn titles(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LibraryTitleQuery,
) -> AppResult<Vec<LibraryTitle>> {
    reads(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let kind = q.kind.map(LibraryKind::as_str);
    let rows = repo::titles(&mut tx, facility, None, asked(q.q.as_deref()), kind).await?;
    Ok(rows.into_iter().map(title_dto).collect())
}

async fn one_title(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<TitleRow> {
    repo::titles(tx, facility, Some(id), None, None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.title_not_found"))
}

pub async fn add_title(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LibraryTitleInput,
) -> AppResult<LibraryTitle> {
    put_title(app, meta, p, facility, None, input).await
}

pub async fn save_title(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryTitleInput,
) -> AppResult<LibraryTitle> {
    put_title(app, meta, p, facility, Some(id), input).await
}

async fn put_title(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    i: &LibraryTitleInput,
) -> AppResult<LibraryTitle> {
    runs(p, facility)?;
    let short = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 200);
    if i.published_in.is_some_and(|y| !(1000..=9999).contains(&y)) {
        return Err(AppError::invalid("published_in", "library.year_invalid"));
    }
    if i.pages.is_some_and(|n| n <= 0) {
        return Err(AppError::invalid("pages", "library.rule_invalid"));
    }
    let row = TitleRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        code: validate::required("code", &i.code, 40)?,
        kind: i.kind.as_str().into(),
        name: validate::required("name", &i.name, 300)?,
        author: short("author", &i.author)?,
        publisher: short("publisher", &i.publisher)?,
        category: short("category", &i.category)?,
        published_in: i.published_in,
        isbn: validate::optional("isbn", i.isbn.as_deref(), 20)?,
        pages: i.pages,
        note: validate::optional("note", i.note.as_deref(), 1000)?,
        is_active: i.is_active,
        has_file: false,
        copies: 0,
        available: 0,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        one_title(&mut tx, facility, id).await?;
    }
    repo::save_title(&mut tx, facility, &row, p.user_id.0).await?;
    let details = json!({ "code": row.code });
    let on = ("library_title", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.title.save",
        on,
        details,
    )
    .await?;
    let out = title_dto(one_title(&mut tx, facility, row.id).await?);
    tx.commit().await?;
    Ok(out)
}

pub async fn save_file(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryFile,
) -> AppResult<LibraryTitle> {
    runs(p, facility)?;
    let s = scanned(&input.content)?;
    let mut tx = app.facility_tx(facility).await?;
    let title = one_title(&mut tx, facility, id).await?;
    if !LibraryKind::parse(&title.kind).is_some_and(LibraryKind::has_file) {
        return Err(AppError::invalid("content", "library.kind_without_file"));
    }
    repo::save_file(&mut tx, facility, id, &s.content, s.media_type, &s.sha256).await?;
    let details = json!({ "sha256": s.sha256 });
    let on = ("library_title", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.title.file",
        on,
        details,
    )
    .await?;
    let out = title_dto(one_title(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(out)
}

pub async fn file(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<(String, Vec<u8>)> {
    reads(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::file(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("library.no_file"))
}

pub async fn words(app: &App, p: &Principal, facility: Uuid) -> AppResult<LibraryWords> {
    runs(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut out = LibraryWords {
        author: vec![],
        publisher: vec![],
        category: vec![],
        room: vec![],
        shelf: vec![],
        box_no: vec![],
    };
    for (field, word) in repo::words(&mut tx, facility).await? {
        match field.as_str() {
            "author" => out.author.push(word),
            "publisher" => out.publisher.push(word),
            "category" => out.category.push(word),
            "room" => out.room.push(word),
            "shelf" => out.shelf.push(word),
            _ => out.box_no.push(word),
        }
    }
    Ok(out)
}

// ----- copies ----------------------------------------------------------------------------

fn condition(v: &str) -> LibraryCondition {
    LibraryCondition::parse(v).unwrap_or(LibraryCondition::Good)
}

fn copy_dto(k: CopyRow) -> LibraryCopy {
    LibraryCopy {
        id: k.id,
        title_id: k.title_id,
        title_name: k.title_name,
        number: k.number,
        source: LibrarySource::parse(&k.source).unwrap_or(LibrarySource::Unknown),
        acquired_on: k.acquired_on,
        price: k.price,
        condition: condition(&k.condition),
        room: k.room,
        shelf: k.shelf,
        box_no: k.box_no,
        lent_to: k.lent_to,
        due_on: k.due_on,
    }
}

pub async fn copies(
    app: &App,
    p: &Principal,
    facility: Uuid,
    title_id: Uuid,
) -> AppResult<Vec<LibraryCopy>> {
    reads(p, facility)?;
    // Who has a copy at home is for whoever runs the library.
    let names = p.can(FacilityId(facility), codes::LIBRARY_MANAGE);
    let mut tx = app.facility_tx(facility).await?;
    one_title(&mut tx, facility, title_id).await?;
    let rows = repo::copies(&mut tx, facility, Some(title_id), None, None).await?;
    Ok(rows
        .into_iter()
        .map(|mut k| {
            if !names {
                k.lent_to = None;
                k.price = None;
            }
            copy_dto(k)
        })
        .collect())
}

pub async fn add_copy(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    title_id: Uuid,
    input: &LibraryCopyInput,
) -> AppResult<LibraryCopy> {
    runs(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let title = one_title(&mut tx, facility, title_id).await?;
    if title.kind == LibraryKind::Ebook.as_str() {
        return Err(AppError::Conflict("library.ebook_not_lent"));
    }
    put_copy(tx, meta, p, facility, (Uuid::now_v7(), title_id), input).await
}

pub async fn save_copy(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryCopyInput,
) -> AppResult<LibraryCopy> {
    runs(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = repo::copies(&mut tx, facility, None, Some(id), None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.copy_not_found"))?;
    put_copy(tx, meta, p, facility, (id, before.title_id), input).await
}

async fn put_copy(
    mut tx: Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    (id, title_id): (Uuid, Uuid),
    i: &LibraryCopyInput,
) -> AppResult<LibraryCopy> {
    let short = |field, v: &Option<String>| validate::optional(field, v.as_deref(), 60);
    let row = CopyRow {
        id,
        title_id,
        title_name: String::new(),
        number: validate::required("number", &i.number, 60)?,
        source: i.source.as_str().into(),
        acquired_on: i.acquired_on,
        price: i.price.map(|v| money("price", v)).transpose()?,
        condition: i.condition.as_str().into(),
        room: short("room", &i.room)?,
        shelf: short("shelf", &i.shelf)?,
        box_no: short("box_no", &i.box_no)?,
        lent_to: None,
        due_on: None,
    };
    repo::save_copy(&mut tx, facility, &row).await?;
    let details = json!({ "number": row.number, "condition": row.condition });
    let on = ("library_copy", id);
    log(&mut tx, meta, p, facility, "library.copy.save", on, details).await?;
    let out = repo::copies(&mut tx, facility, None, Some(id), None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.copy_not_found"))?;
    tx.commit().await?;
    Ok(copy_dto(out))
}

// ----- members ---------------------------------------------------------------------------

fn member_dto(m: MemberRow) -> LibraryMember {
    LibraryMember {
        id: m.id,
        code: m.code,
        kind: LibraryMemberKind::parse(&m.kind).unwrap_or(LibraryMemberKind::Public),
        name: m.name,
        identity_no: m.identity_no,
        phone: m.phone,
        email: m.email,
        address: m.address,
        joined_on: m.joined_on,
        valid_until: m.valid_until,
        loans: m.loans,
        fines_due: m.fines_due,
    }
}

pub async fn members(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LibraryMemberQuery,
) -> AppResult<Vec<LibraryMember>> {
    runs(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::members(&mut tx, facility, None, asked(q.q.as_deref())).await?;
    Ok(rows.into_iter().map(member_dto).collect())
}

async fn one_member(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<MemberRow> {
    repo::members(tx, facility, Some(id), None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.member_not_found"))
}

pub async fn add_member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LibraryMemberInput,
) -> AppResult<LibraryMember> {
    put_member(app, meta, p, facility, None, input).await
}

pub async fn save_member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryMemberInput,
) -> AppResult<LibraryMember> {
    put_member(app, meta, p, facility, Some(id), input).await
}

async fn put_member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    i: &LibraryMemberInput,
) -> AppResult<LibraryMember> {
    runs(p, facility)?;
    if i.valid_until.is_some_and(|d| d < i.joined_on) {
        return Err(AppError::invalid("valid_until", "stats.range_reversed"));
    }
    let row = MemberRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        code: validate::required("code", &i.code, 40)?.to_uppercase(),
        kind: i.kind.as_str().into(),
        name: validate::required("name", &i.name, 150)?,
        identity_no: validate::optional("identity_no", i.identity_no.as_deref(), 40)?,
        phone: validate::optional("phone", i.phone.as_deref(), 40)?,
        email: validate::optional("email", i.email.as_deref(), 150)?,
        address: validate::optional("address", i.address.as_deref(), 300)?,
        joined_on: i.joined_on,
        valid_until: i.valid_until,
        loans: 0,
        fines_due: Decimal::ZERO,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        one_member(&mut tx, facility, id).await?;
    }
    repo::save_member(&mut tx, facility, &row).await?;
    let details = json!({ "code": row.code });
    let on = ("library_member", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.member.save",
        on,
        details,
    )
    .await?;
    let out = member_dto(one_member(&mut tx, facility, row.id).await?);
    tx.commit().await?;
    Ok(out)
}

// ----- loans -----------------------------------------------------------------------------

fn loan_dto(l: LoanRow, today: Date) -> LibraryLoan {
    let until = l.returned_on.unwrap_or(today);
    LibraryLoan {
        id: l.id,
        copy_id: l.copy_id,
        copy_number: l.copy_number,
        copy_price: l.copy_price,
        title_name: l.title_name,
        member_id: l.member_id,
        member_code: l.member_code,
        member_name: l.member_name,
        lent_on: l.lent_on,
        due_on: l.due_on,
        days_late: days_late(l.due_on, until),
        late_fine: late_fine(l.due_on, until, l.daily_fine),
        returned_on: l.returned_on,
        return_condition: l.return_condition.as_deref().map(condition),
    }
}

pub async fn loans(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LibraryLoanQuery,
) -> AppResult<Vec<LibraryLoan>> {
    runs(p, facility)?;
    let open = q.open.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let period = if open || (q.member_id.is_some() && q.from.is_none()) {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = LoanFilter {
        id: None,
        open,
        member_id: q.member_id,
        period,
    };
    let rows = repo::loans(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(|l| loan_dto(l, today)).collect())
}

async fn one_loan(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<LoanRow> {
    let filter = LoanFilter {
        id: Some(id),
        ..LoanFilter::default()
    };
    repo::loans(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.loan_not_found"))
}

pub async fn lend(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LibraryLoanInput,
) -> AppResult<LibraryLoan> {
    runs(p, facility)?;
    let wanted = validate::required("copy_number", &input.copy_number, 60)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let rule = rules(&mut tx, facility).await?;
    // Two loans to one member are counted one after the other.
    repo::lock_member(&mut tx, facility, input.member_id).await?;
    let member = one_member(&mut tx, facility, input.member_id).await?;
    if member.joined_on > today || member.valid_until.is_some_and(|d| d < today) {
        return Err(AppError::Conflict("library.member_expired"));
    }
    if member.loans >= i64::from(rule.max_loans) {
        return Err(AppError::Conflict("library.too_many_loans"));
    }
    let copy = repo::copies(&mut tx, facility, None, None, Some(&wanted))
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.copy_not_found"))?;
    if condition(&copy.condition) == LibraryCondition::Lost {
        return Err(AppError::Conflict("library.copy_lost"));
    }
    let due_on = input
        .due_on
        .unwrap_or(today + Duration::days(i64::from(rule.loan_days)));
    if due_on < today {
        return Err(AppError::invalid("due_on", "library.due_in_past"));
    }
    let loan = NewLoan {
        id: Uuid::now_v7(),
        copy_id: copy.id,
        member_id: member.id,
        lent_on: today,
        due_on,
        daily_fine: rule.daily_fine,
    };
    if !repo::lend(&mut tx, facility, loan, p.user_id.0).await? {
        return Err(AppError::Conflict("library.copy_lent"));
    }
    let details = json!({ "copy": copy.number, "member": member.code });
    let on = ("library_loan", loan.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.loan.create",
        on,
        details,
    )
    .await?;
    let out = one_loan(&mut tx, facility, loan.id).await?;
    tx.commit().await?;
    Ok(loan_dto(out, today))
}

pub async fn extend(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryExtension,
) -> AppResult<LibraryLoan> {
    runs(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let loan = one_loan(&mut tx, facility, id).await?;
    if loan.due_on < today {
        // Being late already costs something, which a new date would hide.
        return Err(AppError::Conflict("library.late_not_extended"));
    }
    if input.due_on < today {
        return Err(AppError::invalid("due_on", "library.due_in_past"));
    }
    if !repo::extend(&mut tx, facility, id, input.due_on).await? {
        return Err(AppError::Conflict("library.returned_already"));
    }
    let details = json!({ "from": loan.due_on.to_string(), "to": input.due_on.to_string() });
    let on = ("library_loan", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.loan.extend",
        on,
        details,
    )
    .await?;
    let out = one_loan(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(loan_dto(out, today))
}

pub async fn give_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryReturnInput,
) -> AppResult<LibraryReturn> {
    runs(p, facility)?;
    let extra = money("fine", input.fine.unwrap_or_default())?;
    let reason = match input.condition {
        LibraryCondition::Good if extra.is_zero() => None,
        LibraryCondition::Good => {
            return Err(AppError::invalid("fine", "library.fine_without_harm"));
        }
        LibraryCondition::Damaged => Some(LibraryFineReason::Damaged),
        LibraryCondition::Lost => Some(LibraryFineReason::Lost),
    };
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let loan = one_loan(&mut tx, facility, id).await?;
    let state = input.condition.as_str();
    if !repo::give_back(&mut tx, facility, id, today, state, p.user_id.0).await? {
        return Err(AppError::Conflict("library.returned_already"));
    }
    let late = late_fine(loan.due_on, today, loan.daily_fine);
    let due = [(Some(LibraryFineReason::Late), late), (reason, extra)];
    for (reason, amount) in due {
        if let Some(reason) = reason.filter(|_| amount > Decimal::ZERO) {
            let no = number(&mut tx, facility, "DP").await?;
            let fine = NewFine {
                loan_id: id,
                number: &no,
                reason: reason.as_str(),
                amount,
                on: today,
            };
            repo::insert_fine(&mut tx, facility, fine).await?;
        }
    }
    let details = json!({ "copy": loan.copy_number, "condition": state,
                          "late": late.to_string(), "fine": extra.to_string() });
    let on = ("library_loan", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "library.loan.return",
        on,
        details,
    )
    .await?;
    let out = one_loan(&mut tx, facility, id).await?;
    let fines = repo::fines(&mut tx, facility, None, Some(id), false, None).await?;
    tx.commit().await?;
    Ok(LibraryReturn {
        loan: loan_dto(out, today),
        fines: fines.into_iter().map(fine_dto).collect(),
    })
}

// ----- fines -----------------------------------------------------------------------------

fn fine_dto(f: FineRow) -> LibraryFine {
    LibraryFine {
        id: f.id,
        number: f.number,
        loan_id: f.loan_id,
        member_code: f.member_code,
        member_name: f.member_name,
        title_name: f.title_name,
        reason: LibraryFineReason::parse(&f.reason).unwrap_or(LibraryFineReason::Late),
        amount: f.amount,
        created_on: f.created_on,
        paid_at: f.paid_at,
        paid_by_name: f.paid_by_name,
        method: f.method.as_deref().and_then(MoneyMethod::parse),
        waived_at: f.waived_at,
        waive_reason: f.waive_reason,
    }
}

pub async fn fines(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LibraryFineQuery,
) -> AppResult<Vec<LibraryFine>> {
    runs(p, facility)?;
    let due = q.due.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    let period = if due {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let rows = repo::fines(&mut tx, facility, None, None, due, period).await?;
    Ok(rows.into_iter().map(fine_dto).collect())
}

async fn one_fine(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<FineRow> {
    repo::fines(tx, facility, Some(id), None, false, None)
        .await?
        .pop()
        .ok_or(AppError::NotFound("library.fine_not_found"))
}

pub async fn pay_fine(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryFinePayment,
) -> AppResult<LibraryFine> {
    runs(p, facility)?;
    let paid_with = reference(input.method, input.reference.as_deref())?;
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let fine = one_fine(&mut tx, facility, id).await?;
    let how = input.method.as_str();
    if !repo::pay_fine(&mut tx, facility, id, how, paid_with.as_deref(), by).await? {
        return Err(AppError::Conflict("library.fine_settled"));
    }
    let today = core::facility_today(&mut tx, facility).await?.0;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::LibraryFine,
            source_id: id,
            date: today,
            description: &format!("Denda perpustakaan {}", fine.number),
            lines: vec![
                (money_key(input.method), fine.amount),
                (SERVICE_INCOME.to_owned(), -fine.amount),
            ],
            by: Some(by),
        },
    )
    .await?;
    let details = json!({ "number": fine.number, "amount": fine.amount.to_string(),
                          "method": how });
    let on = ("library_fine", id);
    log(&mut tx, meta, p, facility, "library.fine.pay", on, details).await?;
    let out = one_fine(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(fine_dto(out))
}

pub async fn waive_fine(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LibraryFineWaiver,
) -> AppResult<LibraryFine> {
    runs(p, facility)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let fine = one_fine(&mut tx, facility, id).await?;
    if !repo::waive_fine(&mut tx, facility, id, &reason, p.user_id.0).await? {
        return Err(AppError::Conflict("library.fine_settled"));
    }
    let mut r = audit_for(meta, p, facility, "library.fine.waive", "library_fine", id);
    r.details = json!({ "number": fine.number, "amount": fine.amount.to_string() });
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = one_fine(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(fine_dto(out))
}
