// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drug list of a facility and the outpatient pharmacy: the work list,
//! the pharmacist's review (telaah resep) and the handover.

use super::{audit_for, lookup, validate};
use crate::dto::{
    Dispense, DispenseInput, DispenseItemInput, DispensedBatch, DispensedItem, Drug, DrugInput,
    DrugPrice, DrugQuery, PatientSummary, PharmacyEntry, PharmacyPrescription, PharmacyQuery,
    PrescriptionReview, ReviewInput,
};
use crate::events::{Event, Topic};
use crate::state::Tx;
use crate::usecase::clinical::{allergy_dto, diagnosis_dto, prescription_in};
use crate::usecase::medication::Pricer;
use crate::usecase::patients::mask_nik;
use crate::usecase::visits::age_on;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::emr::PrescriptionItemRow;
use rosela_db::repo::pharmacy::{
    self as repo, DispenseItemRow, DispenseRow, DrugRow, ReviewRow, WorkRow,
};
use rosela_db::repo::{emr, patient};
use rosela_domain::emr::{DrugClass, DrugForm, DrugKind, PrescriptionStatus, ReceiverRelation};
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::medication::PrescriptionPurpose;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use uuid::Uuid;

fn drug_dto(d: DrugRow) -> Drug {
    Drug {
        id: d.id,
        code: d.code,
        name: d.name,
        generic_name: d.generic_name,
        form: DrugForm::parse(&d.form).unwrap_or(DrugForm::Other),
        strength: d.strength,
        unit: d.unit,
        price: d.price,
        kfa_code: d.kfa_code,
        is_active: d.is_active,
        min_stock: d.min_stock,
        kind: DrugKind::parse(&d.kind).unwrap_or(DrugKind::Drug),
        drug_class: d.drug_class.as_deref().and_then(DrugClass::parse),
        category: d.category,
        manufacturer: d.manufacturer,
        purchase_unit: d.purchase_unit,
        per_purchase: d.per_purchase,
        high_alert: d.high_alert,
        payers: d.payers.iter().filter_map(|p| Payer::parse(p)).collect(),
    }
}

fn fill(row: &mut DrugRow, input: &DrugInput) -> AppResult<()> {
    if input.price.is_sign_negative() || input.price.scale() > 2 {
        return Err(AppError::invalid("price", "billing.amount_invalid"));
    }
    row.name = validate::required("name", &input.name, 200)?;
    row.generic_name = validate::optional("generic_name", input.generic_name.as_deref(), 200)?;
    row.form = input.form.as_str().into();
    row.strength = validate::optional("strength", input.strength.as_deref(), 60)?;
    row.unit = validate::required("unit", &input.unit, 40)?;
    row.price = input.price.round_dp(2);
    row.kfa_code = validate::optional("kfa_code", input.kfa_code.as_deref(), 40)?;
    row.is_active = input.is_active;
    if let Some(m) = input.min_stock {
        if m.is_sign_negative() || m.scale() > 2 {
            return Err(AppError::invalid("min_stock", "pharmacy.quantity_invalid"));
        }
        row.min_stock = m;
    }
    if let Some(kind) = input.kind {
        row.kind = kind.as_str().into();
    }
    row.drug_class = input.drug_class.map(|c| c.as_str().into());
    row.category = validate::optional("category", input.category.as_deref(), 100)?;
    row.manufacturer = validate::optional("manufacturer", input.manufacturer.as_deref(), 200)?;
    row.purchase_unit = validate::optional("purchase_unit", input.purchase_unit.as_deref(), 40)?;
    let per = input.per_purchase.unwrap_or(rust_decimal::Decimal::ONE);
    if per.is_sign_negative() || per.is_zero() || per.scale() > 2 {
        return Err(AppError::invalid(
            "per_purchase",
            "pharmacy.quantity_invalid",
        ));
    }
    row.per_purchase = per;
    row.high_alert = input.high_alert;
    row.payers = input.payers.iter().map(|p| p.as_str().into()).collect();
    row.payers.sort();
    row.payers.dedup();
    Ok(())
}

pub async fn list(app: &App, p: &Principal, facility: Uuid, q: &DrugQuery) -> AppResult<Vec<Drug>> {
    p.require(FacilityId(facility), codes::DRUG_READ)?;
    let query = q.q.as_deref().map(str::trim).filter(|q| !q.is_empty());
    let payer = q.payer.map(Payer::as_str);
    let mut tx = app.facility_tx(facility).await?;
    Ok(
        repo::list_drugs(&mut tx, facility, query, !q.all, payer, 200)
            .await?
            .into_iter()
            .map(drug_dto)
            .collect(),
    )
}

pub async fn create(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DrugInput,
) -> AppResult<Drug> {
    p.require(FacilityId(facility), codes::DRUG_MANAGE)?;
    let code = validate::required("code", &input.code, 32)?.to_uppercase();
    validate_code("code", &code)?;
    let mut row = DrugRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        code,
        name: String::new(),
        generic_name: None,
        form: String::new(),
        strength: None,
        unit: String::new(),
        price: rust_decimal::Decimal::ZERO,
        kfa_code: None,
        is_active: true,
        min_stock: rust_decimal::Decimal::ZERO,
        kind: DrugKind::Drug.as_str().into(),
        drug_class: None,
        category: None,
        manufacturer: None,
        purchase_unit: None,
        per_purchase: rust_decimal::Decimal::ONE,
        high_alert: false,
        payers: Vec::new(),
    };
    fill(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_drug(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.drug.create", "drug", row.id);
    r.details = serde_json::json!({ "code": row.code, "price": row.price.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(drug_dto(row))
}

/// Changes a drug; the code stays.
pub async fn update(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DrugInput,
) -> AppResult<Drug> {
    p.require(FacilityId(facility), codes::DRUG_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut row = repo::get_drug(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
    fill(&mut row, input)?;
    repo::update_drug(&mut tx, &row).await?;
    let mut r = audit_for(meta, p, facility, "pharmacy.drug.update", "drug", id);
    r.details = serde_json::json!({ "price": row.price.to_string(), "is_active": row.is_active });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(drug_dto(row))
}

// ----- the outpatient pharmacy ---------------------------------------------------

fn entry_dto(w: WorkRow) -> PharmacyEntry {
    PharmacyEntry {
        prescription_id: w.prescription_id,
        visit_id: w.visit_id,
        patient_id: w.patient_id,
        status: PrescriptionStatus::parse(&w.status).unwrap_or(PrescriptionStatus::Submitted),
        mrn: w.mrn,
        patient_name: w.patient_name,
        sex: Sex::parse(&w.sex).unwrap_or(Sex::Unknown),
        age_years: age_on(w.birth_date, w.visit_date),
        queue_code: w.queue_code,
        unit_name: w.unit_name,
        purpose: PrescriptionPurpose::parse(&w.purpose).unwrap_or(PrescriptionPurpose::Treatment),
        prescriber_name: w.prescriber_name,
        item_count: w.item_count,
        submitted_at: w.submitted_at,
        reviewed_at: w.reviewed_at,
        dispensed_at: w.dispensed_at,
    }
}

/// Prescriptions sent to the pharmacy from the visits of a day.
pub async fn work_list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &PharmacyQuery,
) -> AppResult<Vec<PharmacyEntry>> {
    p.require(FacilityId(facility), codes::PHARMACY_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, q.date).await?;
    let status = q.status.map(|s| s.as_str());
    Ok(repo::work_list(&mut tx, facility, day, status)
        .await?
        .into_iter()
        .map(entry_dto)
        .collect())
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<PharmacyPrescription> {
    let w = repo::work_row(tx, facility, id)
        .await?
        .filter(|w| w.status != PrescriptionStatus::Draft.as_str())
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    let rx = emr::get_prescription(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    let pat = patient::get(tx, facility, w.patient_id)
        .await?
        .ok_or(AppError::NotFound("patient.not_found"))?;
    let allergies = emr::allergies_of(tx, facility, w.patient_id).await?;
    let diagnoses = emr::diagnoses_of_visit(tx, facility, w.visit_id).await?;
    let prescription = prescription_in(tx, facility, rx).await?;
    let pricer = Pricer::of_visit(tx, facility, w.visit_id).await?;
    let all: Vec<_> = prescription.items.iter().map(|i| i.compound_id).collect();
    let service_fee = pricer.service_fee(&prescription.compounds, &all);
    let mut prices = Vec::new();
    for item in &prescription.items {
        if prices.iter().any(|x: &DrugPrice| x.drug_id == item.drug_id) {
            continue;
        }
        if let Some(d) = repo::get_drug(tx, facility, item.drug_id).await? {
            let available =
                crate::usecase::stock::available_for(tx, facility, w.unit_id, d.id).await?;
            prices.push(DrugPrice {
                drug_id: d.id,
                price: pricer.price(tx, &d).await?,
                unit: d.unit,
                available,
            });
        }
    }
    let review = repo::review_of(tx, facility, id)
        .await?
        .map(|r| PrescriptionReview {
            reviewer_name: r.reviewer_name,
            reviewed_at: r.reviewed_at,
            note: r.note,
        });
    let dispense = match repo::dispense_of(tx, facility, id).await? {
        Some(d) => {
            let items = repo::dispense_items_of(tx, facility, d.id).await?;
            let batches = rosela_db::repo::stock::dispense_batches(tx, facility, d.id).await?;
            Some(Dispense {
                dispenser_name: d.dispenser_name,
                dispensed_at: d.dispensed_at,
                received_by: d.received_by,
                receiver_relation: ReceiverRelation::parse(&d.receiver_relation)
                    .unwrap_or(ReceiverRelation::Other),
                counselled: d.counselled,
                note: d.note,
                service_fee: d.service_fee,
                items: items
                    .into_iter()
                    .map(|i| DispensedItem {
                        prescription_item_id: i.prescription_item_id,
                        drug_name: i.drug_name,
                        unit: i.unit,
                        quantity: i.quantity,
                        unit_price: i.unit_price,
                        short_reason: i.short_reason,
                        batches: batches
                            .iter()
                            .filter(|b| b.dispense_item_id == i.id)
                            .map(|b| DispensedBatch {
                                batch_no: b.batch_no.clone(),
                                expiry_date: b.expiry_date,
                                quantity: b.quantity,
                            })
                            .collect(),
                    })
                    .collect(),
            })
        }
        None => None,
    };
    Ok(PharmacyPrescription {
        entry: entry_dto(w),
        patient: PatientSummary {
            id: pat.id,
            mrn: pat.mrn,
            nik_masked: pat.nik.as_deref().map(mask_nik),
            full_name: pat.full_name,
            birth_date: pat.birth_date,
            sex: Sex::parse(&pat.sex).unwrap_or(Sex::Unknown),
            address: pat.address,
        },
        allergies: allergies.into_iter().map(allergy_dto).collect(),
        diagnoses: diagnoses
            .into_iter()
            .filter(|d| d.removed_at.is_none())
            .map(diagnosis_dto)
            .collect(),
        prescription,
        prices,
        service_fee,
        review,
        dispense,
    })
}

fn rx_audit(
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    action: &str,
    id: Uuid,
) -> rosela_audit::AuditRecord {
    audit_for(meta, p, facility, action, "prescription", id)
}

/// One prescription with what the pharmacist needs to check it. Opening it
/// is logged, as it shows the patient's allergies and diagnoses.
pub async fn get(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<PharmacyPrescription> {
    p.require(FacilityId(facility), codes::PHARMACY_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let out = load(&mut tx, facility, id).await?;
    let r = rx_audit(meta, p, facility, "pharmacy.prescription.read", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(out)
}

async fn moved(app: &App, facility: Uuid, id: Uuid, status: PrescriptionStatus) {
    app.events
        .to_facility(
            facility,
            Topic::Pharmacy,
            Event::pharmacy_changed(id, status.as_str()),
        )
        .await;
}

/// Records the pharmacist's review (telaah resep). Every check must pass;
/// a prescription that fails one goes back to the prescriber by phone or in
/// person, as in phase 1 a prescription cannot be changed after it is sent.
pub async fn review(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &ReviewInput,
) -> AppResult<PharmacyPrescription> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    for (field, ok) in [
        ("administrative", input.administrative),
        ("pharmaceutical", input.pharmaceutical),
        ("clinical", input.clinical),
    ] {
        if !ok {
            return Err(AppError::invalid(field, "pharmacy.review_incomplete"));
        }
    }
    let note = validate::optional("note", input.note.as_deref(), 2000)?;
    let mut tx = app.facility_tx(facility).await?;
    let rx = emr::get_prescription(&mut tx, facility, id)
        .await?
        .filter(|rx| rx.status != PrescriptionStatus::Draft.as_str())
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    if !emr::set_prescription_status(
        &mut tx,
        facility,
        id,
        PrescriptionStatus::Submitted.as_str(),
        PrescriptionStatus::Reviewed.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("pharmacy.status_changed"));
    }
    repo::insert_review(
        &mut tx,
        &ReviewRow {
            id: Uuid::now_v7(),
            facility_id: facility,
            prescription_id: rx.id,
            note,
            reviewed_by: p.user_id.0,
            reviewer_name: String::new(),
            reviewed_at: time::OffsetDateTime::now_utc(),
        },
    )
    .await?;
    let r = rx_audit(meta, p, facility, "pharmacy.prescription.review", id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    crate::usecase::jkn::step(
        &mut tx,
        facility,
        rx.visit_id,
        rosela_domain::jkn::task::PHARMACY_START,
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    moved(app, facility, id, PrescriptionStatus::Reviewed).await;
    Ok(out)
}

/// Checks what is handed over against the prescription and prices it.
async fn dispensed_items(
    tx: &mut Tx,
    facility: Uuid,
    pricer: &Pricer,
    prescribed: &[PrescriptionItemRow],
    given: &[DispenseItemInput],
) -> AppResult<Vec<DispenseItemRow>> {
    if given.len() != prescribed.len() {
        return Err(AppError::invalid("items", "pharmacy.items_mismatch"));
    }
    let mut items = Vec::with_capacity(prescribed.len());
    for item in prescribed {
        let mut matching = given.iter().filter(|i| i.prescription_item_id == item.id);
        let (Some(given), None) = (matching.next(), matching.next()) else {
            return Err(AppError::invalid("items", "pharmacy.items_mismatch"));
        };
        let q = given.quantity;
        if q.is_sign_negative() || q.scale() > 2 || q > item.quantity {
            return Err(AppError::invalid("quantity", "pharmacy.quantity_invalid"));
        }
        let short_reason = validate::optional("short_reason", given.short_reason.as_deref(), 500)?;
        if q < item.quantity && short_reason.is_none() {
            return Err(AppError::invalid(
                "short_reason",
                "pharmacy.short_reason_required",
            ));
        }
        let drug = repo::get_drug(tx, facility, item.drug_id)
            .await?
            .ok_or(AppError::NotFound("pharmacy.drug_not_found"))?;
        items.push(DispenseItemRow {
            id: Uuid::now_v7(),
            prescription_item_id: item.id,
            drug_id: drug.id,
            drug_name: item.drug_name.clone(),
            quantity: q.round_dp(2),
            unit_price: pricer.price(tx, &drug).await?,
            unit: drug.unit,
            short_reason: if q < item.quantity {
                short_reason
            } else {
                None
            },
        });
    }
    Ok(items)
}

/// Hands a reviewed prescription over. Every item is listed once; less than
/// prescribed (none included) needs a reason. Prices are taken now, so the
/// cashier charges what was handed over at today's price.
pub async fn dispense(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DispenseInput,
) -> AppResult<PharmacyPrescription> {
    p.require(FacilityId(facility), codes::DISPENSE)?;
    let received_by = validate::required("received_by", &input.received_by, 200)?;
    let note = validate::optional("note", input.note.as_deref(), 2000)?;
    if !input.counselled {
        return Err(AppError::invalid(
            "counselled",
            "pharmacy.counselling_required",
        ));
    }
    let mut tx = app.facility_tx(facility).await?;
    let rx = emr::get_prescription(&mut tx, facility, id)
        .await?
        .filter(|rx| rx.status != PrescriptionStatus::Draft.as_str())
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    if rx.status == PrescriptionStatus::Submitted.as_str() {
        return Err(AppError::Conflict("pharmacy.not_reviewed"));
    }
    let prescribed = emr::items_of(&mut tx, facility, id).await?;
    let pricer = Pricer::of_visit(&mut tx, facility, rx.visit_id).await?;
    let items = dispensed_items(&mut tx, facility, &pricer, &prescribed, &input.items).await?;
    let handed: Vec<Option<Uuid>> = prescribed
        .iter()
        .filter(|p| {
            items
                .iter()
                .any(|i| i.prescription_item_id == p.id && !i.quantity.is_zero())
        })
        .map(|p| p.compound_id)
        .collect();
    let compounds: Vec<_> = prescription_in(&mut tx, facility, rx.clone())
        .await?
        .compounds;
    let service_fee = pricer.service_fee(&compounds, &handed);
    if !emr::set_prescription_status(
        &mut tx,
        facility,
        id,
        PrescriptionStatus::Reviewed.as_str(),
        PrescriptionStatus::Dispensed.as_str(),
    )
    .await?
    {
        return Err(AppError::Conflict("pharmacy.status_changed"));
    }
    let row = DispenseRow {
        id: Uuid::now_v7(),
        facility_id: facility,
        prescription_id: id,
        visit_id: rx.visit_id,
        dispensed_by: p.user_id.0,
        dispenser_name: String::new(),
        dispensed_at: time::OffsetDateTime::now_utc(),
        received_by,
        receiver_relation: input.receiver_relation.as_str().into(),
        counselled: true,
        note,
        service_fee,
    };
    repo::insert_dispense(&mut tx, &row, &items).await?;
    let w = repo::work_row(&mut tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("pharmacy.prescription_not_found"))?;
    let reference = format!("{} {}", w.mrn, w.queue_code);
    let takes: Vec<crate::usecase::stock::Take> = items
        .iter()
        .map(|i| crate::usecase::stock::Take {
            dispense_item_id: i.id,
            drug_id: i.drug_id,
            quantity: i.quantity,
        })
        .collect();
    crate::usecase::stock::take_for_dispense(
        &mut tx,
        facility,
        w.unit_id,
        p.user_id.0,
        (row.id, &reference),
        &takes,
    )
    .await?;
    super::followup::dispensed(&mut tx, facility, id, rx.visit_id).await?;
    let mut r = rx_audit(meta, p, facility, "pharmacy.prescription.dispense", id);
    r.details = serde_json::json!({ "items": items.len() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    crate::usecase::jkn::step(
        &mut tx,
        facility,
        rx.visit_id,
        rosela_domain::jkn::task::PHARMACY_DONE,
    )
    .await?;
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    moved(app, facility, id, PrescriptionStatus::Dispensed).await;
    app.events.billing_changed(facility, rx.visit_id).await;
    Ok(out)
}

/// Live changes of the pharmacy's work list.
pub async fn subscribe(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<crate::events::Subscription> {
    p.require(FacilityId(facility), codes::PHARMACY_READ)?;
    Ok(app
        .events
        .subscribe_facility(facility, Topic::Pharmacy)
        .await?)
}
