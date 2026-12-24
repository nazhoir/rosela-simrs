// SPDX-License-Identifier: AGPL-3.0-or-later
//! The laboratory: the test list, ordering during an examination, the
//! work list, specimen collection, results, validation and corrections.
//!
//! An order moves ordered → collected → resulted → validated. Only a
//! validated order is released: the doctor sees its results in the record,
//! it is sent to SATUSEHAT, and a later change is a correction with a
//! reason that keeps the earlier value.

use super::{audit, validate};
use crate::dto::{
    CancelOrderInput, LabOrder, LabOrderEntry, LabOrderInput, LabOrderItem, LabQuery, LabResult,
    LabTest, LabTestInput, ResultsInput, ValidateInput,
};
use crate::state::Tx;
use crate::usecase::clinical::visit_for_change;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::core;
use rosela_db::repo::lab::{self as repo, ItemRow, OrderRow, ResultRow, TestRow};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::lab::{
    LabOrderStatus, Priority, Range, ResultFlag, Specimen, ValueType, order_number,
};
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use std::collections::HashSet;
use std::str::FromStr;
use uuid::Uuid;

fn test_dto(t: TestRow) -> LabTest {
    LabTest {
        id: t.id,
        code: t.code,
        name: t.name,
        section: t.section,
        specimen: Specimen::parse(&t.specimen).unwrap_or(Specimen::Other),
        value_type: ValueType::parse(&t.value_type).unwrap_or(ValueType::Text),
        unit: t.unit,
        reference_low: t.reference_low,
        reference_high: t.reference_high,
        reference_text: t.reference_text,
        critical_low: t.critical_low,
        critical_high: t.critical_high,
        loinc_code: t.loinc_code,
        tariff_id: t.tariff_id,
        position: t.position,
        is_active: t.is_active,
    }
}

fn fill_test(row: &mut TestRow, input: &LabTestInput) -> AppResult<()> {
    row.name = validate::required("name", &input.name, 200)?;
    row.section = validate::required("section", &input.section, 80)?;
    row.specimen = input.specimen.as_str().into();
    row.value_type = input.value_type.as_str().into();
    row.unit = validate::optional("unit", input.unit.as_deref(), 30)?;
    row.reference_text =
        validate::optional("reference_text", input.reference_text.as_deref(), 200)?;
    row.loinc_code = validate::optional("loinc_code", input.loinc_code.as_deref(), 20)?;
    row.tariff_id = input.tariff_id;
    row.position = input.position;
    row.is_active = input.is_active;
    let numbers = [
        input.reference_low,
        input.reference_high,
        input.critical_low,
        input.critical_high,
    ];
    if input.value_type == ValueType::Text {
        if numbers.iter().any(Option::is_some) {
            return Err(AppError::invalid("reference_low", "lab.range_for_text"));
        }
    } else {
        let range = Range {
            low: input.reference_low,
            high: input.reference_high,
            critical_low: input.critical_low,
            critical_high: input.critical_high,
        };
        if !range.is_consistent() {
            return Err(AppError::invalid("reference_low", "lab.range_invalid"));
        }
    }
    row.reference_low = input.reference_low;
    row.reference_high = input.reference_high;
    row.critical_low = input.critical_low;
    row.critical_high = input.critical_high;
    Ok(())
}

async fn check_tariff(tx: &mut Tx, facility: Uuid, id: Option<Uuid>) -> AppResult<()> {
    if let Some(id) = id
        && !core::list_tariffs(tx, facility)
            .await?
            .iter()
            .any(|t| t.id == id && t.is_active)
    {
        return Err(AppError::invalid("tariff_id", "billing.tariff_not_found"));
    }
    Ok(())
}

pub async fn list_tests(
    app: &App,
    p: &Principal,
    facility: Uuid,
    all: bool,
) -> AppResult<Vec<LabTest>> {
    if !p.can(FacilityId(facility), codes::LAB_ORDER_CREATE) {
        p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_tests(&mut tx, facility, !all)
        .await?
        .into_iter()
        .map(test_dto)
        .collect())
}

pub async fn create_test(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &LabTestInput,
) -> AppResult<LabTest> {
    p.require(FacilityId(facility), codes::LAB_TEST_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let mut row = TestRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: String::new(),
        section: String::new(),
        specimen: String::new(),
        value_type: String::new(),
        unit: None,
        reference_low: None,
        reference_high: None,
        reference_text: None,
        critical_low: None,
        critical_high: None,
        loinc_code: None,
        tariff_id: None,
        position: 0,
        is_active: true,
    };
    fill_test(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    check_tariff(&mut tx, facility, row.tariff_id).await?;
    repo::insert_test(&mut tx, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "lab.test.create",
        "lab_test",
    );
    r.resource_id = Some(row.id.to_string());
    r.details = serde_json::json!({ "code": row.code });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(test_dto(row))
}

pub async fn update_test(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &LabTestInput,
) -> AppResult<LabTest> {
    p.require(FacilityId(facility), codes::LAB_TEST_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_test(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("lab.test_not_found"))?;
    fill_test(&mut row, input)?;
    check_tariff(&mut tx, facility, row.tariff_id).await?;
    repo::update_test(&mut tx, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "lab.test.update",
        "lab_test",
    );
    r.resource_id = Some(id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(test_dto(row))
}

// ----- orders ---------------------------------------------------------------------

fn entry_dto(o: &OrderRow) -> LabOrderEntry {
    LabOrderEntry {
        id: o.id,
        number: o.number.clone(),
        visit_id: o.visit_id,
        patient_id: o.patient_id,
        mrn: o.mrn.clone(),
        patient_name: o.patient_name.clone(),
        sex: Sex::parse(&o.sex).unwrap_or(Sex::Unknown),
        age_years: age_on(o.birth_date, o.visit_date),
        unit_name: o.unit_name.clone(),
        queue_code: o.queue_code.clone(),
        ordered_by_name: o.ordered_by_name.clone(),
        ordered_at: o.ordered_at,
        priority: Priority::parse(&o.priority).unwrap_or(Priority::Routine),
        status: LabOrderStatus::parse(&o.status).unwrap_or(LabOrderStatus::Ordered),
        item_count: o.item_count,
    }
}

fn result_dto(r: &ResultRow) -> LabResult {
    LabResult {
        value_numeric: r.value_numeric.map(|d| d.normalize()),
        value_text: r.value_text.clone(),
        flag: ResultFlag::parse(&r.flag).unwrap_or(ResultFlag::Normal),
        note: r.note.clone(),
        entered_by_name: r.entered_by_name.clone(),
        entered_at: r.entered_at,
        correction_reason: r.correction_reason.clone(),
    }
}

/// The reference as the report prints it.
pub(crate) fn reference_of(i: &ItemRow) -> Option<String> {
    let range = match (i.reference_low, i.reference_high) {
        (Some(l), Some(h)) => Some(format!("{} - {}", l.normalize(), h.normalize())),
        (Some(l), None) => Some(format!(">= {}", l.normalize())),
        (None, Some(h)) => Some(format!("<= {}", h.normalize())),
        (None, None) => None,
    };
    match (range, i.reference_text.clone()) {
        (Some(r), Some(t)) => Some(format!("{r} ({t})")),
        (r, t) => r.or(t),
    }
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<LabOrder> {
    let o = repo::orders(tx, facility, None, None, Some(id), None)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("lab.order_not_found"))?;
    build(tx, facility, o).await
}

async fn build(tx: &mut Tx, facility: Uuid, o: OrderRow) -> AppResult<LabOrder> {
    let items = repo::items_of(tx, facility, o.id).await?;
    let results = repo::results_of(tx, facility, o.id).await?;
    let mut has_critical = false;
    let items = items
        .into_iter()
        .map(|i| {
            let mut mine = results.iter().filter(|r| r.order_item_id == i.id);
            let current = mine.next().map(result_dto);
            if current.as_ref().is_some_and(|r| r.flag.is_critical()) {
                has_critical = true;
            }
            LabOrderItem {
                id: i.id,
                test_id: i.test_id,
                reference: reference_of(&i),
                test_name: i.test_name,
                section: i.section,
                specimen: Specimen::parse(&i.specimen).unwrap_or(Specimen::Other),
                value_type: ValueType::parse(&i.value_type).unwrap_or(ValueType::Text),
                unit: i.unit,
                result: current,
                replaced: mine.map(result_dto).collect(),
            }
        })
        .collect();
    Ok(LabOrder {
        entry: entry_dto(&o),
        clinical_note: o.clinical_note,
        collected_at: o.collected_at,
        collected_by_name: o.collected_by_name,
        validated_at: o.validated_at,
        validated_by_name: o.validated_by_name,
        conclusion: o.conclusion,
        cancelled_reason: o.cancelled_reason,
        has_critical,
        items,
    })
}

fn order_audit(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
) -> rosela_audit::AuditRecord {
    let mut r = audit(meta, Some(p.user_id.0), Some(facility), action, "lab_order");
    r.resource_id = Some(id.to_string());
    r
}

/// Orders tests for a visit during its examination.
pub async fn order(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &LabOrderInput,
) -> AppResult<LabOrder> {
    p.require(FacilityId(facility), codes::LAB_ORDER_CREATE)?;
    if input.test_ids.is_empty() || input.test_ids.len() > 60 {
        return Err(AppError::invalid("test_ids", "lab.tests_required"));
    }
    let unique: HashSet<_> = input.test_ids.iter().collect();
    if unique.len() != input.test_ids.len() {
        return Err(AppError::invalid("test_ids", "lab.duplicate_test"));
    }
    let note = validate::optional("clinical_note", input.clinical_note.as_deref(), 1000)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = visit_for_change(&mut tx, facility, visit_id).await?;
    let mut tests = Vec::new();
    for id in &input.test_ids {
        let t = repo::get_test(&mut tx, facility, *id)
            .await?
            .filter(|t| t.is_active)
            .ok_or(AppError::NotFound("lab.test_not_found"))?;
        tests.push(t);
    }
    let today = core::facility_today(&mut tx, facility).await?.0;
    let n = repo::next_number(&mut tx, facility, today.year()).await?;
    let number = order_number("LAB", today.year(), n);
    let id = Uuid::now_v7();
    repo::insert_order(
        &mut tx,
        id,
        facility,
        &number,
        v.id,
        v.patient_id,
        p.user_id.0,
        input.priority.as_str(),
        note.as_deref(),
    )
    .await?;
    for (n, t) in tests.iter().enumerate() {
        repo::insert_item(
            &mut tx,
            facility,
            id,
            t,
            i16::try_from(n + 1).unwrap_or(i16::MAX),
        )
        .await?;
    }
    let mut r = order_audit(meta, p, facility, "lab.order.create", id);
    r.details = serde_json::json!({ "number": number, "tests": tests.len(), "visit_id": v.id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    app.events
        .to_facility(
            facility,
            crate::events::Topic::Billing,
            crate::events::Event::billing_changed(v.id),
        )
        .await;
    Ok(out)
}

/// The laboratory's orders of a day, newest first.
pub async fn work_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &LabQuery,
) -> AppResult<Vec<LabOrderEntry>> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = match q.date {
        Some(d) => d,
        None => core::facility_today(&mut tx, facility).await?.0,
    };
    let status = q.status.map(|s| s.as_str());
    Ok(
        repo::orders(&mut tx, facility, Some(day), None, None, status)
            .await?
            .iter()
            .map(entry_dto)
            .collect(),
    )
}

/// The orders of a visit with their results; results before validation
/// are left out for readers who do not work in the laboratory.
pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Vec<LabOrder>> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let lab_staff = p.can(FacilityId(facility), codes::LAB_RESULT_WRITE);
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::orders(&mut tx, facility, None, Some(visit_id), None, None).await?;
    let mut out = Vec::new();
    for o in rows {
        let mut order = build(&mut tx, facility, o).await?;
        if !lab_staff && order.entry.status != LabOrderStatus::Validated {
            for item in &mut order.items {
                item.result = None;
                item.replaced.clear();
            }
            order.has_critical = false;
        }
        out.push(order);
    }
    Ok(out)
}

/// One order. Opening it is logged, as it shows results.
pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<LabOrder> {
    p.require(FacilityId(facility), codes::LAB_ORDER_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = load(&mut tx, facility, id).await?;
    let r = order_audit(meta, p, facility, "lab.order.read", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

async fn locked(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<LabOrderStatus> {
    let s = repo::lock_status(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("lab.order_not_found"))?;
    Ok(LabOrderStatus::parse(&s).unwrap_or(LabOrderStatus::Cancelled))
}

/// The specimen was taken and labelled.
pub async fn collect(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<LabOrder> {
    p.require(FacilityId(facility), codes::LAB_RESULT_WRITE)?;
    let mut tx = app.facility_tx(facility).await?;
    if locked(&mut tx, facility, id).await? != LabOrderStatus::Ordered {
        return Err(AppError::Conflict("lab.status_changed"));
    }
    repo::set_collected(&mut tx, facility, id, p.user_id.0).await?;
    let r = order_audit(meta, p, facility, "lab.order.collect", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Enters values. Before validation a value may be replaced freely; after
/// it, every change needs a correction reason and is sent again as a
/// corrected report. When every test has a value the order is resulted.
pub async fn enter_results(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ResultsInput,
) -> AppResult<LabOrder> {
    p.require(FacilityId(facility), codes::LAB_RESULT_WRITE)?;
    if input.items.is_empty() {
        return Err(AppError::invalid("items", "lab.results_required"));
    }
    let reason = validate::optional("correction_reason", input.correction_reason.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let status = locked(&mut tx, facility, id).await?;
    let correcting = match status {
        LabOrderStatus::Collected | LabOrderStatus::Resulted => false,
        LabOrderStatus::Validated => true,
        LabOrderStatus::Ordered => return Err(AppError::Conflict("lab.not_collected")),
        LabOrderStatus::Cancelled => return Err(AppError::Conflict("lab.status_changed")),
    };
    if correcting && reason.is_none() {
        return Err(AppError::invalid(
            "correction_reason",
            "lab.correction_reason_required",
        ));
    }
    let items = repo::items_of(&mut tx, facility, id).await?;
    let mut seen = HashSet::new();
    for given in &input.items {
        if !seen.insert(given.order_item_id) {
            return Err(AppError::invalid("items", "lab.duplicate_test"));
        }
        let item = items
            .iter()
            .find(|i| i.id == given.order_item_id)
            .ok_or(AppError::invalid("items", "lab.item_not_in_order"))?;
        let note = validate::optional("note", given.note.as_deref(), 500)?;
        let (numeric, text, flag) = if item.value_type == ValueType::Numeric.as_str() {
            let v = Decimal::from_str(given.value.trim().replace(',', ".").as_str())
                .map_err(|_| AppError::invalid("value", "lab.value_not_numeric"))?;
            let range = Range {
                low: item.reference_low,
                high: item.reference_high,
                critical_low: item.critical_low,
                critical_high: item.critical_high,
            };
            (Some(v.round_dp(4)), None, range.flag(v))
        } else {
            let t = validate::required("value", &given.value, 500)?;
            let flag = if given.abnormal {
                ResultFlag::Abnormal
            } else {
                ResultFlag::Normal
            };
            (None, Some(t), flag)
        };
        repo::insert_result(
            &mut tx,
            facility,
            item.id,
            numeric,
            text.as_deref(),
            flag.as_str(),
            note.as_deref(),
            p.user_id.0,
            if correcting { reason.as_deref() } else { None },
        )
        .await?;
    }
    let results = repo::results_of(&mut tx, facility, id).await?;
    let complete = items
        .iter()
        .all(|i| results.iter().any(|r| r.order_item_id == i.id));
    if !correcting {
        let next = if complete {
            LabOrderStatus::Resulted
        } else {
            LabOrderStatus::Collected
        };
        repo::set_status(&mut tx, facility, id, next.as_str()).await?;
    }
    let mut r = order_audit(
        meta,
        p,
        facility,
        if correcting {
            "lab.result.correct"
        } else {
            "lab.result.enter"
        },
        id,
    );
    r.details = serde_json::json!({ "items": input.items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    if correcting {
        crate::usecase::satusehat::queue_report(
            &mut tx,
            facility,
            "laboratory",
            id,
            out.entry.visit_id,
            true,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(out)
}

/// Releases the results. The validator must not be the one who entered
/// all of them alone, unless they hold both permissions on purpose: a
/// second look is the point, so a doctor or senior analyst validates.
pub async fn validate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ValidateInput,
) -> AppResult<LabOrder> {
    p.require(FacilityId(facility), codes::LAB_RESULT_VALIDATE)?;
    let conclusion = validate::optional("conclusion", input.conclusion.as_deref(), 2000)?;
    let mut tx = app.facility_tx(facility).await?;
    match locked(&mut tx, facility, id).await? {
        LabOrderStatus::Resulted => {}
        LabOrderStatus::Ordered | LabOrderStatus::Collected => {
            return Err(AppError::Conflict("lab.results_incomplete"));
        }
        _ => return Err(AppError::Conflict("lab.status_changed")),
    }
    repo::set_validated(&mut tx, facility, id, p.user_id.0, conclusion.as_deref()).await?;
    let r = order_audit(meta, p, facility, "lab.order.validate", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    crate::usecase::satusehat::queue_report(
        &mut tx,
        facility,
        "laboratory",
        id,
        out.entry.visit_id,
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(out)
}

/// Cancels an order that has no released results, with a reason. A
/// cancelled order is not charged.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelOrderInput,
) -> AppResult<LabOrder> {
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let o = repo::orders(&mut tx, facility, None, None, Some(id), None)
        .await?
        .into_iter()
        .next()
        .ok_or(AppError::NotFound("lab.order_not_found"))?;
    // The doctor who ordered, or the laboratory.
    if o.ordered_by != p.user_id.0 {
        p.require(FacilityId(facility), codes::LAB_RESULT_WRITE)?;
    } else {
        p.require(FacilityId(facility), codes::LAB_ORDER_CREATE)?;
    }
    match locked(&mut tx, facility, id).await? {
        LabOrderStatus::Validated => return Err(AppError::Conflict("lab.already_validated")),
        LabOrderStatus::Cancelled => return Err(AppError::Conflict("lab.status_changed")),
        _ => {}
    }
    repo::set_cancelled(&mut tx, facility, id, p.user_id.0, &reason).await?;
    let r = order_audit(meta, p, facility, "lab.order.cancel", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    app.events
        .to_facility(
            facility,
            crate::events::Topic::Billing,
            crate::events::Event::billing_changed(o.visit_id),
        )
        .await;
    Ok(out)
}
