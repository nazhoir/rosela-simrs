// SPDX-License-Identifier: AGPL-3.0-or-later
//! The outpatient cashier for self-paying patients.
//!
//! The flow of phase 1 is polyclinic, pharmacy, cashier: an invoice is paid
//! once the examination finished and its drugs were handed over, so the
//! patient pays once for everything. Each invoice is paid in full, in cash
//! or by card on the facility's EDC terminal.

use super::{audit_for, cashier, lookup, validate};
use crate::dto::{
    CashierDay, CashierEntry, Invoice, InvoiceLine, PatientSummary, Payment, PaymentInput,
    Received, UnitTariff, UnitTariffInput,
};
use crate::events::Topic;
use crate::state::Tx;
use crate::usecase::patients::mask_nik;
use crate::usecase::visits::visit_dto;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::billing::{self as repo, Charge, InvoiceRow, LineRow, PaymentRow};
use rosela_db::repo::visit::{self as visits, VisitView};
use rosela_db::repo::{core, patient};
use rosela_domain::billing::{
    BillingWait, InvoiceStatus, LineKind, PaymentMethod, cash_change, check_edc_reference,
    invoice_number, split_payment,
};
use rosela_domain::emr::PrescriptionStatus;
use rosela_domain::ids::FacilityId;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::visit::{Payer, VisitStatus};
use rust_decimal::Decimal;
use uuid::Uuid;

/// What a visit still waits for before payment.
fn waiting_for(visit_status: &str, prescription: Option<&str>) -> Option<BillingWait> {
    if visit_status != VisitStatus::Finished.as_str() {
        return Some(BillingWait::Examination);
    }
    match prescription.and_then(PrescriptionStatus::parse) {
        Some(PrescriptionStatus::Submitted | PrescriptionStatus::Reviewed) => {
            Some(BillingWait::Pharmacy)
        }
        _ => None,
    }
}

fn wait_error(w: BillingWait) -> AppError {
    match w {
        BillingWait::Examination => AppError::Conflict("billing.examination_open"),
        BillingWait::Pharmacy => AppError::Conflict("billing.pharmacy_pending"),
    }
}

pub async fn unit_tariffs(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<UnitTariff>> {
    p.require(FacilityId(facility), codes::TARIFF_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_unit_tariffs(&mut tx, facility)
        .await?
        .into_iter()
        .map(|r| UnitTariff {
            unit_id: r.unit_id,
            unit_name: r.unit_name,
            registration_tariff_id: r.registration_tariff_id,
            consultation_tariff_id: r.consultation_tariff_id,
        })
        .collect())
}

/// Chooses the tariffs a polyclinic charges for every visit. Visits
/// already paid keep what they were charged.
pub async fn set_unit_tariff(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    unit_id: Uuid,
    input: &UnitTariffInput,
) -> AppResult<UnitTariff> {
    p.require(FacilityId(facility), codes::TARIFF_ASSIGN)?;
    let mut tx = app.facility_tx(facility).await?;
    let unit = core::get_unit(&mut tx, facility, unit_id)
        .await?
        .filter(|u| u.kind == "outpatient" || u.kind == "inpatient")
        .ok_or(AppError::NotFound("core.unit_not_found"))?;
    let tariffs = core::list_tariffs(&mut tx, facility).await?;
    for (field, id) in [
        ("registration_tariff_id", input.registration_tariff_id),
        ("consultation_tariff_id", input.consultation_tariff_id),
    ] {
        if let Some(id) = id
            && !tariffs.iter().any(|t| t.id == id && t.is_active)
        {
            return Err(AppError::invalid(field, "billing.tariff_not_found"));
        }
    }
    repo::set_unit_tariff(
        &mut tx,
        facility,
        unit_id,
        input.registration_tariff_id,
        input.consultation_tariff_id,
    )
    .await?;
    let r = audit_for(meta, p, facility, "billing.tariff.assign", "unit", unit_id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(UnitTariff {
        unit_id,
        unit_name: unit.name,
        registration_tariff_id: input.registration_tariff_id,
        consultation_tariff_id: input.consultation_tariff_id,
    })
}

/// The visits of a day with what they owe, and the money received that day.
pub async fn day(
    app: &App,
    p: &Principal,
    facility: Uuid,
    date: Option<time::Date>,
) -> AppResult<CashierDay> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, date).await?;
    let rows = repo::cashier_day(&mut tx, facility, day).await?;
    let received = repo::received_on(&mut tx, facility, day).await?;
    Ok(CashierDay {
        date: day,
        entries: rows
            .into_iter()
            .map(|r| CashierEntry {
                waiting_for: waiting_for(&r.visit_status, r.prescription_status.as_deref()),
                visit_id: r.visit_id,
                patient_id: r.patient_id,
                mrn: r.mrn,
                patient_name: r.patient_name,
                payer: Payer::parse(&r.payer).unwrap_or(Payer::SelfPay),
                unit_name: r.unit_name,
                queue_code: r.queue_code,
                visit_status: VisitStatus::parse(&r.visit_status).unwrap_or(VisitStatus::Waiting),
                prescription_status: r
                    .prescription_status
                    .as_deref()
                    .and_then(PrescriptionStatus::parse),
                invoice_id: r.invoice_id,
                invoice_number: r.invoice_number,
                invoice_status: r.invoice_status.as_deref().and_then(InvoiceStatus::parse),
                total: r.total,
            })
            .collect(),
        received: received
            .into_iter()
            .filter_map(|(m, count, amount)| {
                Some(Received {
                    method: PaymentMethod::parse(&m)?,
                    count,
                    amount,
                })
            })
            .collect(),
    })
}

/// What the visit owes now: its polyclinic's tariffs, procedures with a
/// tariff, the drugs handed over, the laboratory and radiology
/// examinations ordered and the operations completed.
pub(crate) async fn charges(
    tx: &mut Tx,
    facility: Uuid,
    v: &visits::VisitView,
) -> AppResult<(Vec<LineRow>, Decimal)> {
    use rosela_db::repo::inpatient as ward;
    let (registration, consultation) = repo::unit_charges(tx, facility, v.unit_id).await?;
    let mut all: Vec<(LineKind, Charge)> = Vec::new();
    if let Some(c) = registration {
        all.push((LineKind::Registration, c));
    }
    let doctors = ward::doctors_of(tx, facility, v.id).await?;
    let stays = if doctors.is_some() {
        ward::stays_of(tx, facility, v.id).await?
    } else {
        Vec::new()
    };
    if let Some(doctors) = doctors {
        all.extend(inpatient_charges(tx, facility, v.id, &stays, doctors, consultation).await?);
    } else if let Some(c) = consultation
        && v.exam_started_at.is_some()
    {
        all.push((LineKind::Consultation, c));
    }
    for c in repo::procedure_charges(tx, facility, v.id).await? {
        all.push((LineKind::Procedure, c));
    }
    for c in repo::drug_charges(tx, facility, v.id).await? {
        all.push((LineKind::Drug, c));
    }
    for c in repo::lab_charges(tx, facility, v.id).await? {
        all.push((LineKind::Laboratory, c));
    }
    for c in rosela_db::repo::lab_study::charges(tx, facility, v.id).await? {
        all.push((LineKind::Laboratory, c));
    }
    for c in repo::radiology_charges(tx, facility, v.id).await? {
        all.push((LineKind::Radiology, c));
    }
    for c in rosela_db::repo::surgery::charges(tx, facility, v.id).await? {
        all.push((LineKind::Surgery, c));
    }
    // The doctor of the visit did what names nobody else.
    let mut own_doctor = doctors
        .map(|(attending, _)| attending)
        .or(v.practitioner_id);
    if own_doctor.is_none() {
        own_doctor = ward::doctor_visit_days(tx, facility, v.id)
            .await?
            .into_iter()
            .find_map(|(_, _, employee)| employee);
    }
    for (kind, c) in &mut all {
        if matches!(kind, LineKind::Consultation | LineKind::Procedure) {
            c.doctor_id = c.doctor_id.or(own_doctor);
        }
    }
    apply_prices(tx, facility, &v.payer, &stays, &mut all).await?;
    // Discounts come last and never take the total below zero.
    let mut left: Decimal = all
        .iter()
        .map(|(_, c)| (c.quantity * c.unit_price).round_dp(2))
        .sum();
    for a in rosela_db::repo::cashier::adjustments(tx, facility, v.id).await? {
        let discount = a.kind == "discount";
        let amount = if discount {
            -a.amount.min(left)
        } else {
            a.amount
        };
        left += amount;
        all.push((
            if discount {
                LineKind::Discount
            } else {
                LineKind::Extra
            },
            Charge {
                source_id: a.id,
                description: a.description,
                quantity: Decimal::ONE,
                unit_price: amount,
                ..Charge::default()
            },
        ));
    }
    let mut total = Decimal::ZERO;
    let lines = all
        .into_iter()
        .enumerate()
        .map(|(n, (kind, c))| {
            let amount = (c.quantity * c.unit_price).round_dp(2);
            total += amount;
            LineRow {
                id: Uuid::now_v7(),
                position: i16::try_from(n + 1).unwrap_or(i16::MAX),
                kind: kind.as_str().into(),
                source_id: Some(c.source_id),
                description: c.description,
                quantity: c.quantity,
                unit_price: c.unit_price,
                amount,
                tariff_id: c.tariff_id,
                doctor_id: c.doctor_id,
                nurse_id: c.nurse_id,
                anaesthetist_id: c.anaesthetist_id,
                referrer_id: c.referrer_id,
            }
        })
        .collect();
    Ok((lines, total))
}

/// Uses the price of a tariff for the visit's payer and care class where the
/// facility set one: the most precise counts, a payer's before a class's.
/// The class is that of the bed, for a bed, and of the last bed otherwise.
async fn apply_prices(
    tx: &mut Tx,
    facility: Uuid,
    payer: &str,
    stays: &[rosela_db::repo::inpatient::StayRow],
    all: &mut [(LineKind, Charge)],
) -> AppResult<()> {
    let ids: Vec<Uuid> = all.iter().filter_map(|(_, c)| c.tariff_id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let prices = core::tariff_prices(tx, facility, Some(&ids)).await?;
    for (kind, c) in all {
        let class = stays
            .iter()
            .rfind(|s| *kind != LineKind::Room || s.id == c.source_id)
            .map(|s| s.care_class.as_str());
        let best = prices
            .iter()
            .filter(|p| {
                Some(p.tariff_id) == c.tariff_id
                    && p.payer.as_deref().is_none_or(|x| x == payer)
                    && (p.care_class.is_none() || p.care_class.as_deref() == class)
            })
            .max_by_key(|p| (p.payer.is_some(), p.care_class.is_some()));
        if let Some(p) = best {
            c.unit_price = p.amount;
        }
    }
    Ok(())
}

/// What an inpatient stay adds: each bed at the daily tariff of its care
/// class for the days charged to it, and the ward's consultation tariff for
/// each day a doctor signed a note (visite), per doctor.
async fn inpatient_charges(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
    stays: &[rosela_db::repo::inpatient::StayRow],
    (attending, sender): (Uuid, Option<Uuid>),
    consultation: Option<Charge>,
) -> AppResult<Vec<(LineKind, Charge)>> {
    use rosela_db::repo::inpatient as ward;
    use rosela_domain::inpatient::charged_days;
    let mut out = Vec::new();
    let tariffs = ward::list_class_tariffs(tx, facility).await?;
    let days = charged_days(
        &stays
            .iter()
            .map(|s| (s.start_day, s.end_day))
            .collect::<Vec<_>>(),
    );
    for (s, d) in stays.iter().zip(days) {
        if d == 0 {
            continue;
        }
        if let Some(t) = tariffs.iter().find(|t| t.care_class == s.care_class) {
            out.push((
                LineKind::Room,
                Charge {
                    source_id: s.id,
                    description: format!("{} · {} {}", t.tariff_name, s.room_name, s.bed_code),
                    quantity: Decimal::from(d),
                    unit_price: t.amount,
                    tariff_id: Some(t.tariff_id),
                    doctor_id: Some(attending),
                    referrer_id: sender,
                    ..Charge::default()
                },
            ));
        }
    }
    if let Some(c) = consultation {
        let visits = ward::doctor_visit_days(tx, facility, visit_id).await?;
        let mut doctors: Vec<(String, Option<Uuid>, i64)> = Vec::new();
        for (_, name, employee) in visits {
            match doctors.iter_mut().find(|(n, _, _)| *n == name) {
                Some((_, _, count)) => *count += 1,
                None => doctors.push((name, employee, 1)),
            }
        }
        for (name, employee, count) in doctors {
            out.push((
                LineKind::DoctorVisit,
                Charge {
                    source_id: c.source_id,
                    description: format!("{} · {name}", c.description),
                    quantity: Decimal::from(count),
                    doctor_id: employee,
                    ..c.clone()
                },
            ));
        }
    }
    Ok(out)
}

pub(crate) async fn invoice_dto(
    tx: &mut Tx,
    facility: Uuid,
    inv: InvoiceRow,
) -> AppResult<Invoice> {
    let v = visits::get(tx, facility, inv.visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let pat = patient::get(tx, facility, inv.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let f = core::get_facility(tx, facility)
        .await?
        .ok_or(AppError::NotFound("core.facility_not_found"))?;
    let lines = repo::lines_of(tx, facility, inv.id).await?;
    let payment = repo::payment_of(tx, facility, inv.id).await?;
    let note = rosela_db::repo::cashier::invoice_note(tx, facility).await?;
    Ok(Invoice {
        id: inv.id,
        number: inv.number,
        status: InvoiceStatus::parse(&inv.status).unwrap_or(InvoiceStatus::Open),
        facility_name: f.name,
        patient: PatientSummary {
            id: pat.id,
            mrn: pat.mrn,
            nik_masked: pat.nik.as_deref().map(mask_nik),
            full_name: pat.full_name,
            birth_date: pat.birth_date,
            sex: Sex::parse(&pat.sex).unwrap_or(Sex::Unknown),
            address: pat.address,
        },
        visit: visit_dto(v),
        lines: lines
            .into_iter()
            .map(|l| InvoiceLine {
                kind: LineKind::parse(&l.kind).unwrap_or(LineKind::Procedure),
                description: l.description,
                quantity: l.quantity,
                unit_price: l.unit_price,
                amount: l.amount,
            })
            .collect(),
        total: inv.total,
        created_at: inv.created_at,
        paid_at: inv.paid_at,
        payment: payment.map(|p| Payment {
            method: PaymentMethod::parse(&p.method).unwrap_or(PaymentMethod::Cash),
            amount: p.amount,
            tendered: p.tendered,
            change: p.change,
            edc_reference: p.edc_reference,
            bank_reference: p.bank_reference,
            deposit_amount: p.deposit_amount,
            receivable_amount: p.receivable_amount,
            receiver_name: p.receiver_name,
            received_at: p.received_at,
        }),
        voided_at: inv.voided_at,
        void_reason: inv.void_reason,
        note,
    })
}

pub(crate) async fn ready_visit(
    tx: &mut Tx,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<visits::VisitView> {
    let v = visits::get(tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let rx = repo::prescription_status(tx, facility, visit_id).await?;
    if let Some(w) = waiting_for(&v.status, rx.as_deref()) {
        return Err(wait_error(w));
    }
    Ok(v)
}

/// Prepares the invoice of a visit, or brings an open one up to date. A
/// paid invoice is returned as it is.
pub async fn prepare(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<Invoice> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = ready_visit(&mut tx, facility, visit_id).await?;
    let inv = match repo::invoice_of_visit(&mut tx, facility, visit_id).await? {
        Some(inv) if inv.status == InvoiceStatus::Paid.as_str() => {
            let out = invoice_dto(&mut tx, facility, inv).await?;
            tx.commit().await?;
            return Ok(out);
        }
        Some(inv) => inv,
        None => {
            let (day, _) = core::facility_today(&mut tx, facility).await?;
            let period = format!("{:04}{:02}", day.year(), day.month() as u8);
            let n = repo::next_invoice_value(&mut tx, facility, &period).await?;
            let inv = InvoiceRow {
                id: Uuid::now_v7(),
                facility_id: facility,
                visit_id,
                patient_id: v.patient_id,
                number: invoice_number(day.year(), day.month() as u8, n),
                status: InvoiceStatus::Open.as_str().into(),
                total: Decimal::ZERO,
                created_at: time::OffsetDateTime::now_utc(),
                paid_at: None,
                voided_at: None,
                void_reason: None,
            };
            repo::insert_invoice(&mut tx, &inv, p.user_id.0).await?;
            let mut r = audit_for(
                meta,
                p,
                facility,
                "billing.invoice.create",
                "invoice",
                inv.id,
            );
            r.details = serde_json::json!({ "number": inv.number });
            rosela_db::repo::audit::append(&mut tx, &r).await?;
            inv
        }
    };
    let (lines, total) = charges(&mut tx, facility, &v).await?;
    repo::replace_lines(&mut tx, facility, inv.id, &lines, total).await?;
    let inv = repo::get_invoice(&mut tx, facility, inv.id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    let out = invoice_dto(&mut tx, facility, inv).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<Invoice> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let inv = repo::get_invoice(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    invoice_dto(&mut tx, facility, inv).await
}

/// An invoice that can still be paid, with its row locked, and its visit.
pub(crate) async fn unpaid_invoice(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
) -> AppResult<(InvoiceRow, VisitView)> {
    let found = repo::get_invoice(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    // Lock the invoice row of the visit.
    let inv = repo::invoice_of_visit(tx, facility, found.visit_id)
        .await?
        .filter(|i| i.id == id)
        .ok_or(AppError::Conflict("billing.invoice_void"))?;
    if inv.status == InvoiceStatus::Paid.as_str() {
        return Err(AppError::Conflict("billing.invoice_paid"));
    }
    let v = ready_visit(tx, facility, inv.visit_id).await?;
    Ok((inv, v))
}

/// Brings the lines of an invoice up to date and returns its total.
pub(crate) async fn refresh(
    tx: &mut Tx,
    facility: Uuid,
    invoice_id: Uuid,
    v: &VisitView,
) -> AppResult<Decimal> {
    let (lines, total) = charges(tx, facility, v).await?;
    repo::replace_lines(tx, facility, invoice_id, &lines, total).await?;
    Ok(total)
}

/// What the cashier took: cash and change, the EDC reference, or the
/// reference of a transfer.
#[derive(Default)]
struct Tender {
    tendered: Option<Decimal>,
    change: Option<Decimal>,
    edc_reference: Option<String>,
    bank_reference: Option<String>,
}

fn tender(input: &PaymentInput, total: Decimal) -> AppResult<Tender> {
    Ok(match input.method {
        PaymentMethod::VirtualAccount | PaymentMethod::Qris => {
            return Err(AppError::invalid("method", "billing.method_bank_only"));
        }
        PaymentMethod::Deposit | PaymentMethod::Receivable => {
            return Err(AppError::invalid("method", "billing.method_nothing_left"));
        }
        PaymentMethod::Bpjs => Tender::default(),
        PaymentMethod::Transfer => Tender {
            bank_reference: Some(validate::required(
                "bank_reference",
                input.bank_reference.as_deref().unwrap_or(""),
                60,
            )?),
            ..Tender::default()
        },
        PaymentMethod::Cash => {
            let tendered = input
                .tendered
                .ok_or(AppError::invalid("tendered", "common.required"))?;
            let change = cash_change(total, tendered)?;
            Tender {
                tendered: Some(tendered),
                change: Some(change),
                ..Tender::default()
            }
        }
        PaymentMethod::Edc => {
            let raw = validate::required(
                "edc_reference",
                input.edc_reference.as_deref().unwrap_or(""),
                40,
            )?;
            Tender {
                edc_reference: Some(check_edc_reference(&raw)?),
                ..Tender::default()
            }
        }
    })
}

/// Takes payment in full. The invoice is brought up to date first; if its
/// total is no longer what the patient was shown, nothing is paid.
pub async fn pay(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &PaymentInput,
) -> AppResult<Invoice> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (inv, v) = unpaid_invoice(&mut tx, facility, id).await?;
    let total = refresh(&mut tx, facility, inv.id, &v).await?;
    if total != input.expected_total.round_dp(2) {
        tx.commit().await?;
        return Err(AppError::Conflict("billing.total_changed"));
    }
    let from_deposit = input.deposit_amount.unwrap_or_default();
    let owed = input
        .receivable
        .as_ref()
        .map_or(Decimal::ZERO, |r| r.amount);
    let rest = split_payment(total, from_deposit, owed)?;
    // A BPJS visit is settled by its SEP; a self-paying one never is.
    let bpjs_visit = Payer::parse(&v.payer) == Some(Payer::Bpjs);
    if bpjs_visit != (input.method == PaymentMethod::Bpjs) {
        return Err(AppError::invalid("method", "billing.method_payer_mismatch"));
    }
    if bpjs_visit
        && rosela_db::repo::bpjs::active_sep(&mut tx, facility, v.id)
            .await?
            .is_none()
    {
        return Err(AppError::Conflict("bpjs.sep_not_found"));
    }
    if bpjs_visit && rest != total {
        return Err(AppError::invalid("method", "billing.method_payer_mismatch"));
    }
    // With nothing left to pay, the payment is named after what covered it.
    let method = if !rest.is_zero() || total.is_zero() {
        input.method
    } else if owed.is_zero() {
        PaymentMethod::Deposit
    } else {
        PaymentMethod::Receivable
    };
    let taken = if method == input.method {
        tender(input, rest)?
    } else {
        Tender::default()
    };
    let payment = PaymentRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        invoice_id: inv.id,
        method: method.as_str().into(),
        amount: total,
        tendered: taken.tendered,
        change: taken.change,
        edc_reference: taken.edc_reference,
        bank_reference: taken.bank_reference,
        request_id: None,
        deposit_amount: from_deposit,
        receivable_amount: owed,
        received_by: p.user_id.0,
        receiver_name: String::new(),
        received_at: time::OffsetDateTime::now_utc(),
    };
    repo::insert_payment(&mut tx, &payment).await?;
    if !repo::mark_paid(&mut tx, facility, inv.id).await? {
        return Err(AppError::Conflict("billing.invoice_paid"));
    }
    cashier::settle_parts(&mut tx, facility, p.user_id.0, &inv, &payment, input).await?;
    super::fee::accrue(&mut tx, facility, &inv).await?;
    crate::usecase::finance::queue_invoice(&mut tx, facility, inv.id, "paid").await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.payment.receive",
        "invoice",
        inv.id,
    );
    r.details = serde_json::json!({
        "number": inv.number,
        "method": method.as_str(),
        "amount": total.to_string(),
        "from_deposit": from_deposit.to_string(),
        "owed": owed.to_string(),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let inv = repo::get_invoice(&mut tx, facility, inv.id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    let out = invoice_dto(&mut tx, facility, inv).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, v.id).await;
    Ok(out)
}

/// Voids an invoice with a reason. Any money is given back outside the
/// system; a new invoice can then be prepared for the visit.
pub async fn void(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    reason: &str,
) -> AppResult<Invoice> {
    p.require(FacilityId(facility), codes::INVOICE_VOID)?;
    let reason = validate::required("reason", reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let inv = repo::get_invoice(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    if !repo::void(&mut tx, facility, id, p.user_id.0, &reason).await? {
        return Err(AppError::Conflict("billing.invoice_void"));
    }
    cashier::undo_parts(&mut tx, facility, p.user_id.0, &inv).await?;
    super::fee::take_back(&mut tx, facility, p.user_id.0, &inv).await?;
    crate::usecase::finance::queue_invoice(&mut tx, facility, id, "void").await?;
    let mut r = audit_for(meta, p, facility, "billing.invoice.void", "invoice", id);
    r.details = serde_json::json!({ "number": inv.number, "was": inv.status, "total": inv.total.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let inv = repo::get_invoice(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("billing.invoice_not_found"))?;
    let visit_id = inv.visit_id;
    let out = invoice_dto(&mut tx, facility, inv).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}

/// Live changes of what the cashier can charge.
pub async fn subscribe(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<crate::events::Subscription> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    Ok(app
        .events
        .subscribe_facility(facility, Topic::Billing)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits() {
        assert_eq!(waiting_for("in_exam", None), Some(BillingWait::Examination));
        assert_eq!(
            waiting_for("finished", Some("reviewed")),
            Some(BillingWait::Pharmacy)
        );
        assert_eq!(waiting_for("finished", Some("dispensed")), None);
        assert_eq!(waiting_for("finished", Some("cancelled")), None);
        assert_eq!(waiting_for("finished", None), None);
    }
}
