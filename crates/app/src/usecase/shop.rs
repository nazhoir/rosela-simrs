// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shop of the facility. Goods come in, are counted and go back to a
//! supplier through `supply`; here they get a price, are sold and are taken
//! back. A sale is paid at once or owed.

use super::cashier::{PATIENT_DAYS, money_key, number, reference};
use super::finance::{Record, record};
use super::stock::quantity;
use super::{audit_for, lookup, validate};
use crate::dto::{
    PeriodQuery, ShopItem, ShopLineInput, ShopMarkupInput, ShopMember, ShopMemberInput,
    ShopPriceInput, ShopPrices, ShopReturn, ShopReturnInput, ShopSale, ShopSaleDetail,
    ShopSaleInput, ShopSaleLine,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::cashier::{self as owed, NewReceivable};
use rosela_db::repo::shop::{
    self as repo, MemberRow, NewShopReturn, NewShopSale, NewSoldLine, ShopItemRow, ShopSaleRow,
};
use rosela_db::repo::supply::{self, DocumentRow};
use rosela_db::repo::{audit, core, emr};
use rosela_domain::billing::{Debtor, MoneyMethod, PaymentMethod, ReceivableKind};
use rosela_domain::finance::{JournalSource, SHOP_INCOME, payment_key};
use rosela_domain::ids::FacilityId;
use rosela_domain::medication::return_value;
use rosela_domain::permission::codes;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::json;
use std::collections::HashSet;
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const MAX_LINES: usize = 100;
/// Prices and discounts stay below this.
const MAX_PRICE: i64 = 1_000_000_000;

fn percent(field: &'static str, v: Decimal, most: i64) -> AppResult<Decimal> {
    if v.is_sign_negative() || v.scale() > 2 || v > Decimal::from(most) {
        return Err(AppError::invalid(field, "shop.percent_invalid"));
    }
    Ok(v)
}

fn money(field: &'static str, v: Decimal) -> AppResult<Decimal> {
    if v.is_sign_negative() || v.round_dp(2) != v || v >= Decimal::from(MAX_PRICE) {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(v)
}

/// What a line costs the buyer. The page adds it up the same way.
fn line_worth(quantity: Decimal, price: Decimal) -> Decimal {
    (quantity * price).round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// What goods sell for: their own price, or the purchase price with the
/// markup, in whole rupiah.
fn price_of(i: &ShopItemRow, markup: Decimal) -> Decimal {
    i.sell_price
        .unwrap_or_else(|| (i.unit_cost * (Decimal::ONE + markup / Decimal::ONE_HUNDRED)).ceil())
}

// ----- prices and members ------------------------------------------------------------

async fn prices_in(tx: &mut Tx, facility: Uuid) -> AppResult<ShopPrices> {
    let markup = repo::markup(tx, facility).await?.unwrap_or_default();
    Ok(ShopPrices {
        markup_percent: markup,
        items: repo::items(tx, facility)
            .await?
            .into_iter()
            .map(|i| ShopItem {
                price: price_of(&i, markup),
                id: i.id,
                code: i.code,
                name: i.name,
                kind: i.kind,
                unit: i.unit,
                quantity: i.quantity,
                unit_cost: i.unit_cost,
                sell_price: i.sell_price,
                is_active: i.is_active,
            })
            .collect(),
    })
}

pub async fn prices(app: &App, p: &Principal, facility: Uuid) -> AppResult<ShopPrices> {
    p.require(FacilityId(facility), codes::SHOP_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    prices_in(&mut tx, facility).await
}

pub async fn set_markup(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ShopMarkupInput,
) -> AppResult<ShopPrices> {
    p.require(FacilityId(facility), codes::SHOP_PRICE)?;
    let markup = percent("markup_percent", input.markup_percent, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::set_markup(&mut tx, facility, markup, p.user_id.0).await?;
    let mut r = audit_for(meta, p, facility, "shop.markup.set", "facility", facility);
    r.details = json!({ "percent": markup.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = prices_in(&mut tx, facility).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn set_price(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    item_id: Uuid,
    input: &ShopPriceInput,
) -> AppResult<ShopPrices> {
    p.require(FacilityId(facility), codes::SHOP_PRICE)?;
    let price = input
        .sell_price
        .map(|v| money("sell_price", v))
        .transpose()?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::set_price(&mut tx, facility, item_id, price).await? {
        return Err(AppError::NotFound("supply.item_not_found"));
    }
    let mut r = audit_for(meta, p, facility, "shop.price.set", "supply_item", item_id);
    r.details = json!({ "price": price.map(|v| v.to_string()) });
    audit::append(&mut tx, &r).await?;
    let out = prices_in(&mut tx, facility).await?;
    tx.commit().await?;
    Ok(out)
}

fn member_dto(m: MemberRow) -> ShopMember {
    ShopMember {
        id: m.id,
        code: m.code,
        name: m.name,
        phone: m.phone,
        address: m.address,
        discount_percent: m.discount_percent,
        is_active: m.is_active,
    }
}

pub async fn members(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<ShopMember>> {
    p.require(FacilityId(facility), codes::SHOP_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::members(&mut tx, facility, None)
        .await?
        .into_iter()
        .map(member_dto)
        .collect())
}

/// Adds a member (`id` is none) or changes one.
pub async fn save_member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &ShopMemberInput,
) -> AppResult<ShopMember> {
    p.require(FacilityId(facility), codes::SHOP_PRICE)?;
    let row = MemberRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        code: validate::required("code", &input.code, 30)?.to_uppercase(),
        name: validate::required("name", &input.name, 150)?,
        phone: validate::optional("phone", input.phone.as_deref(), 40)?,
        address: validate::optional("address", input.address.as_deref(), 300)?,
        discount_percent: percent("discount_percent", input.discount_percent, 100)?,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if id.is_some() && repo::members(&mut tx, facility, id).await?.is_empty() {
        return Err(AppError::NotFound("shop.member_not_found"));
    }
    repo::save_member(&mut tx, facility, &row).await?;
    let r = audit_for(
        meta,
        p,
        facility,
        if id.is_some() {
            "shop.member.update"
        } else {
            "shop.member.create"
        },
        "shop_member",
        row.id,
    );
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(member_dto(row))
}

// ----- sales -----------------------------------------------------------------------------

fn sale_dto(r: &ShopSaleRow) -> ShopSale {
    ShopSale {
        id: r.id,
        number: r.number.clone(),
        buyer_name: r.buyer_name.clone(),
        member_name: r.member_name.clone(),
        total: r.total,
        returned: r.returned,
        owed: r.owed,
        method: r.method.as_deref().and_then(MoneyMethod::parse),
        sold_on: r.sold_on,
        sold_at: r.sold_at,
        sold_by_name: r.sold_by_name.clone(),
    }
}

pub async fn sales(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: &PeriodQuery,
) -> AppResult<Vec<ShopSale>> {
    p.require(FacilityId(facility), codes::SHOP_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = lookup::period(
        &mut tx,
        facility,
        query.from,
        query.to,
        "stats.range_reversed",
    )
    .await?;
    let rows = repo::sales(&mut tx, facility, from, to, None).await?;
    Ok(rows.iter().map(sale_dto).collect())
}

async fn one_sale(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ShopSaleRow> {
    // The period is not looked at with an id.
    let any = OffsetDateTime::UNIX_EPOCH.date();
    repo::sales(tx, facility, any, any, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound("shop.sale_not_found"))
}

async fn detail(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ShopSaleDetail> {
    let r = one_sale(tx, facility, id).await?;
    Ok(ShopSaleDetail {
        sale: sale_dto(&r),
        items_total: r.items_total,
        discount: r.discount,
        reference: r.reference,
        receivable_number: r.receivable_number,
        note: r.note,
        lines: repo::sold(tx, facility, id)
            .await?
            .into_iter()
            .map(|l| ShopSaleLine {
                id: l.id,
                item_id: l.item_id,
                code: l.code,
                name: l.name,
                unit: l.unit,
                quantity: l.quantity,
                returned: l.returned,
                unit_price: l.unit_price,
            })
            .collect(),
        returns: repo::returns(tx, facility, id)
            .await?
            .into_iter()
            .map(|t| ShopReturn {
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

pub async fn one(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<ShopSaleDetail> {
    p.require(FacilityId(facility), codes::SHOP_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    detail(&mut tx, facility, id).await
}

/// The lines, each item once, in the order in which items are locked, so
/// that two sales never wait for each other.
fn checked_lines(lines: &[ShopLineInput]) -> AppResult<Vec<(Uuid, Decimal)>> {
    if lines.is_empty() || lines.len() > MAX_LINES {
        return Err(AppError::invalid("lines", "stock.items_required"));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for l in lines {
        if !seen.insert(l.item_id) {
            return Err(AppError::invalid("lines", "stock.duplicate_line"));
        }
        out.push((l.item_id, quantity("quantity", l.quantity, false)?));
    }
    out.sort_unstable_by_key(|(id, _)| *id);
    Ok(out)
}

struct NewDocument<'a> {
    kind: &'a str,
    prefix: &'a str,
    source_id: Option<Uuid>,
    note: Option<String>,
    today: Date,
    by: Uuid,
}

/// The document of the store that moves the goods.
async fn document(tx: &mut Tx, facility: Uuid, d: NewDocument<'_>) -> AppResult<(Uuid, String)> {
    let id = Uuid::now_v7();
    let year = d.today.year();
    let sequence = supply::next_number(tx, facility, d.kind, year).await?;
    let no = format!("{}-{year}-{sequence:06}", d.prefix);
    let (created_by_name, _) = emr::author_of(tx, facility, d.by).await?;
    supply::insert_document(
        tx,
        &DocumentRow {
            id,
            facility_id: facility,
            domain: "shop".into(),
            kind: d.kind.into(),
            number: no.clone(),
            status: "done".into(),
            document_date: d.today,
            unit_id: None,
            unit_name: None,
            supplier_id: None,
            supplier_name: None,
            source_id: d.source_id,
            source_number: None,
            reference_no: None,
            urgent: false,
            note: d.note,
            created_by: d.by,
            created_by_name,
            created_at: OffsetDateTime::now_utc(),
            decided_by_name: None,
            decided_at: None,
            decision_note: None,
            total: Decimal::ZERO,
        },
    )
    .await?;
    Ok((id, no))
}

pub async fn sell(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &ShopSaleInput,
) -> AppResult<ShopSaleDetail> {
    let f = FacilityId(facility);
    p.require(f, codes::SHOP_SELL)?;
    let lines = checked_lines(&input.lines)?;
    let named = validate::optional("buyer_name", input.buyer_name.as_deref(), 150)?;
    let note = validate::optional("note", input.note.as_deref(), 300)?;
    let extra = money("discount", input.discount.unwrap_or_default())?;
    if !extra.is_zero() {
        p.require(f, codes::ADJUSTMENT_MANAGE)?;
    }
    let paid_with = match input.method {
        Some(m) => reference(m, input.reference.as_deref())?,
        None => None,
    };
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let member = match input.member_id {
        Some(id) => Some(
            repo::members(&mut tx, facility, Some(id))
                .await?
                .pop()
                .filter(|m| m.is_active)
                .ok_or(AppError::NotFound("shop.member_not_found"))?,
        ),
        None => None,
    };
    let buyer = match (named, &member) {
        (Some(n), _) => n,
        (None, Some(m)) => m.name.clone(),
        (None, None) if input.method.is_some() => "Umum".into(),
        (None, None) => return Err(AppError::invalid("buyer_name", "common.required")),
    };

    // Priced under the lock, so that nobody sells at a price that changed.
    let markup = repo::markup(&mut tx, facility).await?.unwrap_or_default();
    let shelf = repo::items(&mut tx, facility).await?;
    let mut sold = Vec::new();
    let mut items_total = Decimal::ZERO;
    for (item_id, q) in lines {
        let item = supply::lock_item(&mut tx, facility, item_id)
            .await?
            .filter(|i| i.is_active && i.domain == "shop")
            .ok_or(AppError::NotFound("supply.item_not_found"))?;
        if item.quantity < q {
            return Err(AppError::Conflict("stock.insufficient"));
        }
        let unit_price = shelf
            .iter()
            .find(|s| s.id == item_id)
            .map(|s| price_of(s, markup))
            .ok_or(AppError::NotFound("supply.item_not_found"))?;
        items_total += line_worth(q, unit_price);
        sold.push((item, q, unit_price));
    }
    let own = member.as_ref().map_or(Decimal::ZERO, |m| {
        (items_total * m.discount_percent / Decimal::ONE_HUNDRED).floor()
    });
    let discount = own + extra;
    if discount > items_total {
        return Err(AppError::invalid("discount", "billing.amount_invalid"));
    }
    let total = items_total - discount;
    if total != input.expected_total {
        return Err(AppError::Conflict("billing.total_changed"));
    }

    let (id, no) = document(
        &mut tx,
        facility,
        NewDocument {
            kind: "sale",
            prefix: "TK",
            source_id: None,
            note,
            today,
            by,
        },
    )
    .await?;
    for (n, (item, q, unit_price)) in sold.iter().enumerate() {
        let line = NewSoldLine {
            item_id: item.id,
            quantity: *q,
            unit_cost: item.unit_cost,
            unit_price: *unit_price,
        };
        let position = i16::try_from(n).unwrap_or(i16::MAX);
        repo::insert_line(&mut tx, facility, id, position, &line).await?;
        supply::book(&mut tx, item, id, -*q, item.unit_cost).await?;
    }
    // Something that costs nothing is not owed by anyone.
    let method = match input.method {
        None if total.is_zero() => Some(MoneyMethod::Cash),
        m => m,
    };
    let receivable_id = if method.is_none() {
        let due_on = input.due_on.unwrap_or(today + Duration::days(PATIENT_DAYS));
        if due_on < today {
            return Err(AppError::invalid("due_on", "billing.due_before_issue"));
        }
        let receivable = Uuid::now_v7();
        let receivable_no = number(&mut tx, facility, "PT").await?;
        owed::insert_receivable(
            &mut tx,
            &NewReceivable {
                id: receivable,
                facility_id: facility,
                number: &receivable_no,
                kind: ReceivableKind::ShopSale.as_str(),
                debtor: Debtor::Person.as_str(),
                patient_id: None,
                guarantor_id: None,
                person_name: Some(&buyer),
                invoice_id: None,
                category: None,
                description: &format!("Penjualan toko {no} ({buyer})"),
                amount: total,
                issued_on: today,
                due_on,
                created_by: by,
            },
        )
        .await?;
        Some(receivable)
    } else {
        None
    };
    repo::insert_sale(
        &mut tx,
        facility,
        &NewShopSale {
            document_id: id,
            member_id: input.member_id,
            buyer_name: &buyer,
            items_total,
            discount,
            total,
            method: method.map(MoneyMethod::as_str),
            reference: paid_with.as_deref(),
            receivable_id,
        },
    )
    .await?;
    let received = method.map_or(payment_key(PaymentMethod::Receivable), money_key);
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::ShopSale,
            source_id: id,
            date: today,
            description: &format!("Penjualan toko {no}"),
            lines: vec![(received, total), (SHOP_INCOME.to_owned(), -total)],
            by: Some(by),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "shop.sale.create", "shop_sale", id);
    r.details = json!({ "number": no, "total": total.to_string() });
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Takes goods back into the store. Their worth comes off what the buyer
/// still owes, and the rest is paid back.
pub async fn take_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    sale_id: Uuid,
    input: &ShopReturnInput,
) -> AppResult<ShopSaleDetail> {
    p.require(FacilityId(facility), codes::SHOP_SELL)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let lines = checked_lines(&input.lines)?;
    let by = p.user_id.0;
    let mut tx = app.facility_tx(facility).await?;
    // Two returns of the same goods wait for each other.
    supply::lock_document(&mut tx, facility, sale_id)
        .await?
        .ok_or(AppError::NotFound("shop.sale_not_found"))?;
    let receivable = one_sale(&mut tx, facility, sale_id).await?.receivable_id;
    if let Some(r) = receivable {
        owed::lock_receivables(&mut tx, facility, &[r]).await?;
    }
    let sale = one_sale(&mut tx, facility, sale_id).await?;
    let sold = repo::sold(&mut tx, facility, sale_id).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let (id, no) = document(
        &mut tx,
        facility,
        NewDocument {
            kind: "sale_return",
            prefix: "RT",
            source_id: Some(sale_id),
            note: Some(reason.clone()),
            today,
            by,
        },
    )
    .await?;
    let mut amount = Decimal::ZERO;
    for (n, (item_id, q)) in lines.into_iter().enumerate() {
        let line = sold
            .iter()
            .find(|l| l.item_id == item_id)
            .ok_or(AppError::NotFound("supply.item_not_found"))?;
        if q > line.quantity - line.returned {
            return Err(AppError::invalid("quantity", "pharmacy.more_than_sold"));
        }
        amount += return_value(
            line_worth(q, line.unit_price),
            sale.items_total,
            sale.discount,
            sale.returned + amount,
        );
        let mut item = supply::lock_item(&mut tx, facility, item_id)
            .await?
            .ok_or(AppError::NotFound("supply.item_not_found"))?;
        // They come back at what they cost when they were sold.
        let whole = item.quantity + q;
        item.unit_cost =
            ((item.quantity * item.unit_cost + q * line.unit_cost) / whole).round_dp(2);
        let position = i16::try_from(n).unwrap_or(i16::MAX);
        repo::insert_line(
            &mut tx,
            facility,
            id,
            position,
            &NewSoldLine {
                item_id,
                quantity: q,
                unit_cost: line.unit_cost,
                unit_price: line.unit_price,
            },
        )
        .await?;
        supply::book(&mut tx, &item, id, q, line.unit_cost).await?;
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
    repo::insert_return(
        &mut tx,
        facility,
        &NewShopReturn {
            document_id: id,
            sale_id,
            amount,
            refund,
            method: method.map(MoneyMethod::as_str),
            reference: paid_with.as_deref(),
        },
    )
    .await?;
    let mut entry = vec![
        (SHOP_INCOME.to_owned(), amount),
        (payment_key(PaymentMethod::Receivable), -less),
    ];
    if let Some(m) = method {
        entry.push((money_key(m), -refund));
    }
    record(
        &mut tx,
        facility,
        Record {
            source: JournalSource::ShopSaleReturn,
            source_id: id,
            date: today,
            description: &format!("Retur penjualan toko {} ({no})", sale.number),
            lines: entry,
            by: Some(by),
        },
    )
    .await?;
    let mut r = audit_for(meta, p, facility, "shop.sale.return", "shop_return", id);
    r.details = json!({ "number": no, "sale": sale.number, "amount": amount.to_string(),
                        "refund": refund.to_string() });
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = detail(&mut tx, facility, sale_id).await?;
    tx.commit().await?;
    Ok(out)
}
