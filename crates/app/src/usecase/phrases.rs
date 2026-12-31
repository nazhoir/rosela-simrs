// SPDX-License-Identifier: AGPL-3.0-or-later
//! Phrases and templates that a facility keeps: nursing problems with their
//! plans, report templates and education texts. Rosela ships none, because
//! each facility writes its own or has the licence of a published standard.

use super::{audit_for, validate};
use crate::dto::{Phrase, PhraseInput};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_clinical_forms::PHRASE_LISTS;
use rosela_db::repo::phrases::{self as repo, PhraseRow};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use uuid::Uuid;

fn dto(p: PhraseRow) -> Phrase {
    Phrase {
        id: p.id,
        list: p.list,
        parent_id: p.parent_id,
        title: p.title,
        body: p.body,
        is_active: p.is_active,
    }
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    list: &str,
    all: bool,
) -> AppResult<Vec<Phrase>> {
    let f = FacilityId(facility);
    if !p.can(f, codes::PHRASE_MANAGE) && !p.can(f, codes::RAD_REPORT_WRITE) {
        p.require(f, codes::EMR_READ)?;
    }
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::list(&mut tx, facility, list, !all)
        .await?
        .into_iter()
        .map(dto)
        .collect())
}

/// Adds a phrase, or changes the one with this id.
pub async fn save(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &PhraseInput,
) -> AppResult<Phrase> {
    p.require(FacilityId(facility), codes::PHRASE_MANAGE)?;
    let title = validate::required("title", &input.title, 500)?;
    let body = validate::optional("body", input.body.as_deref(), 4000)?;
    let mut tx = app.facility_tx(facility).await?;
    let (row, action) = if let Some(id) = id {
        let old = repo::get(&mut tx, facility, id)
            .await?
            .ok_or(AppError::NotFound("form.phrase_not_found"))?;
        let row = PhraseRow {
            title,
            body,
            is_active: input.is_active,
            ..old
        };
        repo::update(&mut tx, &row).await?;
        (row, "emr.phrase.update")
    } else {
        if !PHRASE_LISTS.contains(&input.list.as_str()) {
            return Err(AppError::invalid("list", "form.phrase_list_unknown"));
        }
        if let Some(parent) = input.parent_id {
            repo::get(&mut tx, facility, parent)
                .await?
                .filter(|x| x.list == input.list && x.parent_id.is_none())
                .ok_or(AppError::NotFound("form.phrase_not_found"))?;
        }
        let row = PhraseRow {
            id: Uuid::now_v7(),
            facility_id: facility,
            list: input.list.clone(),
            parent_id: input.parent_id,
            title,
            body,
            is_active: input.is_active,
        };
        repo::insert(&mut tx, &row).await?;
        (row, "emr.phrase.create")
    };
    let r = audit_for(meta, p, facility, action, "phrase", row.id);
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(dto(row))
}
