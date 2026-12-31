// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs sold to someone without a visit: over the counter, or on a
//! prescription written elsewhere. The buyer pays at once or owes it, and
//! what comes back goes to the batches it was taken from.

use super::cashier::{PATIENT_DAYS, active_guarantor, money_key, number, reference};
use super::finance::{Record, record};
use super::medication::Pricer;
use super::stock::{active_store, book, items_required, pick, quantity};
use super::{audit_for, lookup, validate};
use crate::dto::{
    Sale, SaleDetail, SaleInput, SaleItem, SaleItemInput, SaleQuery, SaleQuote, SaleQuoteInput,
    SaleQuoteItem, SaleReturn, SaleReturnInput,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::cashier::{self as owed, NewReceivable};
use rosela_db::repo::pharmacy::{self, DrugRow};
use rosela_db::repo::sale::{
    self as repo, NewSale, NewSaleReturn, SaleFilter, SaleItemRow, SaleRow,
};
use rosela_db::repo::{audit, core, store_work};
use rosela_domain::billing::{Debtor, LineKind, MoneyMethod, PaymentMethod, ReceivableKind};
use rosela_domain::finance::{JournalSource, line_key, payment_key};
use rosela_domain::ids::FacilityId;
use rosela_domain::medication::{OtcRule, SaleKind, otc_rule, return_value};
use rosela_domain::permission::codes;
use rosela_domain::stock::MovementKind;
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashSet;
use time::Duration;
use uuid::Uuid;

/// Fees and discounts stay below this.
const MAX_FEE: i64 = 100_000_000;

fn sale_dto(r: &SaleRow) -> Sale {
    Sale {
        id: r.id,
        number: r.number.clone(),
        kind: SaleKind::parse(&r.kind).unwrap_or(SaleKind::Otc),
        store_id: r.store_id,
        store_name: r.store_name.clone(),
        buyer_name: r.buyer_name.clone(),
        prescriber: r.prescriber.clone(),
        total: r.total,
        returned: r.returned,
        owed: r.owed,
        method: r.method.as_deref().and_then(MoneyMethod::parse),
        sold_by_name: r.sold_by_name.clone(),
        sold_at: r.sold_at,
    }
}

pub async fn list(app: &App, p: &Principal, facility: Uuid, q: &SaleQuery) -> AppResult<Vec<Sale>> {
    p.require(FacilityId(facility), codes::SALE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) =
        lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?;
    let filter = SaleFilter {
        id: None,
        kind: q.kind.map(SaleKind::as_str),
        from: Some(from),
        to: Some(to),
        q: q.q.as_deref().map(str::trim).filter(|q| !q.is_empty()),
    };
    let rows = repo::sales(&mut tx, facility, &filter).await?;
    Ok(rows.iter().map(sale_dto).collect())
}

async fn one_sale(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<SaleRow> {
    let filter = SaleFilter {
        id: Some(id),
        ..SaleFilter::default()
    };
    repo::sales(tx, facility, &filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("pharmacy.sale_not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<SaleDetail> {
    let r = one_sale(tx, facility, id).await?;
    let mut items = Vec::new();
    for i in repo::items(tx, facility, id).await? {
        let batches = repo::batches(tx, facility, i.id).await?;
        items.push(SaleItem {
            id: i.id,
            drug_id: i.drug_id,
            drug_name: i.drug_name,
            unit: i.unit,
            quantity: i.quantity,
            returned: i.returned,
            unit_price: i.unit_price,
            compound: i.compound,
            instructions: i.instructions,
            batches: batches.into_iter().map(|b| b.batch_no).collect(),
        });
    }
    let returns = repo::returns(tx, facility, id).await?;
    Ok(SaleDetail {
        sale: sale_dto(&r),
        buyer_phone: r.buyer_phone,
        prescription_no: r.prescription_no,
        prescribed_on: r.prescribed_on,
        pharmacist_reason: r.pharmacist_reason,
        note: r.note,
        items_total: r.items_total,
        service_fee: r.service_fee,
        compounding_fee: r.compounding_fee,
        discount: r.discount,
        reference: r.reference,
        receivable_number: r.receivable_number,
        items,
        returns: returns
            .into_iter()
            .map(|t| SaleReturn {
                id: t.id,
                number: t.number,
                reason: t.reason,
                amount: t.amount,
                refund: t.refund,
                method: t.method.as_deref().and_then(MoneyMethod::parse),
                created_by_name: t.created_by_name,
                created_at: t.created_at,
            })
            .collect(),
    })
}

pub async fn one(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<SaleDetail> {
    p.require(FacilityId(facility), codes::SALE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

/// What is sold, checked and priced.
struct Basket {
    lines: Vec<(DrugRow, SaleItemRow)>,
    items_total: Decimal,
    service_fee: Decimal,
}

async fn basket(
    tx: &mut Tx,
    facility: Uuid,
    kind: SaleKind,
    input: &[SaleItemInput],
) -> AppResult<Basket> {
    items_required(input.len())?;
    let pricer = Pricer::for_sale(tx, facility).await?;
    let mut lines = Vec::new();
    let mut items_total = Decimal::ZERO;
    let mut seen = HashSet::new();
    let mut labels = 0;
    let mut mixed: HashSet<String> = HashSet::new();
    for i in input {
        let compound = validate::optional("compound", i.compound.as_deref(), 100)?;
        if !seen.insert((i.drug_id, compound.clone())) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let q = quantity("quantity", i.quantity, false)?;
        let drug = pharmacy::get_drug(tx, facility, i.drug_id)
            .await?
            .filter(|d| d.is_active)
            .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
        if !drug.payers.is_empty() && !drug.payers.iter().any(|x| x == "self_pay") {
            return Err(AppError::invalid("items", "pharmacy.drug_not_for_payer"));
        }
        if compound.as_ref().is_none_or(|c| mixed.insert(c.clone())) {
            labels += 1;
        }
        let unit_price = pricer.price(tx, &drug).await?;
        items_total += (q * unit_price).round_dp(2);
        let name = match &drug.strength {
            Some(s) => format!("{} {s}", drug.name),
            None => drug.name.clone(),
        };
        let row = SaleItemRow {
            id: Uuid::now_v7(),
            drug_id: drug.id,
            drug_name: name,
            unit: drug.unit.clone(),
            quantity: q,
            returned: Decimal::ZERO,
            unit_price,
            compound,
            instructions: validate::optional("instructions", i.instructions.as_deref(), 300)?,
        };
        lines.push((drug, row));
    }
    // Goods handed over as they are carry no fee.
    let service_fee = match kind {
        SaleKind::Otc => Decimal::ZERO,
        SaleKind::OutsidePrescription => Decimal::from(labels) * pricer.label_fee(),
    };
    Ok(Basket {
        lines,
        items_total,
        service_fee,
    })
}

pub async fn quote(
    app: &App,
    _meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SaleQuoteInput,
) -> AppResult<SaleQuote> {
    p.require(FacilityId(facility), codes::SALE_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let b = basket(&mut tx, facility, input.kind, &input.items).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let mut items = Vec::new();
    for (drug, line) in &b.lines {
        items.push(SaleQuoteItem {
            drug_id: drug.id,
            unit_price: line.unit_price,
            available: repo::available(&mut tx, store.id, drug.id, today).await?,
        });
    }
    Ok(SaleQuote {
        items,
        items_total: b.items_total,
        service_fee: b.service_fee,
    })
}

fn fee(field: &'static str, given: Option<Decimal>) -> AppResult<Decimal> {
    let v = given.unwrap_or_default();
    if v.is_sign_negative() || v.round_dp(2) != v || v >= Decimal::from(MAX_FEE) {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

pub async fn sell(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &SaleInput,
) -> AppResult<SaleDetail> {
    let f = FacilityId(facility);
    p.require(f, codes::SALE_MANAGE)?;
    let buyer = validate::required("buyer_name", &input.buyer_name, 150)?;
    let phone = validate::optional("buyer_phone", input.buyer_phone.as_deref(), 40)?;
    let prescriber = validate::optional("prescriber", input.prescriber.as_deref(), 150)?;
    let rx_no = validate::optional("prescription_no", input.prescription_no.as_deref(), 60)?;
    let reason = validate::optional("pharmacist_reason", input.pharmacist_reason.as_deref(), 300)?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let compounding_fee = fee("compounding_fee", input.compounding_fee)?;
    let discount = fee("discount", input.discount)?;
    if !discount.is_zero() {
        p.require(f, codes::ADJUSTMENT_MANAGE)?;
    }
    if input.kind == SaleKind::OutsidePrescription && prescriber.is_none() {
        return Err(AppError::invalid("prescriber", "common.required"));
    }
    let paid_with = match input.method {
        Some(m) => reference(m, input.reference.as_deref())?,
        None => None,
    };
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    if input.prescribed_on.is_some_and(|d| d > today) {
        return Err(AppError::invalid("prescribed_on", "billing.date_in_future"));
    }
    let store = active_store(&mut tx, facility, input.store_id, "store_id").await?;
    let b = basket(&mut tx, facility, input.kind, &input.items).await?;
    if input.kind == SaleKind::Otc {
        for (drug, _) in &b.lines {
            match otc_rule(drug.drug_class.as_deref()) {
                OtcRule::Never => {
                    return Err(AppError::invalid("items", "pharmacy.needs_prescription"));
                }
                OtcRule::NeedsReason if reason.is_none() => {
                    return Err(AppError::invalid(
                        "pharmacist_reason",
                        "pharmacy.needs_reason",
                    ));
                }
                _ => {}
            }
        }
    }
    if discount > b.items_total {
        return Err(AppError::invalid("discount", "billing.amount_invalid"));
    }
    let total = b.items_total + b.service_fee + compounding_fee - discount;
    if total != input.expected_total {
        return Err(AppError::Conflict("billing.total_changed"));
    }

    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "JB").await?;
    let by = p.user_id.0;
    let mut owed_id = None;
    // Something that costs nothing is not owed by anyone.
    let method = match input.method {
        None if total.is_zero() => Some(MoneyMethod::Cash),
        m => m,
    };
    if method.is_none() {
        let guarantor = match input.guarantor_id {
            Some(g) => Some(active_guarantor(&mut tx, facility, g).await?),
            None => None,
        };
        let days = guarantor
            .as_ref()
            .map_or(PATIENT_DAYS, |g| i64::from(g.payment_days));
        let due_on = input.due_on.unwrap_or(today + Duration::days(days));
        if due_on < today {
            return Err(AppError::invalid("due_on", "billing.due_before_issue"));
        }
        let receivable = Uuid::now_v7();
        let debtor = if guarantor.is_some() {
            Debtor::Guarantor
        } else {
            Debtor::Person
        };
        let receivable_no = number(&mut tx, facility, "PT").await?;
        owed::insert_receivable(
            &mut tx,
            &NewReceivable {
                id: receivable,
                facility_id: facility,
                number: &receivable_no,
                kind: ReceivableKind::DrugSale.as_str(),
                debtor: debtor.as_str(),
                patient_id: None,
                guarantor_id: input.guarantor_id,
                person_name: guarantor.is_none().then_some(buyer.as_str()),
                invoice_id: None,
                category: None,
                description: &format!("Penjualan obat {no} ({buyer})"),
                amount: total,
                issued_on: today,
                due_on,
                created_by: by,
            },
        )
        .await?;
        owed_id = Some(receivable);
    }
    repo::insert_sale(
        &mut tx,
        &NewSale {
            id,
            facility_id: facility,
            number: &no,
            kind: input.kind.as_str(),
            store_id: store.id,
            buyer_name: &buyer,
            buyer_phone: phone.as_deref(),
            prescriber: prescriber.as_deref(),
            prescription_no: rx_no.as_deref(),
            prescribed_on: input.prescribed_on,
            pharmacist_reason: reason.as_deref(),
            note: note.as_deref(),
            items_total: b.items_total,
            service_fee: b.service_fee,
            compounding_fee,
            discount,
            total,
            method: method.map(MoneyMethod::as_str),
            reference: paid_with.as_deref(),
            receivable_id: owed_id,
            sold_by: by,
        },
    )
    .await?;
    let needs: Vec<(Uuid, Decimal)> = b.lines.iter().map(|(d, l)| (d.id, l.quantity)).collect();
    let plan = pick(&mut tx, facility, store.id, &needs).await?;
    for (position, ((drug, line), taken)) in b.lines.iter().zip(plan).enumerate() {
        let position = i16::try_from(position).unwrap_or(i16::MAX);
        repo::insert_item(&mut tx, facility, id, position, line).await?;
        for (batch, q) in taken {
            let cost = store_work::batch_cost(&mut tx, batch).await?;
            repo::insert_batch(&mut tx, facility, line.id, batch, q, cost).await?;
            book(
                &mut tx,
                facility,
                store.id,
                batch,
                drug.id,
                MovementKind::Sale,
                -q,
                (id, &no),
                by,
            )
            .await?;
        }
    }
    let received = method.map_or(payment_key(PaymentMethod::Receivable), money_key);
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::DrugSale,
            source_id: id,
            date: today,
            description: &format!("Penjualan obat {no}"),
            lines: vec![
                (received, total),
                (line_key(LineKind::Discount), discount),
                (line_key(LineKind::Drug), -(total + discount)),
            ],
            by: Some(by),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.sale.create", "sale", id);
    r.details = json!({ "number": no, "kind": input.kind.as_str(), "total": total.to_string(),
                        "items": b.lines.len() });
    r.reason = reason;
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Takes goods back: they go to the batches they came from, and their worth
/// comes off what the buyer still owes or is paid back.
pub async fn take_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    sale_id: Uuid,
    input: &SaleReturnInput,
) -> AppResult<SaleDetail> {
    p.require(FacilityId(facility), codes::SALE_MANAGE)?;
    items_required(input.items.len())?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::lock_sale(&mut tx, facility, sale_id).await? {
        return Err(AppError::NotFound("pharmacy.sale_not_found"));
    }
    let receivable = one_sale(&mut tx, facility, sale_id).await?.receivable_id;
    if let Some(r) = receivable {
        owed::lock_receivables(&mut tx, facility, &[r]).await?;
    }
    let sale = one_sale(&mut tx, facility, sale_id).await?;
    let sold = repo::items(&mut tx, facility, sale_id).await?;
    let mut seen = HashSet::new();
    let mut back = Vec::new();
    let mut amount = Decimal::ZERO;
    for i in &input.items {
        if !seen.insert(i.sale_item_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let line = sold
            .iter()
            .find(|l| l.id == i.sale_item_id)
            .ok_or(AppError::NotFound("pharmacy.sale_item_not_found"))?;
        if line.compound.is_some() {
            return Err(AppError::invalid("items", "pharmacy.compound_not_returned"));
        }
        let mut left = quantity("quantity", i.quantity, false)?;
        if left > line.quantity - line.returned {
            return Err(AppError::invalid("quantity", "pharmacy.more_than_sold"));
        }
        for b in repo::batches(&mut tx, facility, line.id).await? {
            let q = left.min(b.left);
            if q <= Decimal::ZERO {
                continue;
            }
            left -= q;
            let worth = return_value(
                (q * line.unit_price).round_dp(2),
                sale.items_total,
                sale.discount,
                sale.returned + amount,
            );
            amount += worth;
            back.push((b, line.drug_id, q, worth));
        }
    }
    let less = amount.min(sale.owed);
    let refund = amount - less;
    let (method, paid_with) = if refund > Decimal::ZERO {
        let m = input
            .method
            .ok_or(AppError::invalid("method", "common.required"))?;
        (Some(m), reference(m, input.reference.as_deref())?)
    } else {
        (None, None)
    };
    if let (Some(r), true) = (receivable, less > Decimal::ZERO)
        && !owed::reduce_receivable(&mut tx, facility, r, less).await?
    {
        return Err(AppError::Conflict("pharmacy.sale_billed"));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "RJ").await?;
    let by = p.user_id.0;
    repo::insert_return(
        &mut tx,
        &NewSaleReturn {
            id,
            facility_id: facility,
            number: &no,
            sale_id,
            reason: &reason,
            amount,
            refund,
            method: method.map(MoneyMethod::as_str),
            reference: paid_with.as_deref(),
            created_by: by,
        },
    )
    .await?;
    for (batch, drug, q, worth) in back {
        repo::insert_return_item(&mut tx, facility, id, batch.id, q, worth).await?;
        book(
            &mut tx,
            facility,
            sale.store_id,
            batch.batch_id,
            drug,
            MovementKind::SaleReturn,
            q,
            (id, &no),
            by,
        )
        .await?;
    }
    let today = core::facility_today(&mut tx, facility).await?.0;
    let mut lines = vec![
        (line_key(LineKind::Drug), amount),
        (payment_key(PaymentMethod::Receivable), -less),
    ];
    if let Some(m) = method {
        lines.push((money_key(m), -refund));
    }
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::DrugSaleReturn,
            source_id: id,
            date: today,
            description: &format!("Retur penjualan obat {} ({no})", sale.number),
            lines,
            by: Some(by),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.sale.return", "sale_return", id);
    r.details = json!({ "number": no, "sale": sale.number, "amount": amount.to_string(),
                        "refund": refund.to_string() });
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, sale_id).await?;
    tx.commit().await?;
    Ok(out)
}
