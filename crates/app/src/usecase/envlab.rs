// SPDX-License-Identifier: AGPL-3.0-or-later
//! The environmental laboratory. A sample comes in, is accepted or refused,
//! is tested, checked by someone else and released with a certificate that
//! holds each result against its limit.

use super::cashier::number;
use super::payable::{money_day, money_through, pay_reference};
use super::{audit_for, lookup, validate};
use crate::dto::{
    EnvAcceptance, EnvCustomer, EnvCustomerInput, EnvLimit, EnvLimitInput, EnvParameter,
    EnvParameterInput, EnvPaymentInput, EnvReason, EnvRelease, EnvResults, EnvSample,
    EnvSampleDetail, EnvSampleInput, EnvSampleKind, EnvSampleKindInput, EnvSampleQuery, EnvTest,
};
use crate::state::Tx;
use crate::usecase::finance::{Record, record, undo};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::envlab::{
    self as repo, CustomerRow, LimitRow, NewPayment, NewRequest, ParameterRow, RequestFilter,
    RequestRow, SampleKindRow, TestRow,
};
use rosela_db::repo::{audit, core};
use rosela_domain::envlab::{EnvCategory, EnvStatus, meets};
use rosela_domain::finance::{JournalSource, SERVICE_INCOME};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    let f = FacilityId(facility);
    if !p.can(f, codes::ENVLAB_VALIDATE) && !p.can(f, codes::ENVLAB_PAYMENT) {
        p.require(f, codes::ENVLAB_MANAGE)?;
    }
    Ok(())
}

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

// ----- lists -----------------------------------------------------------------------------

fn customer_dto(r: CustomerRow) -> EnvCustomer {
    EnvCustomer {
        id: r.id,
        name: r.name,
        business: r.business,
        address: r.address,
        phone: r.phone,
        contact: r.contact,
        is_active: r.is_active,
    }
}

pub async fn customers(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<EnvCustomer>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::customers(&mut tx, facility).await?;
    Ok(rows.into_iter().map(customer_dto).collect())
}

pub async fn add_customer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &EnvCustomerInput,
) -> AppResult<EnvCustomer> {
    put_customer(app, meta, p, facility, None, input).await
}

pub async fn save_customer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvCustomerInput,
) -> AppResult<EnvCustomer> {
    put_customer(app, meta, p, facility, Some(id), input).await
}

async fn put_customer(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &EnvCustomerInput,
) -> AppResult<EnvCustomer> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let row = CustomerRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name: validate::required("name", &input.name, 200)?,
        business: validate::optional("business", input.business.as_deref(), 120)?,
        address: validate::optional("address", input.address.as_deref(), 300)?,
        phone: validate::optional("phone", input.phone.as_deref(), 30)?,
        contact: validate::optional("contact", input.contact.as_deref(), 120)?,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        customer(&mut tx, facility, id).await?;
    }
    if !repo::save_customer(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("envlab.name_exists"));
    }
    let details = json!({ "name": row.name });
    let on = ("env_customer", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.customer.save",
        on,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(customer_dto(row))
}

async fn customer(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<CustomerRow> {
    repo::customers(tx, facility)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(AppError::NotFound("envlab.customer_not_found"))
}

fn parameter_dto(r: ParameterRow) -> EnvParameter {
    EnvParameter {
        id: r.id,
        name: r.name,
        category: EnvCategory::parse(&r.category).unwrap_or(EnvCategory::Chemistry),
        method: r.method,
        unit: r.unit,
        price: r.price,
        is_active: r.is_active,
    }
}

pub async fn parameters(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<EnvParameter>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::parameters(&mut tx, facility).await?;
    Ok(rows.into_iter().map(parameter_dto).collect())
}

pub async fn add_parameter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &EnvParameterInput,
) -> AppResult<EnvParameter> {
    put_parameter(app, meta, p, facility, None, input).await
}

pub async fn save_parameter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvParameterInput,
) -> AppResult<EnvParameter> {
    put_parameter(app, meta, p, facility, Some(id), input).await
}

async fn put_parameter(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &EnvParameterInput,
) -> AppResult<EnvParameter> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    if input.price.is_sign_negative() || input.price.round_dp(2) != input.price {
        return Err(AppError::invalid("price", "billing.amount_invalid"));
    }
    let row = ParameterRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name: validate::required("name", &input.name, 120)?,
        category: input.category.as_str().to_owned(),
        method: validate::optional("method", input.method.as_deref(), 120)?,
        unit: validate::optional("unit", input.unit.as_deref(), 40)?,
        price: input.price,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id
        && !repo::parameters(&mut tx, facility)
            .await?
            .iter()
            .any(|r| r.id == id)
    {
        return Err(AppError::NotFound("envlab.parameter_not_found"));
    }
    if !repo::save_parameter(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("envlab.name_exists"));
    }
    let details = json!({ "name": row.name, "price": row.price.to_string() });
    let on = ("env_parameter", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.parameter.save",
        on,
        details,
    )
    .await?;
    tx.commit().await?;
    Ok(parameter_dto(row))
}

pub async fn sample_kinds(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<EnvSampleKind>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    all_kinds(&mut tx, facility).await
}

async fn all_kinds(tx: &mut Tx, facility: Uuid) -> AppResult<Vec<EnvSampleKind>> {
    let mut limits: HashMap<Uuid, Vec<EnvLimit>> = HashMap::new();
    for l in repo::limits(tx, facility).await? {
        limits.entry(l.sample_kind_id).or_default().push(EnvLimit {
            parameter_id: l.parameter_id,
            lower_limit: l.lower_limit.map(|v| v.normalize()),
            upper_limit: l.upper_limit.map(|v| v.normalize()),
            expected: l.expected,
        });
    }
    let rows = repo::sample_kinds(tx, facility).await?;
    Ok(rows
        .into_iter()
        .map(|k| EnvSampleKind {
            limits: limits.remove(&k.id).unwrap_or_default(),
            id: k.id,
            name: k.name,
            standard: k.standard,
            is_active: k.is_active,
        })
        .collect())
}

async fn one_kind(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<EnvSampleKind> {
    all_kinds(tx, facility)
        .await?
        .into_iter()
        .find(|k| k.id == id)
        .ok_or(AppError::NotFound("envlab.sample_kind_not_found"))
}

pub async fn add_sample_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &EnvSampleKindInput,
) -> AppResult<EnvSampleKind> {
    put_sample_kind(app, meta, p, facility, None, input).await
}

pub async fn save_sample_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvSampleKindInput,
) -> AppResult<EnvSampleKind> {
    put_sample_kind(app, meta, p, facility, Some(id), input).await
}

/// A limit in numbers or in words, not both.
fn limit(l: &EnvLimitInput) -> AppResult<LimitRow> {
    let expected = validate::optional("limits", l.expected.as_deref(), 120)?;
    let whole = |v: Option<Decimal>| {
        v.is_none_or(|v| v.round_dp(6) == v && v.abs() < Decimal::from(1_000_000_000))
    };
    let numbers = l.lower_limit.is_some() || l.upper_limit.is_some();
    let reversed = matches!((l.lower_limit, l.upper_limit), (Some(a), Some(b)) if a > b);
    if reversed || (numbers && expected.is_some()) || !whole(l.lower_limit) || !whole(l.upper_limit)
    {
        return Err(AppError::invalid("limits", "envlab.limit_invalid"));
    }
    Ok(LimitRow {
        sample_kind_id: Uuid::nil(),
        parameter_id: l.parameter_id,
        lower_limit: l.lower_limit,
        upper_limit: l.upper_limit,
        expected,
    })
}

async fn put_sample_kind(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &EnvSampleKindInput,
) -> AppResult<EnvSampleKind> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let row = SampleKindRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        name: validate::required("name", &input.name, 120)?,
        standard: validate::optional("standard", input.standard.as_deref(), 300)?,
        is_active: input.is_active,
    };
    let limits = input
        .limits
        .iter()
        .map(limit)
        .collect::<AppResult<Vec<_>>>()?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        one_kind(&mut tx, facility, id).await?;
    }
    let known: HashSet<Uuid> = repo::parameters(&mut tx, facility)
        .await?
        .iter()
        .map(|r| r.id)
        .collect();
    let named: HashSet<Uuid> = limits.iter().map(|l| l.parameter_id).collect();
    if named.len() != limits.len() || !named.is_subset(&known) {
        return Err(AppError::invalid("limits", "envlab.parameters_invalid"));
    }
    if !repo::save_sample_kind(&mut tx, facility, &row, &limits).await? {
        return Err(AppError::Conflict("envlab.name_exists"));
    }
    let details = json!({ "name": row.name, "limits": limits.len() });
    let on = ("env_sample_kind", row.id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.sample_kind.save",
        on,
        details,
    )
    .await?;
    let out = one_kind(&mut tx, facility, row.id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- samples ---------------------------------------------------------------------------

fn sample_dto(r: RequestRow) -> EnvSample {
    EnvSample {
        id: r.id,
        number: r.number,
        customer_id: r.customer_id,
        customer: r.customer,
        customer_address: r.customer_address,
        sample_kind_id: r.sample_kind_id,
        sample_kind: r.sample_kind,
        received_on: r.received_on,
        sampled_on: r.sampled_on,
        sampled_by: r.sampled_by,
        location: r.location,
        description: r.description,
        quantity: r.quantity,
        container: r.container,
        condition: r.condition,
        note: r.note,
        status: EnvStatus::parse(&r.status).unwrap_or(EnvStatus::Received),
        refuse_reason: r.refuse_reason,
        analyst_id: r.analyst_id,
        analyst_name: r.analyst_name,
        due_on: r.due_on,
        return_reason: r.return_reason,
        standard: r.standard,
        conclusion: r.conclusion,
        total: r.total,
        tests: r.tests,
        tested: r.tested,
        failed: r.failed,
        verified_by_name: r.verified_by_name,
        released_at: r.released_at,
        released_by_name: r.released_by_name,
        payment_number: r.payment_number,
        paid_on: r.paid_on,
    }
}

pub async fn samples(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &EnvSampleQuery,
) -> AppResult<Vec<EnvSample>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = RequestFilter {
        status: q.status.map(EnvStatus::as_str),
        customer_id: q.customer_id,
        period: Some(period),
        ..RequestFilter::default()
    };
    let rows = repo::requests(&mut tx, facility, filter).await?;
    Ok(rows
        .into_iter()
        .filter(|r| q.unpaid != Some(true) || (r.payment_id.is_none() && !r.total.is_zero()))
        .map(sample_dto)
        .collect())
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<EnvSampleDetail> {
    let filter = RequestFilter {
        id: Some(id),
        ..RequestFilter::default()
    };
    let row = repo::requests(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("envlab.sample_not_found"))?;
    let tests = repo::tests(tx, facility, id).await?;
    Ok(EnvSampleDetail {
        sample: sample_dto(row),
        tests: tests
            .into_iter()
            .map(|t| EnvTest {
                parameter_id: t.parameter_id,
                name: t.name,
                category: EnvCategory::parse(&t.category).unwrap_or(EnvCategory::Chemistry),
                method: t.method,
                unit: t.unit,
                price: t.price,
                lower_limit: t.lower_limit.map(|v| v.normalize()),
                upper_limit: t.upper_limit.map(|v| v.normalize()),
                expected: t.expected,
                result: t.result,
                meets: t.meets,
                tested_by_name: t.tested_by_name,
            })
            .collect(),
    })
}

pub async fn sample(
    app: &App,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<EnvSampleDetail> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

pub async fn add_sample(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &EnvSampleInput,
) -> AppResult<EnvSampleDetail> {
    put_sample(app, meta, p, facility, None, input).await
}

pub async fn save_sample(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvSampleInput,
) -> AppResult<EnvSampleDetail> {
    put_sample(app, meta, p, facility, Some(id), input).await
}

async fn put_sample(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    i: &EnvSampleInput,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let sampled_by = validate::optional("sampled_by", i.sampled_by.as_deref(), 120)?;
    let location = validate::optional("location", i.location.as_deref(), 200)?;
    let description = validate::optional("description", i.description.as_deref(), 300)?;
    let quantity = validate::optional("quantity", i.quantity.as_deref(), 60)?;
    let container = validate::optional("container", i.container.as_deref(), 120)?;
    let condition = validate::optional("condition", i.condition.as_deref(), 120)?;
    let note = validate::optional("note", i.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let (key, no) = match id {
        Some(id) => {
            expect(&mut tx, facility, id, EnvStatus::Received).await?;
            (id, String::new())
        }
        None => (Uuid::now_v7(), number(&mut tx, facility, "KL").await?),
    };
    customer(&mut tx, facility, i.customer_id).await?;
    one_kind(&mut tx, facility, i.sample_kind_id).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let received_on = i.received_on.unwrap_or(today);
    if received_on > today {
        return Err(AppError::invalid("received_on", "form.observed_in_future"));
    }
    if i.sampled_on.is_some_and(|d| d > received_on) {
        return Err(AppError::invalid("sampled_on", "envlab.sampled_after"));
    }
    let row = NewRequest {
        id: key,
        number: &no,
        customer_id: i.customer_id,
        sample_kind_id: i.sample_kind_id,
        received_on,
        sampled_on: i.sampled_on,
        sampled_by: sampled_by.as_deref(),
        location: location.as_deref(),
        description: description.as_deref(),
        quantity: quantity.as_deref(),
        container: container.as_deref(),
        condition: condition.as_deref(),
        note: note.as_deref(),
    };
    repo::save_request(&mut tx, facility, &row, p.user_id.0).await?;
    let action = "envlab.sample.save";
    log(
        &mut tx,
        meta,
        p,
        facility,
        action,
        ("env_sample", key),
        json!({}),
    )
    .await?;
    let out = detail(&mut tx, facility, key).await?;
    tx.commit().await?;
    Ok(out)
}

/// Locks a sample that must have this status.
async fn expect(tx: &mut Tx, facility: Uuid, id: Uuid, status: EnvStatus) -> AppResult<()> {
    let found = repo::lock_request(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("envlab.sample_not_found"))?;
    if found != status.as_str() {
        return Err(AppError::Conflict("envlab.sample_moved_on"));
    }
    Ok(())
}

pub async fn refuse(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvReason,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    expect(&mut tx, facility, id, EnvStatus::Received).await?;
    repo::refuse(&mut tx, facility, id, &reason, p.user_id.0).await?;
    let details = json!({ "reason": reason });
    let on = ("env_sample", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.sample.refuse",
        on,
        details,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Accepts a sample for the tests chosen, with the limits of its kind and
/// the prices of today.
pub async fn accept(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvAcceptance,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    expect(&mut tx, facility, id, EnvStatus::Received).await?;
    let sample = detail(&mut tx, facility, id).await?.sample;
    if input.due_on.is_some_and(|d| d < sample.received_on) {
        return Err(AppError::invalid("due_on", "envlab.due_before_received"));
    }
    if let Some(e) = input.analyst_id {
        core::get_employee(&mut tx, facility, e)
            .await?
            .filter(|e| e.is_active)
            .ok_or(AppError::invalid("analyst_id", "core.employee_not_found"))?;
    }
    let kind = one_kind(&mut tx, facility, sample.sample_kind_id).await?;
    let known = repo::parameters(&mut tx, facility).await?;
    let chosen: HashSet<Uuid> = input.parameter_ids.iter().copied().collect();
    let tests: Vec<TestRow> = known
        .into_iter()
        .filter(|k| k.is_active && chosen.contains(&k.id))
        .map(|k| {
            let l = kind.limits.iter().find(|l| l.parameter_id == k.id);
            TestRow {
                parameter_id: k.id,
                name: k.name,
                category: k.category,
                method: k.method,
                unit: k.unit,
                price: k.price,
                lower_limit: l.and_then(|l| l.lower_limit),
                upper_limit: l.and_then(|l| l.upper_limit),
                expected: l.and_then(|l| l.expected.clone()),
                result: None,
                meets: None,
                tested_by: None,
                tested_by_name: None,
            }
        })
        .collect();
    if tests.is_empty() || tests.len() != input.parameter_ids.len() {
        return Err(AppError::invalid(
            "parameter_ids",
            "envlab.parameters_invalid",
        ));
    }
    let by = p.user_id.0;
    repo::accept(
        &mut tx,
        facility,
        id,
        &tests,
        input.analyst_id,
        input.due_on,
        by,
    )
    .await?;
    let details = json!({ "tests": tests.len() });
    let on = ("env_sample", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.sample.accept",
        on,
        details,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn save_results(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvResults,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    expect(&mut tx, facility, id, EnvStatus::Testing).await?;
    let tests = repo::tests(&mut tx, facility, id).await?;
    for r in &input.results {
        let t = tests
            .iter()
            .find(|t| t.parameter_id == r.parameter_id)
            .ok_or(AppError::invalid("results", "envlab.parameters_invalid"))?;
        let result = validate::optional("results", r.result.as_deref(), 60)?;
        let ok = result
            .as_deref()
            .and_then(|v| meets(v, t.lower_limit, t.upper_limit, t.expected.as_deref()));
        let (text, by) = (result.as_deref(), p.user_id.0);
        repo::save_result(&mut tx, facility, id, r.parameter_id, text, ok, by).await?;
    }
    let details = json!({ "results": input.results.len() });
    let on = ("env_sample", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.result.save",
        on,
        details,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Verifies the results. Nobody checks what they entered themselves.
pub async fn verify(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_VALIDATE)?;
    let mut tx = app.facility_tx(facility).await?;
    expect(&mut tx, facility, id, EnvStatus::Testing).await?;
    let tests = repo::tests(&mut tx, facility, id).await?;
    if tests.iter().any(|t| t.result.is_none()) {
        return Err(AppError::Conflict("envlab.results_incomplete"));
    }
    if tests.iter().any(|t| t.tested_by == Some(p.user_id.0)) {
        return Err(AppError::Conflict("envlab.own_results"));
    }
    step(&mut tx, meta, p, facility, id, EnvStatus::Verified, None).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Sends the results back to the analyst.
pub async fn send_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvReason,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_VALIDATE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = repo::lock_request(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("envlab.sample_not_found"))?;
    if !matches!(
        EnvStatus::parse(&status),
        Some(EnvStatus::Testing | EnvStatus::Verified)
    ) {
        return Err(AppError::Conflict("envlab.sample_moved_on"));
    }
    step(
        &mut tx,
        meta,
        p,
        facility,
        id,
        EnvStatus::Testing,
        Some(&reason),
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Releases verified results. From here on the certificate stands.
pub async fn release(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvRelease,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_VALIDATE)?;
    let conclusion = validate::optional("conclusion", input.conclusion.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    expect(&mut tx, facility, id, EnvStatus::Verified).await?;
    let said = conclusion.as_deref();
    step(&mut tx, meta, p, facility, id, EnvStatus::Released, said).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

async fn step(
    tx: &mut Tx,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    to: EnvStatus,
    note: Option<&str>,
) -> AppResult<()> {
    repo::set_status(tx, facility, id, to.as_str(), note, p.user_id.0).await?;
    let details = json!({ "status": to, "note": note });
    let on = ("env_sample", id);
    log(tx, meta, p, facility, "envlab.sample.status", on, details).await
}

// ----- payment ---------------------------------------------------------------------------

/// Takes the whole price of a sample's tests.
pub async fn pay(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvPaymentInput,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_PAYMENT)?;
    let reference = pay_reference(input.method, input.reference.as_deref())?;
    let mut tx = app.facility_tx(facility).await?;
    repo::lock_request(&mut tx, facility, id).await?;
    let s = detail(&mut tx, facility, id).await?.sample;
    if s.total.is_zero() {
        return Err(AppError::Conflict("envlab.nothing_to_pay"));
    }
    if s.payment_number.is_some() {
        return Err(AppError::Conflict("envlab.already_paid"));
    }
    let day = money_day(&mut tx, facility, "paid_on", input.paid_on).await?;
    let through = money_through(&mut tx, facility, input.method, input.account_id).await?;
    let no = number(&mut tx, facility, "KP").await?;
    let payment = NewPayment {
        id: Uuid::now_v7(),
        number: &no,
        request_id: id,
        paid_on: day,
        amount: s.total,
        method: input.method.as_str(),
        account_id: input.account_id,
        reference: reference.as_deref(),
    };
    repo::insert_payment(&mut tx, facility, &payment, p.user_id.0).await?;
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::EnvTest,
            source_id: payment.id,
            date: day,
            description: &format!("Uji sampel lingkungan {}: {}", s.number, s.customer),
            lines: vec![(through, s.total), (SERVICE_INCOME.to_owned(), -s.total)],
            by: Some(p.user_id.0),
        },
    )
    .await?;
    let details = json!({ "number": no, "amount": s.total.to_string() });
    let on = ("env_sample", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.payment.create",
        on,
        details,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn void_payment(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &EnvReason,
) -> AppResult<EnvSampleDetail> {
    p.require(FacilityId(facility), codes::ENVLAB_PAYMENT)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let (payment, no) = repo::void_payment(&mut tx, facility, id, &reason, p.user_id.0)
        .await?
        .ok_or(AppError::Conflict("envlab.not_paid"))?;
    undo(
        &mut tx,
        facility,
        JournalSource::EnvTest,
        JournalSource::EnvTestVoid,
        payment,
        &format!("Pembatalan {no}: {reason}"),
        p.user_id.0,
    )
    .await?;
    let details = json!({ "number": no, "reason": reason });
    let on = ("env_sample", id);
    log(
        &mut tx,
        meta,
        p,
        facility,
        "envlab.payment.void",
        on,
        details,
    )
    .await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}
