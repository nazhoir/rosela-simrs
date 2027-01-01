// SPDX-License-Identifier: AGPL-3.0-or-later
//! Mandiri Inhealth: checking a member, the guarantee letter (SJP) of a
//! visit, and the bill of the visit in Inhealth's codes and prices.
//!
//! A letter is made at Inhealth first and recorded here with its number.
//! The bill is worked out when it is read, so it follows the record.

use super::{audit_for, billing, lookup, secrets, validate};
use crate::dto::{
    CodedName, InhealthBill, InhealthBillLine, InhealthCode, InhealthCodeInput, InhealthCodeQuery,
    InhealthDeleteInput, InhealthLetter, InhealthLetterInput, InhealthLetterQuery,
    InhealthListQuery, InhealthMember, InhealthMemberQuery, InhealthSettings,
    InhealthSettingsInput, VisitInhealth,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::inhealth::{self as repo, LetterData, LetterFilter, LetterRow, SettingRow};
use rosela_db::repo::{audit, core, inpatient, visit};
use rosela_domain::billing::LineKind;
use rosela_domain::ids::FacilityId;
use rosela_domain::inhealth::{InhealthAccident, InhealthCare, InhealthKind, InhealthList};
use rosela_domain::permission::codes;
use rosela_integrations::inhealth::{self as client, Client, Config, Letter};
use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

const PAGE: i64 = 100;

fn aad(facility: Uuid) -> Vec<u8> {
    format!("inhealth:token:{facility}").into_bytes()
}

fn upstream(e: client::Error) -> AppError {
    match e {
        client::Error::Refused { message, .. } => AppError::Refused {
            code: "inhealth.refused",
            message,
        },
        client::Error::Config(_) => AppError::Conflict("inhealth.not_configured"),
        client::Error::Decode(_) => AppError::Conflict("inhealth.answer_invalid"),
        client::Error::Network(_) | client::Error::Status { .. } => {
            AppError::Conflict("inhealth.unreachable")
        }
    }
}

// ----- connection -----------------------------------------------------------------

fn settings_dto(s: Option<SettingRow>) -> InhealthSettings {
    InhealthSettings {
        configured: s.is_some(),
        enabled: s.as_ref().is_some_and(|s| s.enabled),
        base_url: s.as_ref().map(|s| s.base_url.clone()).unwrap_or_default(),
        provider_code: s.map(|s| s.provider_code).unwrap_or_default(),
    }
}

pub async fn settings(app: &App, p: &Principal, facility: Uuid) -> AppResult<InhealthSettings> {
    p.require(FacilityId(facility), codes::INHEALTH_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(settings_dto(repo::setting(&mut tx, facility).await?))
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &InhealthSettingsInput,
) -> AppResult<InhealthSettings> {
    p.require(FacilityId(facility), codes::INHEALTH_MANAGE)?;
    let base_url = validate::required("base_url", &input.base_url, 300)?;
    client::check_url(&base_url)
        .map_err(|_| AppError::invalid("base_url", "inhealth.url_invalid"))?;
    let provider_code = validate::required("provider_code", &input.provider_code, 50)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::setting(&mut tx, facility).await?;
    let token = secrets::seal_or_keep(
        app,
        &aad(facility),
        "token",
        input.token.as_deref(),
        secrets::MAX_LEN,
        old.as_ref().map(|o| &o.token),
    )?;
    let row = SettingRow {
        enabled: input.enabled,
        base_url,
        provider_code,
        token,
    };
    repo::save_setting(&mut tx, facility, &row, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.inhealth.settings",
        "facility",
        facility,
    );
    r.details = json!({
        "enabled": input.enabled,
        "token_changed": secrets::given(input.token.as_deref()),
    });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(settings_dto(Some(row)))
}

async fn connect(app: &App, facility: Uuid) -> AppResult<Client> {
    let mut tx = app.facility_tx(facility).await?;
    let s = repo::setting(&mut tx, facility)
        .await?
        .filter(|s| s.enabled)
        .ok_or(AppError::Conflict("inhealth.not_configured"))?;
    Client::new(Config {
        base_url: s.base_url,
        provider: s.provider_code,
        token: secrets::open(app, &aad(facility), &s.token, "inhealth.secret_unreadable")?,
    })
    .map_err(upstream)
}

// ----- lists and codes ------------------------------------------------------------

pub async fn search(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &InhealthListQuery,
) -> AppResult<Vec<CodedName>> {
    if !p.can(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE) {
        p.require(FacilityId(facility), codes::INHEALTH_MANAGE)?;
    }
    let words = validate::required("q", &q.q, 100)?;
    let c = connect(app, facility).await?;
    let found = match q.list {
        InhealthList::Polyclinic => c.polyclinics(&words).await,
        InhealthList::Provider => c.providers(&words).await,
    };
    Ok(found
        .map_err(upstream)?
        .into_iter()
        .take(100)
        .map(|e| CodedName {
            code: e.code,
            name: e.name,
        })
        .collect())
}

pub async fn list_codes(
    app: &App,
    p: &Principal,
    facility: Uuid,
    query: &InhealthCodeQuery,
) -> AppResult<Vec<InhealthCode>> {
    p.require(FacilityId(facility), codes::INHEALTH_MANAGE)?;
    let q = validate::optional("q", query.q.as_deref(), 100)?.unwrap_or_default();
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::codes(&mut tx, facility, query.kind.as_str(), &q, PAGE).await?;
    Ok(rows
        .into_iter()
        .map(|r| InhealthCode {
            id: r.id,
            name: r.name,
            code: r.code,
            code_name: r.code_name,
            price: r.price,
            own_price: r.own_price,
        })
        .collect())
}

pub async fn set_code(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    local_id: Uuid,
    input: &InhealthCodeInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::INHEALTH_MANAGE)?;
    let code = validate::optional("code", input.code.as_deref(), 50)?;
    let name = validate::optional("name", input.name.as_deref(), 300)?;
    if input.price.is_some_and(|v| {
        input.kind != InhealthKind::Tariff
            || v.is_sign_negative()
            || v != v.round_dp(2)
            || v >= Decimal::from(1_000_000_000_000_i64)
    }) {
        return Err(AppError::invalid("price", "inhealth.price_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let row = code.as_deref().map(|c| (c, name.as_deref(), input.price));
    let kind = input.kind.as_str();
    if !repo::set_code(&mut tx, facility, kind, local_id, row, p.user_id.0).await? {
        return Err(AppError::NotFound("inhealth.code_target_not_found"));
    }
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.inhealth.code",
        kind,
        local_id,
    );
    r.details = json!({ "code": code, "price": input.price });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

// ----- letters --------------------------------------------------------------------

pub async fn member(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &InhealthMemberQuery,
) -> AppResult<InhealthMember> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let card = validate::required("card_number", &q.card_number, 50)?;
    let poly = validate::required("polyclinic_code", &q.polyclinic_code, 20)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = lookup::day_or_today(&mut tx, facility, None).await?;
    drop(tx);
    let m = connect(app, facility)
        .await?
        .member(&card, &day.to_string(), q.care.code(), &poly)
        .await
        .map_err(upstream)?;
    // Whose card was looked up, as with BPJS.
    let mut tx = app.facility_tx(facility).await?;
    let mut r = super::audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "integration.inhealth.member",
        "member",
    );
    r.details = json!({ "card_number": card });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(InhealthMember {
        card_number: m.card_number,
        name: m.name,
        birth_date: m.birth_date,
        product: m.product,
        class_code: m.class_code,
        class_name: m.class_name,
        company: m.company,
        provider_code: m.provider_code,
        provider_name: m.provider_name,
        bpjs_card: m.bpjs_card,
    })
}

fn letter_dto(r: LetterRow) -> InhealthLetter {
    InhealthLetter {
        id: r.id,
        visit_id: r.visit_id,
        number: r.number,
        care: InhealthCare::parse(&r.care).unwrap_or(InhealthCare::ReferredOutpatient),
        card_number: r.card_number,
        member_name: r.member_name,
        mrn: r.mrn,
        patient_name: r.patient_name,
        unit_name: r.unit_name,
        served_on: r.served_on,
        polyclinic_code: r.polyclinic_code,
        referral_number: r.referral_number,
        referral_provider: r.referral_provider,
        referred_on: r.referred_on,
        diagnosis_code: r.diagnosis_code,
        second_diagnosis: r.second_diagnosis,
        class_code: r.class_code,
        room_service_code: r.room_service_code,
        accident: InhealthAccident::parse(&r.accident).unwrap_or(InhealthAccident::None),
        note: r.note,
        plan: r.plan,
        company: r.company,
        created_by_name: r.created_by_name,
        created_at: r.created_at,
    }
}

async fn letter_where(
    tx: &mut Tx,
    facility: Uuid,
    f: LetterFilter,
) -> AppResult<Option<LetterRow>> {
    Ok(repo::letters(tx, facility, &f).await?.pop())
}

async fn letter_row(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<LetterRow> {
    let f = LetterFilter {
        id: Some(id),
        ..LetterFilter::default()
    };
    letter_where(tx, facility, f)
        .await?
        .ok_or(AppError::NotFound("inhealth.letter_not_found"))
}

pub async fn of_visit(
    app: &App,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
) -> AppResult<VisitInhealth> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = repo::visit_facts(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let enabled = repo::setting(&mut tx, facility)
        .await?
        .is_some_and(|s| s.enabled);
    let f = LetterFilter {
        visit_id: Some(visit_id),
        ..LetterFilter::default()
    };
    Ok(VisitInhealth {
        enabled,
        letter: letter_where(&mut tx, facility, f).await?.map(letter_dto),
        polyclinic_code: v.polyclinic_code,
        diagnosis_code: v.diagnosis_code,
        inpatient: v.inpatient,
    })
}

/// Checks what was typed. The name, plan and company come from Inhealth.
fn letter_data(i: &InhealthLetterInput, today: time::Date) -> AppResult<LetterData> {
    let class_code = validate::required("class_code", &i.class_code, 3)?;
    if class_code.len() != 3 || !class_code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::invalid("class_code", "inhealth.class_invalid"));
    }
    if i.referred_on.is_some_and(|d| d > today) {
        return Err(AppError::invalid("referred_on", "visit.referral_day"));
    }
    let maybe = |field: &'static str, v: &Option<String>, max: usize| {
        validate::optional(field, v.as_deref(), max)
    };
    Ok(LetterData {
        care: i.care.as_str().into(),
        card_number: validate::required("card_number", &i.card_number, 50)?,
        member_name: String::new(),
        served_on: today,
        polyclinic_code: validate::required("polyclinic_code", &i.polyclinic_code, 20)?,
        referral_number: maybe("referral_number", &i.referral_number, 50)?,
        referral_provider: maybe("referral_provider", &i.referral_provider, 50)?,
        referred_on: i.referred_on,
        diagnosis_code: validate::required("diagnosis_code", &i.diagnosis_code, 10)?,
        second_diagnosis: maybe("second_diagnosis", &i.second_diagnosis, 10)?,
        class_code,
        room_service_code: maybe("room_service_code", &i.room_service_code, 20)?,
        accident: i.accident.as_str().into(),
        note: maybe("note", &i.note, 500)?,
        plan: None,
        company: None,
    })
}

/// The dates of a letter as text; a visit without a referral has the day
/// it is given on.
struct Dates {
    served: String,
    referred: String,
}

impl Dates {
    fn of(d: &LetterData) -> Self {
        Self {
            served: d.served_on.to_string(),
            referred: d.referred_on.unwrap_or(d.served_on).to_string(),
        }
    }
}

fn body<'a>(
    d: &'a LetterData,
    dates: &'a Dates,
    i: &InhealthLetterInput,
    mrn: &'a str,
    user: &'a str,
) -> Letter<'a> {
    fn or_empty(v: &Option<String>) -> &str {
        v.as_deref().unwrap_or_default()
    }
    Letter {
        care: i.care.code(),
        served_on: &dates.served,
        card_number: &d.card_number,
        medical_record: mrn,
        referral_number: or_empty(&d.referral_number),
        referral_provider: or_empty(&d.referral_provider),
        referred_on: &dates.referred,
        diagnosis: &d.diagnosis_code,
        second_diagnosis: or_empty(&d.second_diagnosis),
        polyclinic: &d.polyclinic_code,
        note: or_empty(&d.note),
        accident: i.accident.code(),
        class: &d.class_code,
        room_service: or_empty(&d.room_service_code),
        user,
    }
}

pub async fn issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    visit_id: Uuid,
    input: &InhealthLetterInput,
) -> AppResult<InhealthLetter> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let v = repo::visit_facts(&mut tx, facility, visit_id)
        .await?
        .ok_or(AppError::NotFound("visit.not_found"))?;
    let f = LetterFilter {
        visit_id: Some(visit_id),
        ..LetterFilter::default()
    };
    if letter_where(&mut tx, facility, f).await?.is_some() {
        return Err(AppError::Conflict("inhealth.letter_exists"));
    }
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    drop(tx);
    let mut d = letter_data(input, today)?;
    let dates = Dates::of(&d);
    let user = p.username.clone();
    let issued = connect(app, facility)
        .await?
        .issue(&body(&d, &dates, input, &v.mrn, &user))
        .await
        .map_err(upstream)?;
    d.member_name = issued.member_name.unwrap_or_else(|| d.card_number.clone());
    d.plan = issued.plan;
    d.company = issued.company;
    let id = Uuid::now_v7();
    let mut tx = app.facility_tx(facility).await?;
    repo::insert_letter(
        &mut tx,
        facility,
        (id, visit_id),
        &issued.number,
        &d,
        p.user_id.0,
    )
    .await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.inhealth.issue",
        "inhealth_letter",
        id,
    );
    r.details = json!({ "visit_id": visit_id, "number": issued.number });
    audit::append(&mut tx, &r).await?;
    let saved = letter_row(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(letter_dto(saved))
}

/// Changes a letter. The card, the kind of care and the class stay: for
/// those, delete it and make another.
pub async fn change(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &InhealthLetterInput,
) -> AppResult<InhealthLetter> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = letter_row(&mut tx, facility, id).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    drop(tx);
    let mut d = letter_data(input, today)?;
    if (
        d.card_number.as_str(),
        d.care.as_str(),
        d.class_code.as_str(),
    ) != (
        old.card_number.as_str(),
        old.care.as_str(),
        old.class_code.as_str(),
    ) {
        return Err(AppError::Conflict("inhealth.letter_fixed"));
    }
    d.served_on = old.served_on;
    let dates = Dates::of(&d);
    let user = p.username.clone();
    connect(app, facility)
        .await?
        .change(&old.number, &body(&d, &dates, input, &old.mrn, &user))
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::change_letter(&mut tx, facility, id, &d).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.inhealth.change",
        "inhealth_letter",
        id,
    );
    r.details = json!({ "number": old.number });
    audit::append(&mut tx, &r).await?;
    let saved = letter_row(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(letter_dto(saved))
}

pub async fn delete(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &InhealthDeleteInput,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 200)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = letter_row(&mut tx, facility, id).await?;
    drop(tx);
    connect(app, facility)
        .await?
        .delete(&old.number, &reason, &p.username)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::delete_letter(&mut tx, facility, id, &reason, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "integration.inhealth.delete",
        "inhealth_letter",
        id,
    );
    r.details = json!({ "number": old.number, "reason": reason });
    audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn letters(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &InhealthLetterQuery,
) -> AppResult<Vec<InhealthLetter>> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = lookup::period(
        &mut tx,
        facility,
        Some(q.from),
        Some(q.to),
        "stats.range_reversed",
    )
    .await?;
    let f = LetterFilter {
        from: Some(from),
        to: Some(to),
        ..LetterFilter::default()
    };
    Ok(repo::letters(&mut tx, facility, &f)
        .await?
        .into_iter()
        .map(letter_dto)
        .collect())
}

pub async fn bill(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<InhealthBill> {
    p.require(FacilityId(facility), codes::INHEALTH_LETTER_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    let letter = letter_row(&mut tx, facility, id).await?;
    let mut visits = vec![letter.visit_id];
    // The visit a patient was admitted from is billed with the stay.
    if let Some(origin) = inpatient::get_admission(&mut tx, facility, letter.visit_id)
        .await?
        .and_then(|a| a.origin_visit_id)
    {
        visits.push(origin);
    }
    let mut charges = Vec::new();
    for v in visits {
        if let Some(v) = visit::get(&mut tx, facility, v).await? {
            charges.extend(billing::charges(&mut tx, facility, &v).await?.0);
        }
    }
    let tariffs: Vec<Uuid> = charges.iter().filter_map(|l| l.tariff_id).collect();
    let known = repo::tariff_codes(&mut tx, facility, &tariffs).await?;
    let lines: Vec<InhealthBillLine> = charges
        .into_iter()
        .map(|l| {
            let code = known.iter().find(|k| Some(k.tariff_id) == l.tariff_id);
            // An agreed price stands for the facility's own.
            let agreed = code
                .and_then(|k| k.price)
                .filter(|_| LineKind::parse(&l.kind) != Some(LineKind::Discount));
            InhealthBillLine {
                description: l.description,
                code: code.map(|k| k.code.clone()),
                code_name: code.and_then(|k| k.name.clone()),
                quantity: l.quantity,
                price: agreed.unwrap_or(l.unit_price),
                amount: agreed.map_or(l.amount, |a| (a * l.quantity).round_dp(2)),
            }
        })
        .collect();
    Ok(InhealthBill {
        total: lines.iter().map(|l| l.amount).sum(),
        letter: letter_dto(letter),
        lines,
    })
}
