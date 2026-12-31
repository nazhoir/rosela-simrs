// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs of a visit after the handover: doses given, goods used without a
//! prescription and returns from the ward; and what a drug costs per kind
//! of care, payer and class.

use super::clinical::editable;
use super::stock::{Take, book, items_required, quantity, take_for_use};
use super::{audit_for, validate};
use crate::dto::{
    CancelEntry, Compound, CompoundingMethod, Dose, DoseInput, DrugPriceRule, DrugPricing,
    DrugPricingInput, DrugReturnInput, HandedDrug, ReturnedDrug, UseInput, UsedDrug,
    VisitMedication,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::medication::{
    self as repo, DoseRow, MethodRow, PriceRuleRow, PriceSettingRow, UseRow, VisitCareRow,
};
use rosela_db::repo::pharmacy::DrugRow;
use rosela_db::repo::visit::{self as visits, VisitView};
use rosela_db::repo::{audit, billing, core, emr, pharmacy, stock};
use rosela_domain::billing::InvoiceStatus;
use rosela_domain::emr::{DrugKind, Route};
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::CareClass;
use rosela_domain::medication::{
    DoseStatus, PrescriptionPurpose, PriceBasis, PriceCare, PriceRule, PricedFor, return_number,
    selling_price,
};
use rosela_domain::permission::codes;
use rosela_domain::stock::MovementKind;
use rosela_domain::visit::{Payer, VisitStatus};
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::HashSet;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// A dose may be dated this much ahead of the server's clock.
const CLOCK_SLACK: Duration = Duration::minutes(5);
const MAX_RULES: usize = 200;

// ----- prices ---------------------------------------------------------------------------

/// Prices drugs for one visit, or for a sale without one.
pub(crate) struct Pricer {
    of: VisitCareRow,
    care: PriceCare,
    setting: PriceSettingRow,
    rules: Vec<PriceRuleRow>,
    methods: Vec<MethodRow>,
}

impl Pricer {
    pub(crate) async fn of_visit(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Self> {
        let of = repo::care_of_visit(tx, facility, visit_id)
            .await?
            .ok_or(AppError::NotFound("visit.not_found"))?;
        let care = if of.admitted {
            PriceCare::Inpatient
        } else if of.emergency {
            PriceCare::Emergency
        } else {
            PriceCare::Outpatient
        };
        Ok(Self {
            of,
            care,
            setting: repo::price_setting(tx, facility).await?,
            rules: repo::price_rules(tx, facility).await?,
            methods: repo::compounding_methods(tx, facility).await?,
        })
    }

    /// For a sale without a visit.
    pub(crate) async fn for_sale(tx: &mut Tx, facility: Uuid) -> AppResult<Self> {
        Ok(Self {
            of: VisitCareRow {
                payer: Payer::SelfPay.as_str().into(),
                admitted: false,
                emergency: false,
                care_class: None,
            },
            care: PriceCare::Sale,
            setting: repo::price_setting(tx, facility).await?,
            rules: repo::price_rules(tx, facility).await?,
            methods: Vec::new(),
        })
    }

    /// Embalase and tuslah for one label.
    pub(crate) fn label_fee(&self) -> Decimal {
        self.setting.packaging_fee + self.setting.service_fee
    }

    /// The price of one unit of a drug.
    pub(crate) async fn price(&self, tx: &mut Tx, drug: &DrugRow) -> AppResult<Decimal> {
        let rules: Vec<PriceRule<'_>> = self
            .rules
            .iter()
            .filter_map(|r| {
                Some(PriceRule {
                    care: r.care.as_deref(),
                    payer: r.payer.as_deref(),
                    care_class: r.care_class.as_deref(),
                    drug_kind: r.drug_kind.as_deref(),
                    basis: PriceBasis::parse(&r.basis)?,
                    percent: r.percent,
                })
            })
            .collect();
        let cost = if rules.iter().any(|r| r.basis == PriceBasis::Cost) {
            repo::last_cost(tx, drug.id).await?
        } else {
            Decimal::ZERO
        };
        Ok(selling_price(
            drug.price,
            cost,
            &drug.kind,
            PricedFor {
                care: self.care,
                payer: &self.of.payer,
                care_class: self.of.care_class.as_deref(),
            },
            &rules,
            self.setting.round_to,
        ))
    }

    /// Embalase and tuslah for each drug handed over, a compounded one
    /// counting once with the fee of its method. `handed` names the
    /// compound of each drug handed over, or none.
    pub(crate) fn service_fee(&self, compounds: &[Compound], handed: &[Option<Uuid>]) -> Decimal {
        let each = self.setting.packaging_fee + self.setting.service_fee;
        let single = handed.iter().filter(|c| c.is_none()).count();
        let mixed: Decimal = compounds
            .iter()
            .filter(|k| handed.contains(&Some(k.id)))
            .map(|k| {
                let fee = self.methods.iter().find(|m| m.name == k.method);
                each + fee.map_or(Decimal::ZERO, |m| m.fee)
            })
            .sum();
        Decimal::from(single) * each + mixed
    }
}

async fn pricing_in(tx: &mut Tx, facility: Uuid) -> AppResult<DrugPricing> {
    let s = repo::price_setting(tx, facility).await?;
    let rules = repo::price_rules(tx, facility).await?;
    let methods = repo::compounding_methods(tx, facility).await?;
    Ok(DrugPricing {
        round_to: s.round_to,
        packaging_fee: s.packaging_fee,
        service_fee: s.service_fee,
        vat_percent: s.vat_percent,
        rules: rules
            .into_iter()
            .map(|r| DrugPriceRule {
                care: r.care.as_deref().and_then(PriceCare::parse),
                payer: r.payer.as_deref().and_then(Payer::parse),
                care_class: r.care_class.as_deref().and_then(CareClass::parse),
                drug_kind: r.drug_kind.as_deref().and_then(DrugKind::parse),
                basis: PriceBasis::parse(&r.basis).unwrap_or(PriceBasis::List),
                percent: r.percent,
            })
            .collect(),
        methods: methods
            .into_iter()
            .map(|m| CompoundingMethod {
                name: m.name,
                unit: m.unit,
                fee: m.fee,
            })
            .collect(),
    })
}

/// Doctors read it too: a prescription names its compounding method.
pub async fn pricing(app: &App, p: &Principal, facility: Uuid) -> AppResult<DrugPricing> {
    p.require(FacilityId(facility), codes::DRUG_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    pricing_in(&mut tx, facility).await
}

fn fee(field: &'static str, amount: Decimal) -> AppResult<Decimal> {
    if amount.is_sign_negative() || amount.scale() > 2 || amount >= Decimal::from(100_000_000) {
        return Err(AppError::invalid(field, "billing.amount_invalid"));
    }
    Ok(amount)
}

pub async fn save_pricing(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DrugPricingInput,
) -> AppResult<DrugPricing> {
    p.require(FacilityId(facility), codes::DRUG_MANAGE)?;
    let setting = PriceSettingRow {
        round_to: fee("round_to", input.round_to)?,
        packaging_fee: fee("packaging_fee", input.packaging_fee)?,
        service_fee: fee("service_fee", input.service_fee)?,
        vat_percent: input.vat_percent.unwrap_or_default(),
    };
    let vat = setting.vat_percent;
    if vat.is_sign_negative() || vat > Decimal::ONE_HUNDRED || vat.scale() > 2 {
        return Err(AppError::invalid("vat_percent", "pharmacy.vat_invalid"));
    }
    if input.rules.len() > MAX_RULES || input.methods.len() > MAX_RULES {
        return Err(AppError::invalid("rules", "pharmacy.too_many_rules"));
    }
    let mut rules: Vec<PriceRuleRow> = Vec::new();
    for r in &input.rules {
        if r.percent < -Decimal::ONE_HUNDRED
            || r.percent > Decimal::from(1000)
            || r.percent.scale() > 2
        {
            return Err(AppError::invalid("percent", "pharmacy.percent_invalid"));
        }
        let row = PriceRuleRow {
            care: r.care.map(|x| x.as_str().into()),
            payer: r.payer.map(|x| x.as_str().into()),
            care_class: r.care_class.map(|x| x.as_str().into()),
            drug_kind: r.drug_kind.map(|x| x.as_str().into()),
            basis: r.basis.as_str().into(),
            percent: r.percent,
        };
        if rules.iter().any(|o| {
            (&o.care, &o.payer, &o.care_class, &o.drug_kind)
                == (&row.care, &row.payer, &row.care_class, &row.drug_kind)
        }) {
            return Err(AppError::invalid("rules", "pharmacy.rule_twice"));
        }
        rules.push(row);
    }
    let mut methods: Vec<MethodRow> = Vec::new();
    for m in &input.methods {
        let row = MethodRow {
            name: validate::required("name", &m.name, 100)?,
            unit: validate::required("unit", &m.unit, 40)?,
            fee: fee("fee", m.fee)?,
        };
        if methods.iter().any(|o| o.name == row.name) {
            return Err(AppError::invalid("methods", "pharmacy.method_twice"));
        }
        methods.push(row);
    }
    let mut tx = app.facility_tx(facility).await?;
    repo::save_prices(&mut tx, facility, &setting, &rules, &methods).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.pricing.update",
        "facility",
        facility,
    );
    r.details = json!({
        "rules": rules.len(),
        "packaging_fee": setting.packaging_fee.to_string(),
        "service_fee": setting.service_fee.to_string(),
        "vat_percent": setting.vat_percent.to_string(),
    });
    audit::append(&mut tx, &r).await?;
    let out = pricing_in(&mut tx, facility).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- the drugs of a visit ----------------------------------------------------------------

async fn get_visit(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<VisitView> {
    visits::get(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))
}

/// What a visit uses still counts for its invoice.
async fn unpaid(tx: &mut Tx, facility: Uuid, v: &VisitView) -> AppResult<bool> {
    if VisitStatus::parse(&v.status) == Some(VisitStatus::Cancelled) {
        return Ok(false);
    }
    Ok(billing::invoice_of_visit(tx, facility, v.id)
        .await?
        .is_none_or(|i| i.status != InvoiceStatus::Paid.as_str()))
}

/// Locks a visit whose goods can still change what it owes.
async fn billable(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<VisitView> {
    if !visits::lock(tx, facility, id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let v = get_visit(tx, facility, id).await?;
    if !unpaid(tx, facility, &v).await? {
        return Err(AppError::Conflict("billing.invoice_paid"));
    }
    Ok(v)
}

async fn drugs_in(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<Vec<HandedDrug>> {
    let handed = repo::handed_over(tx, facility, visit_id).await?;
    let mut out: Vec<HandedDrug> = repo::compounds_handed_over(tx, facility, visit_id)
        .await?
        .into_iter()
        .filter(|k| {
            handed
                .iter()
                .any(|h| h.compound_id == Some(k.id) && !h.quantity.is_zero())
        })
        .map(|k| HandedDrug {
            dispense_item_id: None,
            compound_id: Some(k.id),
            high_alert: handed
                .iter()
                .any(|h| h.compound_id == Some(k.id) && h.high_alert),
            name: k.name,
            method: Some(k.method),
            unit: k.unit,
            dose: k.dose,
            frequency: k.frequency,
            route: Route::parse(&k.route).unwrap_or(Route::Other),
            instructions: k.instructions,
            purpose: PrescriptionPurpose::parse(&k.purpose)
                .unwrap_or(PrescriptionPurpose::Treatment),
            dispensed_at: k.dispensed_at,
            quantity: k.quantity,
            given: k.given,
            returned: Decimal::ZERO,
            left: k.quantity - k.given,
        })
        .collect();
    out.extend(
        handed
            .into_iter()
            .filter(|h| h.compound_id.is_none() && !h.quantity.is_zero())
            .map(|h| HandedDrug {
                dispense_item_id: Some(h.id),
                compound_id: None,
                name: h.drug_name,
                method: None,
                unit: h.unit,
                dose: h.dose,
                frequency: h.frequency,
                route: Route::parse(&h.route).unwrap_or(Route::Other),
                instructions: h.instructions,
                purpose: PrescriptionPurpose::parse(&h.purpose)
                    .unwrap_or(PrescriptionPurpose::Treatment),
                high_alert: h.high_alert,
                dispensed_at: h.dispensed_at,
                quantity: h.quantity,
                given: h.given,
                returned: h.returned,
                left: h.quantity - h.given - h.returned,
            }),
    );
    out.sort_by_key(|d| std::cmp::Reverse(d.dispensed_at));
    Ok(out)
}

async fn view(tx: &mut Tx, facility: Uuid, visit_id: Uuid) -> AppResult<VisitMedication> {
    let v = get_visit(tx, facility, visit_id).await?;
    let doses = repo::doses(tx, facility, visit_id).await?;
    let used = repo::uses(tx, facility, visit_id).await?;
    let returned = repo::returned(tx, facility, visit_id).await?;
    Ok(VisitMedication {
        drugs: drugs_in(tx, facility, visit_id).await?,
        doses: doses
            .into_iter()
            .map(|d| Dose {
                id: d.id,
                drug_name: d.drug_name,
                dose: d.dose,
                route: Route::parse(&d.route).unwrap_or(Route::Other),
                status: DoseStatus::parse(&d.status).unwrap_or(DoseStatus::Given),
                quantity: d.quantity,
                given_at: d.given_at,
                note: d.note,
                recorded_by_name: d.recorded_by_name,
                checked_by_name: d.checked_by_name,
                cancelled_at: d.cancelled_at,
                cancel_reason: d.cancel_reason,
            })
            .collect(),
        used: used
            .into_iter()
            .map(|u| UsedDrug {
                id: u.id,
                drug_name: u.drug_name,
                unit: u.unit,
                quantity: u.quantity,
                unit_price: u.unit_price,
                note: u.note,
                used_by_name: u.used_by_name,
                used_at: u.used_at,
                cancelled_at: u.cancelled_at,
                cancel_reason: u.cancel_reason,
            })
            .collect(),
        returned: returned
            .into_iter()
            .map(|r| ReturnedDrug {
                number: r.number,
                reason: r.reason,
                created_by_name: r.created_by_name,
                created_at: r.created_at,
                drug_name: r.drug_name,
                unit: r.unit,
                quantity: r.quantity,
            })
            .collect(),
        can_record: editable(&v),
        can_bill: unpaid(tx, facility, &v).await?,
    })
}

pub async fn of_visit(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::MEDICATION_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    let r = audit_for(meta, p, facility, "emr.medication.read", "visit", visit_id);
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

/// Records a dose given, or why it was not. A high alert drug names the
/// second person who checked it.
pub async fn give(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DoseInput,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::MEDICATION_WRITE)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let given = input.status == DoseStatus::Given;
    if !given && note.is_none() {
        return Err(AppError::invalid("note", "common.required"));
    }
    let given_at = input.given_at.unwrap_or_else(OffsetDateTime::now_utc);
    let mut tx = app.facility_tx(facility).await?;
    if !visits::lock(&mut tx, facility, visit_id).await? {
        return Err(AppError::NotFound("visit.not_found"));
    }
    let v = get_visit(&mut tx, facility, visit_id).await?;
    if !editable(&v) {
        return Err(AppError::Conflict("visit.closed"));
    }
    let drug = drugs_in(&mut tx, facility, visit_id)
        .await?
        .into_iter()
        .find(|d| {
            (d.dispense_item_id.is_some() || d.compound_id.is_some())
                && d.dispense_item_id == input.dispense_item_id
                && d.compound_id == input.compound_id
        })
        .ok_or(AppError::NotFound("emr.drug_not_handed"))?;
    if given_at < drug.dispensed_at || given_at > OffsetDateTime::now_utc() + CLOCK_SLACK {
        return Err(AppError::invalid("given_at", "emr.dose_time_invalid"));
    }
    let taken = if given {
        let q = quantity(
            "quantity",
            input
                .quantity
                .ok_or(AppError::invalid("quantity", "common.required"))?,
            false,
        )?;
        if q > drug.left {
            return Err(AppError::invalid("quantity", "emr.dose_more_than_left"));
        }
        q
    } else {
        Decimal::ZERO
    };
    let checked_by = if given && drug.high_alert {
        let who = input
            .checked_by
            .ok_or(AppError::invalid("checked_by", "emr.second_check_required"))?;
        let own = emr::employee_of_user(&mut tx, facility, p.user_id.0).await?;
        if own.is_some_and(|(id, _, _)| id == who) {
            return Err(AppError::invalid("checked_by", "emr.second_check_self"));
        }
        core::get_employee(&mut tx, facility, who)
            .await?
            .filter(|e| e.is_active)
            .ok_or(AppError::invalid("checked_by", "core.employee_not_found"))?;
        Some(who)
    } else {
        None
    };
    let row = DoseRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        visit_id,
        patient_id: v.patient_id,
        dispense_item_id: drug.dispense_item_id,
        compound_id: drug.compound_id,
        drug_name: drug.name,
        dose: validate::optional("dose", input.dose.as_deref(), 100)?.unwrap_or(drug.dose),
        route: drug.route.as_str().into(),
        status: input.status.as_str().into(),
        quantity: taken,
        given_at,
        note,
        recorded_by: p.user_id.0,
        recorded_by_name: String::new(),
        checked_by,
        checked_by_name: None,
        cancelled_at: None,
        cancel_reason: None,
    };
    repo::insert_dose(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "emr.dose.record", "dose", row.id);
    r.details = json!({ "visit_id": visit_id, "status": row.status });
    audit::append(&mut tx, &r).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn cancel_dose(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelEntry,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::MEDICATION_WRITE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let visit_id = repo::visit_of_entry(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("emr.dose_not_found"))?;
    if !editable(&get_visit(&mut tx, facility, visit_id).await?) {
        return Err(AppError::Conflict("visit.closed"));
    }
    if repo::cancel_dose(&mut tx, facility, id, p.user_id.0, &reason)
        .await?
        .is_none()
    {
        return Err(AppError::Conflict("emr.already_removed"));
    }
    let mut r = audit_for(meta, p, facility, "emr.dose.cancel", "dose", id);
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    Ok(out)
}

/// Goods used for a patient without a prescription, such as infusion sets:
/// taken from the store that serves the unit and added to the invoice.
pub async fn use_drugs(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &UseInput,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::MEDICATION_WRITE)?;
    items_required(input.items.len())?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = billable(&mut tx, facility, visit_id).await?;
    if !editable(&v) {
        return Err(AppError::Conflict("visit.closed"));
    }
    let pricer = Pricer::of_visit(&mut tx, facility, visit_id).await?;
    let reference = format!("{} {}", v.mrn, v.queue_code);
    for item in &input.items {
        let drug = pharmacy::get_drug(&mut tx, facility, item.drug_id)
            .await?
            .filter(|d| d.is_active)
            .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
        let q = quantity("quantity", item.quantity, false)?;
        let row = UseRow {
            id: Uuid::now_v7(),
            facility_id: facility,
            visit_id,
            drug_id: drug.id,
            drug_name: match &drug.strength {
                Some(s) => format!("{} {s}", drug.name),
                None => drug.name.clone(),
            },
            unit_price: pricer.price(&mut tx, &drug).await?,
            unit: drug.unit,
            quantity: q,
            note: note.clone(),
            used_by: p.user_id.0,
            used_by_name: String::new(),
            used_at: OffsetDateTime::now_utc(),
            cancelled_at: None,
            cancel_reason: None,
        };
        repo::insert_use(&mut tx, &row).await?;
        let take = Take {
            dispense_item_id: row.id,
            drug_id: row.drug_id,
            quantity: q,
        };
        take_for_use(
            &mut tx,
            facility,
            v.unit_id,
            p.user_id.0,
            (row.id, &reference),
            &take,
        )
        .await?;
    }
    let mut r = audit_for(meta, p, facility, "pharmacy.visit.use", "visit", visit_id);
    r.details = json!({ "items": input.items.len() });
    audit::append(&mut tx, &r).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}

/// Cancels goods recorded by mistake and puts them back where they came
/// from.
pub async fn cancel_use(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &CancelEntry,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::MEDICATION_WRITE)?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    let visit_id = repo::visit_of_entry(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("pharmacy.use_not_found"))?;
    let v = billable(&mut tx, facility, visit_id).await?;
    let (_, drug) = repo::cancel_use(&mut tx, facility, id, p.user_id.0, &reason)
        .await?
        .ok_or(AppError::Conflict("emr.already_removed"))?;
    let reference = format!("{} {}", v.mrn, v.queue_code);
    for (store, batch, q) in repo::taken_for(&mut tx, facility, id).await? {
        let kind = MovementKind::VisitUse;
        let by = p.user_id.0;
        book(
            &mut tx,
            facility,
            store,
            batch,
            drug,
            kind,
            q,
            (id, &reference),
            by,
        )
        .await?;
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "pharmacy.visit.use_cancel",
        "visit_use",
        id,
    );
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}

/// Takes drugs back that were handed over and not given: they go back to
/// the batches they came from and off the invoice. What was compounded
/// stays with the patient.
pub async fn take_back(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &DrugReturnInput,
) -> AppResult<VisitMedication> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    items_required(input.items.len())?;
    let reason = validate::required("reason", &input.reason, 500)?;
    let mut tx = app.facility_tx(facility).await?;
    billable(&mut tx, facility, visit_id).await?;
    let drugs = drugs_in(&mut tx, facility, visit_id).await?;
    let id = Uuid::now_v7();
    let year = core::facility_today(&mut tx, facility).await?.0.year();
    let n = stock::next_number(&mut tx, facility, "drug_return", year).await?;
    let no = return_number(year, n);
    repo::insert_return(&mut tx, id, facility, &no, visit_id, &reason, p.user_id.0).await?;
    let mut seen = HashSet::new();
    for item in &input.items {
        if !seen.insert(item.dispense_item_id) {
            return Err(AppError::invalid("items", "stock.duplicate_line"));
        }
        let drug = drugs
            .iter()
            .find(|d| d.dispense_item_id == Some(item.dispense_item_id))
            .ok_or(AppError::NotFound("emr.drug_not_handed"))?;
        let mut left = quantity("quantity", item.quantity, false)?;
        if left > drug.left {
            return Err(AppError::invalid("quantity", "emr.dose_more_than_left"));
        }
        let to = repo::returnable_batches(&mut tx, facility, item.dispense_item_id).await?;
        for (store, batch, drug_id, room) in to {
            let q = left.min(room);
            if q <= Decimal::ZERO {
                continue;
            }
            left -= q;
            let place = Some((store, batch));
            repo::insert_return_item(&mut tx, facility, id, item.dispense_item_id, place, q)
                .await?;
            book(
                &mut tx,
                facility,
                store,
                batch,
                drug_id,
                MovementKind::PatientReturn,
                q,
                (id, &no),
                p.user_id.0,
            )
            .await?;
        }
        // Handed over while the facility kept no stock.
        if !left.is_zero() {
            repo::insert_return_item(&mut tx, facility, id, item.dispense_item_id, None, left)
                .await?;
        }
    }
    let mut r = audit_for(meta, p, facility, "pharmacy.drug.return", "drug_return", id);
    r.details = json!({ "number": no, "items": input.items.len() });
    r.reason = Some(reason);
    audit::append(&mut tx, &r).await?;
    let out = view(&mut tx, facility, visit_id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, visit_id).await;
    Ok(out)
}
