// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank. A donor gives blood, the donation is tested, and only
//! one that is negative for every required test is made into bags. A bag is
//! handed out after a cross-match, never past its date, and to another
//! blood group only on a doctor's word.

use super::cashier::number;
use super::{audit_for, lookup, validate};
use crate::dto::{
    BloodBag, BloodComponent, BloodComponentInput, BloodIssue, BloodIssueInput, BloodIssueQuery,
    BloodIssueVoid, BloodReason, BloodStockQuery, Donation, DonationInput, DonationQuery,
    DonationTests, Donor, DonorDeferral, DonorInput, DonorQuery, PurchasedBags, Separation,
};
use crate::state::Tx;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::blood::{
    self as repo, BagFilter, BagRow, ComponentRow, DonationFilter, DonationRow, DonorRow,
    IssueFilter, IssueRow, NewBag, Tests,
};
use rosela_db::repo::cashier::{self, NewAdjustment};
use rosela_db::repo::{audit, core, patient, visit};
use rosela_domain::billing::AdjustmentKind;
use rosela_domain::blood::{
    BagKind, BagStatus, BloodGroup, BloodTest, ComponentKind, DonationKind, DonationStatus,
    DonorCheck, Rhesus, compatible, donor_findings,
};
use rosela_domain::ids::FacilityId;
use rosela_domain::nik::Nik;
use rosela_domain::patient::Sex;
use rosela_domain::permission::codes;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::HashSet;
use time::{Date, Duration};
use uuid::Uuid;

fn can_read(p: &Principal, facility: Uuid) -> AppResult<()> {
    let f = FacilityId(facility);
    if !p.can(f, codes::BLOOD_MANAGE) {
        p.require(f, codes::BLOOD_READ)?;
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

fn group(blood_group: &str, rhesus: &str) -> (BloodGroup, Rhesus) {
    (
        BloodGroup::parse(blood_group).unwrap_or(BloodGroup::Ab),
        Rhesus::parse(rhesus).unwrap_or(Rhesus::Positive),
    )
}

// ----- components ------------------------------------------------------------------------

fn component_dto(r: ComponentRow) -> BloodComponent {
    BloodComponent {
        id: r.id,
        code: r.code,
        name: r.name,
        kind: ComponentKind::parse(&r.kind).unwrap_or(ComponentKind::Whole),
        shelf_days: r.shelf_days,
        price: r.price,
        is_active: r.is_active,
    }
}

pub async fn components(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<Vec<BloodComponent>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let rows = repo::components(&mut tx, facility).await?;
    Ok(rows.into_iter().map(component_dto).collect())
}

pub async fn add_component(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &BloodComponentInput,
) -> AppResult<BloodComponent> {
    put_component(app, meta, p, facility, None, input).await
}

pub async fn save_component(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &BloodComponentInput,
) -> AppResult<BloodComponent> {
    put_component(app, meta, p, facility, Some(id), input).await
}

async fn put_component(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &BloodComponentInput,
) -> AppResult<BloodComponent> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    if input.price.is_sign_negative() || input.price.round_dp(2) != input.price {
        return Err(AppError::invalid("price", "billing.amount_invalid"));
    }
    if !(1..=1100).contains(&input.shelf_days) {
        return Err(AppError::invalid("shelf_days", "blood.shelf_days_invalid"));
    }
    let row = ComponentRow {
        id: id.unwrap_or_else(Uuid::now_v7),
        code: validate::required("code", &input.code, 20)?,
        name: validate::required("name", &input.name, 100)?,
        kind: input.kind.as_str().to_owned(),
        shelf_days: input.shelf_days,
        price: input.price,
        is_active: input.is_active,
    };
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = id {
        component(&mut tx, facility, id).await?;
    }
    if !repo::save_component(&mut tx, facility, &row).await? {
        return Err(AppError::Conflict("blood.component_exists"));
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.component.save",
        ("blood_component", row.id),
        json!({ "code": row.code, "price": row.price.to_string() }),
    )
    .await?;
    tx.commit().await?;
    Ok(component_dto(row))
}

async fn component(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<ComponentRow> {
    repo::components(tx, facility)
        .await?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or(AppError::NotFound("blood.component_not_found"))
}

// ----- donors ----------------------------------------------------------------------------

fn donor_dto(r: DonorRow, today: Date) -> Donor {
    Donor {
        id: r.id,
        number: r.number,
        full_name: r.full_name,
        nik: r.nik,
        sex: Sex::parse(&r.sex).unwrap_or(Sex::Unknown),
        birth_date: r.birth_date,
        blood_group: group(&r.blood_group, &r.rhesus).0,
        rhesus: group(&r.blood_group, &r.rhesus).1,
        phone: r.phone,
        address: r.address,
        // A deferral with a last day ends by itself.
        deferred: r.deferred && r.deferred_until.is_none_or(|d| d >= today),
        deferred_until: r.deferred_until,
        defer_reason: r.defer_reason,
        donations: r.donations,
        last_donation: r.last_donation,
    }
}

pub async fn donors(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &DonorQuery,
) -> AppResult<Vec<Donor>> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let search = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let rows = repo::donors(
        &mut tx,
        facility,
        None,
        search,
        q.deferred.unwrap_or_default(),
    )
    .await?;
    Ok(rows.into_iter().map(|r| donor_dto(r, today)).collect())
}

async fn one_donor(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<Donor> {
    let today = core::facility_today(tx, facility).await?.0;
    repo::donors(tx, facility, Some(id), None, false)
        .await?
        .pop()
        .map(|r| donor_dto(r, today))
        .ok_or(AppError::NotFound("blood.donor_not_found"))
}

pub async fn add_donor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DonorInput,
) -> AppResult<Donor> {
    put_donor(app, meta, p, facility, None, input).await
}

pub async fn save_donor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DonorInput,
) -> AppResult<Donor> {
    put_donor(app, meta, p, facility, Some(id), input).await
}

async fn put_donor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Option<Uuid>,
    input: &DonorInput,
) -> AppResult<Donor> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    if input.sex == Sex::Unknown {
        return Err(AppError::invalid("sex", "blood.sex_required"));
    }
    let nik = match input.nik.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(n) => Some(Nik::parse(n).map_err(AppError::from)?.as_str().to_owned()),
    };
    let mut tx = app.facility_tx(facility).await?;
    let key = id.unwrap_or_else(Uuid::now_v7);
    let no = match id {
        Some(id) => one_donor(&mut tx, facility, id).await?.number,
        None => number(&mut tx, facility, "DN").await?,
    };
    if let Some(n) = &nik
        && repo::nik_taken(&mut tx, facility, n, key).await?
    {
        return Err(AppError::Conflict("blood.donor_exists"));
    }
    let row = DonorRow {
        id: key,
        number: no,
        full_name: validate::required("full_name", &input.full_name, 200)?,
        nik,
        sex: input.sex.as_str().to_owned(),
        birth_date: input.birth_date,
        blood_group: input.blood_group.as_str().to_owned(),
        rhesus: input.rhesus.as_str().to_owned(),
        phone: validate::optional("phone", input.phone.as_deref(), 30)?,
        address: validate::optional("address", input.address.as_deref(), 300)?,
        deferred: false,
        deferred_until: None,
        defer_reason: None,
        donations: 0,
        last_donation: None,
    };
    repo::save_donor(&mut tx, facility, &row, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donor.save",
        ("blood_donor", key),
        json!({ "number": row.number }),
    )
    .await?;
    let out = one_donor(&mut tx, facility, key).await?;
    tx.commit().await?;
    Ok(out)
}

/// Bars a donor from giving blood, or lifts that.
pub async fn defer_donor(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &DonorDeferral,
) -> AppResult<Donor> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let reason = validate::optional("reason", input.reason.as_deref(), 300)?;
    let until = input.until.filter(|_| reason.is_some());
    let mut tx = app.facility_tx(facility).await?;
    one_donor(&mut tx, facility, id).await?;
    repo::defer(&mut tx, facility, id, reason.as_deref(), until).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donor.defer",
        ("blood_donor", id),
        json!({ "deferred": reason.is_some(), "until": until }),
    )
    .await?;
    let out = one_donor(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- donations -------------------------------------------------------------------------

fn donation_dto(r: DonationRow) -> Donation {
    let test = |v: &str| BloodTest::parse(v).unwrap_or(BloodTest::Pending);
    Donation {
        id: r.id,
        number: r.number,
        donor_id: r.donor_id,
        donor_number: r.donor_number,
        donor_name: r.donor_name,
        blood_group: group(&r.blood_group, &r.rhesus).0,
        rhesus: group(&r.blood_group, &r.rhesus).1,
        donated_on: r.donated_on,
        kind: DonationKind::parse(&r.kind).unwrap_or(DonationKind::Voluntary),
        place: r.place,
        bag_kind: BagKind::parse(&r.bag_kind).unwrap_or(BagKind::Single),
        volume_ml: r.volume_ml,
        weight_kg: r.weight_kg,
        haemoglobin: r.haemoglobin,
        systolic: r.systolic,
        diastolic: r.diastolic,
        exception: r.exception,
        tests: DonationTests {
            hiv: test(&r.hiv),
            hbsag: test(&r.hbsag),
            hcv: test(&r.hcv),
            syphilis: test(&r.syphilis),
            malaria: test(&r.malaria),
        },
        tested_by_name: r.tested_by_name,
        status: DonationStatus::parse(&r.status).unwrap_or(DonationStatus::Rejected),
        reject_reason: r.reject_reason,
        created_by_name: r.created_by_name,
    }
}

pub async fn donations(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &DonationQuery,
) -> AppResult<Vec<Donation>> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    // The whole history of one donor, otherwise a period.
    let period = if q.donor_id.is_some() {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = DonationFilter {
        donor_id: q.donor_id,
        status: q.status.map(DonationStatus::as_str),
        period,
        ..DonationFilter::default()
    };
    let rows = repo::donations(&mut tx, facility, filter).await?;
    Ok(rows.into_iter().map(donation_dto).collect())
}

async fn one_donation(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<DonationRow> {
    let filter = DonationFilter {
        id: Some(id),
        ..DonationFilter::default()
    };
    repo::donations(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("blood.donation_not_found"))
}

pub async fn add_donation(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &DonationInput,
) -> AppResult<Donation> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    if !matches!(input.volume_ml, 350 | 450) {
        return Err(AppError::invalid("volume_ml", "blood.volume_invalid"));
    }
    let measured = |field, v: Decimal, most: i64| {
        if v <= Decimal::ZERO || v > Decimal::from(most) || v.round_dp(1) != v {
            Err(AppError::invalid(field, "blood.measure_invalid"))
        } else {
            Ok(v)
        }
    };
    let weight_kg = measured("weight_kg", input.weight_kg, 350)?;
    let haemoglobin = measured("haemoglobin", input.haemoglobin, 30)?;
    let place = validate::optional("place", input.place.as_deref(), 200)?;
    let exception = validate::optional("exception", input.exception.as_deref(), 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::lock_donor(&mut tx, facility, input.donor_id).await? {
        return Err(AppError::invalid("donor_id", "blood.donor_not_found"));
    }
    let donor = one_donor(&mut tx, facility, input.donor_id).await?;
    if donor.deferred {
        return Err(AppError::Conflict("blood.donor_deferred"));
    }
    if input.donated_on > core::facility_today(&mut tx, facility).await?.0 {
        return Err(AppError::invalid("donated_on", "form.observed_in_future"));
    }
    let findings = donor_findings(&DonorCheck {
        birth_date: donor.birth_date,
        day: input.donated_on,
        last_donation: donor.last_donation,
        volume_ml: input.volume_ml,
        weight_kg,
        haemoglobin,
        systolic: input.systolic,
        diastolic: input.diastolic,
    });
    if let (Some((field, code)), None) = (findings.first(), &exception) {
        return Err(AppError::invalid(field, code));
    }
    let id = Uuid::now_v7();
    let no = number(&mut tx, facility, "DD").await?;
    let row = DonationRow {
        id,
        number: no,
        donor_id: donor.id,
        donor_number: donor.number,
        donor_name: donor.full_name,
        blood_group: donor.blood_group.as_str().into(),
        rhesus: donor.rhesus.as_str().into(),
        donated_on: input.donated_on,
        kind: input.kind.as_str().into(),
        place,
        bag_kind: input.bag_kind.as_str().into(),
        volume_ml: input.volume_ml,
        weight_kg,
        haemoglobin,
        systolic: input.systolic,
        diastolic: input.diastolic,
        // Kept only where there was something to except.
        exception: exception.filter(|_| !findings.is_empty()),
        hiv: String::new(),
        hbsag: String::new(),
        hcv: String::new(),
        syphilis: String::new(),
        malaria: String::new(),
        tested_by_name: None,
        status: String::new(),
        reject_reason: None,
        created_by_name: String::new(),
    };
    repo::insert_donation(&mut tx, facility, &row, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donation.create",
        ("blood_donation", id),
        json!({ "number": row.number, "exception": row.exception.is_some() }),
    )
    .await?;
    let out = donation_dto(one_donation(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(out)
}

async fn donation_status(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<DonationStatus> {
    let status = repo::lock_donation(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("blood.donation_not_found"))?;
    Ok(DonationStatus::parse(&status).unwrap_or(DonationStatus::Rejected))
}

/// Enters the tests. A reactive one rejects the donation and bars the
/// donor until someone has spoken with them.
pub async fn save_tests(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    t: &DonationTests,
) -> AppResult<Donation> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if !matches!(
        donation_status(&mut tx, facility, id).await?,
        DonationStatus::Collected | DonationStatus::Cleared
    ) {
        return Err(AppError::Conflict("blood.donation_closed"));
    }
    let required = [t.hiv, t.hbsag, t.hcv, t.syphilis];
    let reactive = required.contains(&BloodTest::Reactive) || t.malaria == BloodTest::Reactive;
    let status = if reactive {
        DonationStatus::Rejected
    } else if required.iter().all(|r| *r == BloodTest::Negative) {
        DonationStatus::Cleared
    } else {
        DonationStatus::Collected
    };
    let why = "Uji saring reaktif";
    let row = Tests {
        hiv: t.hiv.as_str(),
        hbsag: t.hbsag.as_str(),
        hcv: t.hcv.as_str(),
        syphilis: t.syphilis.as_str(),
        malaria: t.malaria.as_str(),
        status: status.as_str(),
        reject_reason: reactive.then_some(why),
    };
    repo::save_tests(&mut tx, facility, id, &row, p.user_id.0).await?;
    let saved = one_donation(&mut tx, facility, id).await?;
    if reactive {
        repo::defer(&mut tx, facility, saved.donor_id, Some(why), None).await?;
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donation.test",
        ("blood_donation", id),
        json!({ "status": status }),
    )
    .await?;
    tx.commit().await?;
    Ok(donation_dto(saved))
}

/// Rejects a donation for another reason than its tests.
pub async fn reject_donation(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &BloodReason,
) -> AppResult<Donation> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !matches!(
        donation_status(&mut tx, facility, id).await?,
        DonationStatus::Collected | DonationStatus::Cleared
    ) {
        return Err(AppError::Conflict("blood.donation_closed"));
    }
    let status = DonationStatus::Rejected.as_str();
    repo::close_donation(&mut tx, facility, id, status, Some(&reason)).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donation.reject",
        ("blood_donation", id),
        json!({ "reason": reason }),
    )
    .await?;
    let out = donation_dto(one_donation(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(out)
}

/// Makes a cleared donation into bags, one per component.
pub async fn separate(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &Separation,
) -> AppResult<Vec<BloodBag>> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    if donation_status(&mut tx, facility, id).await? != DonationStatus::Cleared {
        return Err(AppError::Conflict("blood.donation_not_cleared"));
    }
    let d = donation_dto(one_donation(&mut tx, facility, id).await?);
    let distinct: HashSet<Uuid> = input.component_ids.iter().copied().collect();
    if distinct.is_empty()
        || distinct.len() != input.component_ids.len()
        || distinct.len() > d.bag_kind.parts()
    {
        return Err(AppError::invalid("component_ids", "blood.parts_invalid"));
    }
    for component_id in &input.component_ids {
        let c = component(&mut tx, facility, *component_id).await?;
        let bag = NewBag {
            id: Uuid::now_v7(),
            number: &d.number,
            component_id: c.id,
            blood_group: d.blood_group.as_str(),
            rhesus: d.rhesus.as_str(),
            donation_id: Some(id),
            source: None,
            collected_on: d.donated_on,
            expires_on: d.donated_on + Duration::days(i64::from(c.shelf_days)),
        };
        if !repo::insert_bag(&mut tx, facility, &bag, p.user_id.0).await? {
            return Err(AppError::Conflict("blood.bag_exists"));
        }
    }
    let status = DonationStatus::Separated.as_str();
    repo::close_donation(&mut tx, facility, id, status, None).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.donation.separate",
        ("blood_donation", id),
        json!({ "bags": input.component_ids.len() }),
    )
    .await?;
    let filter = BagFilter {
        donation_id: Some(id),
        ..BagFilter::default()
    };
    let out = bag_list(&mut tx, facility, filter).await?;
    tx.commit().await?;
    Ok(out)
}

// ----- stock -----------------------------------------------------------------------------

fn bag_dto(b: BagRow, today: Date) -> BloodBag {
    BloodBag {
        id: b.id,
        number: b.number,
        component_id: b.component_id,
        component: b.component,
        kind: ComponentKind::parse(&b.kind).unwrap_or(ComponentKind::Whole),
        blood_group: group(&b.blood_group, &b.rhesus).0,
        rhesus: group(&b.blood_group, &b.rhesus).1,
        source: b.source,
        collected_on: b.collected_on,
        expires_on: b.expires_on,
        expired: b.expires_on < today,
        status: BagStatus::parse(&b.status).unwrap_or(BagStatus::Discarded),
        price: b.price.unwrap_or(b.list_price),
        discard_reason: b.discard_reason,
    }
}

async fn bag_list(tx: &mut Tx, facility: Uuid, f: BagFilter<'_>) -> AppResult<Vec<BloodBag>> {
    let today = core::facility_today(tx, facility).await?.0;
    let rows = repo::bags(tx, facility, f).await?;
    Ok(rows.into_iter().map(|b| bag_dto(b, today)).collect())
}

/// The bags in stock; with another status, those collected in a period.
pub async fn bags(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &BloodStockQuery,
) -> AppResult<Vec<BloodBag>> {
    can_read(p, facility)?;
    let status = q.status.unwrap_or(BagStatus::Available);
    let mut tx = app.facility_tx(facility).await?;
    let period = if status == BagStatus::Available {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = BagFilter {
        status: Some(status.as_str()),
        period,
        ..BagFilter::default()
    };
    bag_list(&mut tx, facility, filter).await
}

/// Takes bags in from another blood centre.
pub async fn receive_bags(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PurchasedBags,
) -> AppResult<Vec<BloodBag>> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let source = validate::required("source", &input.source, 200)?;
    if input.bags.is_empty() || input.bags.len() > 200 {
        return Err(AppError::invalid("bags", "blood.bags_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let today = core::facility_today(&mut tx, facility).await?.0;
    let mut ids = Vec::new();
    for b in &input.bags {
        let no = validate::required("bags", &b.number, 60)?;
        if b.expires_on < b.collected_on || b.collected_on > today || b.expires_on < today {
            return Err(AppError::invalid("bags", "blood.bag_dates_invalid"));
        }
        component(&mut tx, facility, b.component_id).await?;
        let bag = NewBag {
            id: Uuid::now_v7(),
            number: &no,
            component_id: b.component_id,
            blood_group: b.blood_group.as_str(),
            rhesus: b.rhesus.as_str(),
            donation_id: None,
            source: Some(&source),
            collected_on: b.collected_on,
            expires_on: b.expires_on,
        };
        if !repo::insert_bag(&mut tx, facility, &bag, p.user_id.0).await? {
            return Err(AppError::Conflict("blood.bag_exists"));
        }
        log(
            &mut tx,
            meta,
            p,
            facility,
            "blood.bag.receive",
            ("blood_bag", bag.id),
            json!({ "number": no, "source": source }),
        )
        .await?;
        ids.push(bag.id);
    }
    let filter = BagFilter {
        ids: Some(&ids),
        ..BagFilter::default()
    };
    let out = bag_list(&mut tx, facility, filter).await?;
    tx.commit().await?;
    Ok(out)
}

pub async fn discard_bag(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &BloodReason,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    if !repo::discard_bag(&mut tx, facility, id, &reason).await? {
        return Err(AppError::Conflict("blood.bag_not_available"));
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.bag.discard",
        ("blood_bag", id),
        json!({ "reason": reason }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

// ----- handing out -----------------------------------------------------------------------

async fn issue_dto(tx: &mut Tx, facility: Uuid, r: IssueRow) -> AppResult<BloodIssue> {
    let filter = BagFilter {
        issue_id: Some(r.id),
        ..BagFilter::default()
    };
    let bags = bag_list(tx, facility, filter).await?;
    let (blood_group, rhesus) = group(&r.blood_group, &r.rhesus);
    Ok(BloodIssue {
        id: r.id,
        number: r.number,
        visit_id: r.visit_id,
        mrn: r.mrn,
        recipient: r.recipient,
        destination: r.destination,
        blood_group,
        rhesus,
        crossmatch: r.crossmatch,
        received_by: r.received_by,
        exception: r.exception,
        note: r.note,
        total: r.total,
        issued_at: r.issued_at,
        issued_by_name: r.issued_by_name,
        void_reason: r.void_reason,
        bags,
    })
}

pub async fn issues(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &BloodIssueQuery,
) -> AppResult<Vec<BloodIssue>> {
    can_read(p, facility)?;
    let mut tx = app.facility_tx(facility).await?;
    let period = if q.visit_id.is_some() {
        None
    } else {
        Some(lookup::period(&mut tx, facility, q.from, q.to, "stats.range_reversed").await?)
    };
    let filter = IssueFilter {
        id: None,
        visit_id: q.visit_id,
        period,
    };
    let mut out = Vec::new();
    for r in repo::issues(&mut tx, facility, filter).await? {
        out.push(issue_dto(&mut tx, facility, r).await?);
    }
    Ok(out)
}

async fn one_issue(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<IssueRow> {
    let filter = IssueFilter {
        id: Some(id),
        ..IssueFilter::default()
    };
    repo::issues(tx, facility, filter)
        .await?
        .pop()
        .ok_or(AppError::NotFound("blood.issue_not_found"))
}

/// Hands out bags. For a patient here, what they cost goes on the invoice
/// of the visit.
pub async fn issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &BloodIssueInput,
) -> AppResult<BloodIssue> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let crossmatch = validate::required("crossmatch", &input.crossmatch, 200)?;
    let received_by = validate::required("received_by", &input.received_by, 200)?;
    let destination = validate::optional("destination", input.destination.as_deref(), 200)?;
    let exception = validate::optional("exception", input.exception.as_deref(), 300)?;
    let note = validate::optional("note", input.note.as_deref(), 500)?;
    let ids: HashSet<Uuid> = input.bag_ids.iter().copied().collect();
    if ids.is_empty() || ids.len() != input.bag_ids.len() || ids.len() > 50 {
        return Err(AppError::invalid("bag_ids", "blood.bags_invalid"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let recipient = match input.visit_id {
        Some(v) => {
            let v = visit::get(&mut tx, facility, v)
                .await?
                .ok_or(AppError::NotFound("visit.not_found"))?;
            patient::get(&mut tx, facility, v.patient_id)
                .await?
                .ok_or(AppError::NotFound("patient.not_found"))?
                .full_name
        }
        None => validate::required(
            "recipient",
            input.recipient.as_deref().unwrap_or_default(),
            200,
        )?,
    };
    let locked = repo::lock_bags(&mut tx, facility, &input.bag_ids).await?;
    let filter = BagFilter {
        ids: Some(&input.bag_ids),
        ..BagFilter::default()
    };
    let bags = bag_list(&mut tx, facility, filter).await?;
    if locked != ids.len() || bags.iter().any(|b| b.status != BagStatus::Available) {
        return Err(AppError::Conflict("blood.bag_not_available"));
    }
    if bags.iter().any(|b| b.expired) {
        return Err(AppError::Conflict("blood.bag_expired"));
    }
    let to = (input.blood_group, input.rhesus);
    let fits = bags
        .iter()
        .all(|b| compatible(b.kind, (b.blood_group, b.rhesus), to));
    if !fits && exception.is_none() {
        return Err(AppError::invalid("bag_ids", "blood.group_mismatch"));
    }
    let total: Decimal = bags.iter().map(|b| b.price).sum();
    let no = number(&mut tx, facility, "SD").await?;
    let id = Uuid::now_v7();
    let mut adjustment_id = None;
    if let Some(visit_id) = input.visit_id
        && total > Decimal::ZERO
    {
        super::cashier::unpaid_visit(&mut tx, facility, visit_id).await?;
        let a = Uuid::now_v7();
        let names = bags
            .iter()
            .map(|b| format!("{} {}", b.component, b.number))
            .collect::<Vec<_>>()
            .join(", ");
        let description: String = format!("Darah {no}: {names}").chars().take(200).collect();
        cashier::insert_adjustment(
            &mut tx,
            &NewAdjustment {
                id: a,
                facility_id: facility,
                visit_id,
                kind: AdjustmentKind::Extra.as_str(),
                description: &description,
                amount: total,
                created_by: p.user_id.0,
            },
        )
        .await?;
        adjustment_id = Some(a);
    }
    let row = IssueRow {
        id,
        number: no,
        visit_id: input.visit_id,
        mrn: None,
        recipient,
        destination,
        blood_group: input.blood_group.as_str().into(),
        rhesus: input.rhesus.as_str().into(),
        crossmatch,
        received_by,
        exception: exception.filter(|_| !fits),
        note,
        total,
        adjustment_id,
        issued_at: time::OffsetDateTime::now_utc(),
        issued_by_name: String::new(),
        void_reason: None,
    };
    repo::insert_issue(&mut tx, facility, &row, &input.bag_ids, p.user_id.0).await?;
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.issue.create",
        ("blood_issue", id),
        json!({ "number": row.number, "bags": bags.len(), "exception": !fits }),
    )
    .await?;
    let saved = one_issue(&mut tx, facility, id).await?;
    let out = issue_dto(&mut tx, facility, saved).await?;
    tx.commit().await?;
    if let (Some(v), Some(_)) = (input.visit_id, adjustment_id) {
        app.events.billing_changed(facility, v).await;
    }
    Ok(out)
}

/// Takes back what was handed out. The charge goes off the invoice, which
/// must not be paid yet.
pub async fn void_issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
    input: &BloodIssueVoid,
) -> AppResult<BloodIssue> {
    p.require(FacilityId(facility), codes::BLOOD_MANAGE)?;
    let reason = validate::required("reason", &input.reason, 300)?;
    let mut tx = app.facility_tx(facility).await?;
    let before = one_issue(&mut tx, facility, id).await?;
    if !repo::void_issue(&mut tx, facility, id, &reason, input.discard, p.user_id.0).await? {
        return Err(AppError::Conflict("blood.issue_voided"));
    }
    if let (Some(v), Some(a)) = (before.visit_id, before.adjustment_id) {
        super::cashier::unpaid_visit(&mut tx, facility, v).await?;
        // The cashier may have taken it off already.
        cashier::remove_adjustment(&mut tx, facility, v, a, p.user_id.0).await?;
    }
    log(
        &mut tx,
        meta,
        p,
        facility,
        "blood.issue.void",
        ("blood_issue", id),
        json!({ "number": before.number, "reason": reason, "discard": input.discard }),
    )
    .await?;
    let saved = one_issue(&mut tx, facility, id).await?;
    let out = issue_dto(&mut tx, facility, saved).await?;
    tx.commit().await?;
    if let (Some(v), Some(_)) = (before.visit_id, before.adjustment_id) {
        app.events.billing_changed(facility, v).await;
    }
    Ok(out)
}
