// SPDX-License-Identifier: AGPL-3.0-or-later
//! The drug list of a facility.

use super::{audit, validate};
use crate::dto::{Drug, DrugInput};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::pharmacy::{self as repo, DrugRow};
use rosela_domain::emr::DrugForm;
use rosela_domain::facility::validate_code;
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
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
    Ok(())
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: Option<&str>,
    all: bool,
) -> AppResult<Vec<Drug>> {
    p.require(FacilityId(facility), codes::DRUG_READ)?;
    let query = query.map(str::trim).filter(|q| !q.is_empty());
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list_drugs(&mut tx, facility, query, !all, 200)
        .await?
        .into_iter()
        .map(drug_dto)
        .collect())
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
    };
    fill(&mut row, input)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_drug(&mut tx, &row).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "pharmacy.drug.create",
        "drug",
    );
    r.resource_id = Some(row.id.to_string());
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
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "pharmacy.drug.update",
        "drug",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "price": row.price.to_string(), "is_active": row.is_active });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(drug_dto(row))
}
