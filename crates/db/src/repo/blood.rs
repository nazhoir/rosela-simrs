// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank: donors, donations, bags and what was handed out.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ComponentRow {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub shelf_days: i16,
    pub price: Decimal,
    pub is_active: bool,
}

pub async fn components(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<Vec<ComponentRow>> {
    sqlx::query_as!(
        ComponentRow,
        "SELECT id, code, name, kind, shelf_days, price, is_active FROM blood.component
         WHERE facility_id = $1 ORDER BY is_active DESC, code",
        facility_id
    )
    .fetch_all(c)
    .await
}

/// Adds or changes a component. False when another one has the code.
pub async fn save_component(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &ComponentRow,
) -> sqlx::Result<bool> {
    let taken = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM blood.component
           WHERE facility_id = $1 AND lower(code) = lower($2) AND id <> $3) AS "taken!""#,
        facility_id,
        r.code,
        r.id
    )
    .fetch_one(&mut *c)
    .await?;
    if taken {
        return Ok(false);
    }
    sqlx::query!(
        "INSERT INTO blood.component (id, facility_id, code, name, kind, shelf_days, price,
                                      is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, name = EXCLUDED.name,
             kind = EXCLUDED.kind, shelf_days = EXCLUDED.shelf_days, price = EXCLUDED.price,
             is_active = EXCLUDED.is_active",
        r.id,
        facility_id,
        r.code,
        r.name,
        r.kind,
        r.shelf_days,
        r.price,
        r.is_active
    )
    .execute(c)
    .await?;
    Ok(true)
}

// ----- donors ----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DonorRow {
    pub id: Uuid,
    pub number: String,
    pub full_name: String,
    pub nik: Option<String>,
    pub sex: String,
    pub birth_date: Date,
    pub blood_group: String,
    pub rhesus: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub deferred: bool,
    pub deferred_until: Option<Date>,
    pub defer_reason: Option<String>,
    pub donations: i64,
    pub last_donation: Option<Date>,
}

/// Donors by name, number, NIK or phone, or the one asked for.
pub async fn donors(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    search: Option<&str>,
    deferred_only: bool,
) -> sqlx::Result<Vec<DonorRow>> {
    sqlx::query_as!(
        DonorRow,
        r#"SELECT d.id, d.number, d.full_name, d.nik, d.sex, d.birth_date, d.blood_group,
                  d.rhesus, d.phone, d.address, d.deferred, d.deferred_until, d.defer_reason,
                  x.n AS "donations!", x.last AS "last_donation?"
           FROM blood.donor d
           CROSS JOIN LATERAL (SELECT count(*) AS n, max(o.donated_on) AS last
                               FROM blood.donation o WHERE o.donor_id = d.id) x
           WHERE d.facility_id = $1 AND ($2::uuid IS NULL OR d.id = $2)
             AND ($3::text IS NULL OR d.full_name ILIKE '%' || $3 || '%' OR d.number ILIKE $3 || '%'
                  OR d.nik = $3 OR d.phone = $3)
             AND (NOT $4 OR d.deferred)
           ORDER BY d.full_name, d.id LIMIT 200"#,
        facility_id,
        id,
        search,
        deferred_only
    )
    .fetch_all(c)
    .await
}

/// Locks a donor, so that two donations cannot be recorded side by side.
pub async fn lock_donor(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM blood.donor WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await?
    .is_some())
}

/// Whether another donor has this NIK.
pub async fn nik_taken(
    c: &mut PgConnection,
    facility_id: Uuid,
    nik: &str,
    id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT FROM blood.donor
           WHERE facility_id = $1 AND nik = $2 AND id <> $3) AS "taken!""#,
        facility_id,
        nik,
        id
    )
    .fetch_one(c)
    .await
}

pub async fn save_donor(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &DonorRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO blood.donor (id, facility_id, number, full_name, nik, sex, birth_date,
                blood_group, rhesus, phone, address, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         ON CONFLICT (id) DO UPDATE SET full_name = EXCLUDED.full_name, nik = EXCLUDED.nik,
             sex = EXCLUDED.sex, birth_date = EXCLUDED.birth_date,
             blood_group = EXCLUDED.blood_group, rhesus = EXCLUDED.rhesus,
             phone = EXCLUDED.phone, address = EXCLUDED.address",
        r.id,
        facility_id,
        r.number,
        r.full_name,
        r.nik,
        r.sex,
        r.birth_date,
        r.blood_group,
        r.rhesus,
        r.phone,
        r.address,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Bars a donor from giving, or lifts that when there is no reason.
pub async fn defer(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: Option<&str>,
    until: Option<Date>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE blood.donor SET deferred = $3::text IS NOT NULL, defer_reason = $3,
                deferred_until = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        reason,
        until
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- donations -------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DonationRow {
    pub id: Uuid,
    pub number: String,
    pub donor_id: Uuid,
    pub donor_number: String,
    pub donor_name: String,
    pub blood_group: String,
    pub rhesus: String,
    pub donated_on: Date,
    pub kind: String,
    pub place: Option<String>,
    pub bag_kind: String,
    pub volume_ml: i16,
    pub weight_kg: Decimal,
    pub haemoglobin: Decimal,
    pub systolic: i16,
    pub diastolic: i16,
    pub exception: Option<String>,
    pub hiv: String,
    pub hbsag: String,
    pub hcv: String,
    pub syphilis: String,
    pub malaria: String,
    pub tested_by_name: Option<String>,
    pub status: String,
    pub reject_reason: Option<String>,
    pub created_by_name: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DonationFilter<'a> {
    pub id: Option<Uuid>,
    pub donor_id: Option<Uuid>,
    pub status: Option<&'a str>,
    pub period: Option<(Date, Date)>,
}

pub async fn donations(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: DonationFilter<'_>,
) -> sqlx::Result<Vec<DonationRow>> {
    sqlx::query_as!(
        DonationRow,
        r#"SELECT o.id, o.number, o.donor_id, d.number AS donor_number, d.full_name AS donor_name,
                  d.blood_group, d.rhesus, o.donated_on, o.kind, o.place, o.bag_kind, o.volume_ml,
                  o.weight_kg, o.haemoglobin, o.systolic, o.diastolic, o.exception, o.hiv, o.hbsag,
                  o.hcv, o.syphilis, o.malaria, t.display_name AS "tested_by_name?", o.status,
                  o.reject_reason, u.display_name AS created_by_name
           FROM blood.donation o
           JOIN blood.donor d ON d.id = o.donor_id
           JOIN iam.user_account u ON u.id = o.created_by
           LEFT JOIN iam.user_account t ON t.id = o.tested_by
           WHERE o.facility_id = $1 AND ($2::uuid IS NULL OR o.id = $2)
             AND ($3::uuid IS NULL OR o.donor_id = $3) AND ($4::text IS NULL OR o.status = $4)
             AND ($5::date IS NULL OR o.donated_on BETWEEN $5 AND $6)
           ORDER BY o.donated_on DESC, o.number DESC LIMIT 2000"#,
        facility_id,
        f.id,
        f.donor_id,
        f.status,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

pub async fn insert_donation(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &DonationRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO blood.donation (id, facility_id, number, donor_id, donated_on, kind, place,
                bag_kind, volume_ml, weight_kg, haemoglobin, systolic, diastolic, exception,
                created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        r.id,
        facility_id,
        r.number,
        r.donor_id,
        r.donated_on,
        r.kind,
        r.place,
        r.bag_kind,
        r.volume_ml,
        r.weight_kg,
        r.haemoglobin,
        r.systolic,
        r.diastolic,
        r.exception,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Locks a donation and returns its status.
pub async fn lock_donation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM blood.donation WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug)]
pub struct Tests<'a> {
    pub hiv: &'a str,
    pub hbsag: &'a str,
    pub hcv: &'a str,
    pub syphilis: &'a str,
    pub malaria: &'a str,
    pub status: &'a str,
    pub reject_reason: Option<&'a str>,
}

pub async fn save_tests(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    t: &Tests<'_>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE blood.donation SET hiv = $3, hbsag = $4, hcv = $5, syphilis = $6, malaria = $7,
                status = $8, reject_reason = $9, tested_at = now(), tested_by = $10
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        t.hiv,
        t.hbsag,
        t.hcv,
        t.syphilis,
        t.malaria,
        t.status,
        t.reject_reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn close_donation(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    status: &str,
    reject_reason: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE blood.donation SET status = $3, reject_reason = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        status,
        reject_reason
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- bags ------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct BagRow {
    pub id: Uuid,
    pub number: String,
    pub component_id: Uuid,
    pub component: String,
    pub kind: String,
    pub list_price: Decimal,
    pub blood_group: String,
    pub rhesus: String,
    pub donation_id: Option<Uuid>,
    pub source: Option<String>,
    pub collected_on: Date,
    pub expires_on: Date,
    pub status: String,
    pub issue_id: Option<Uuid>,
    pub price: Option<Decimal>,
    pub discard_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BagFilter<'a> {
    pub ids: Option<&'a [Uuid]>,
    pub issue_id: Option<Uuid>,
    pub donation_id: Option<Uuid>,
    pub status: Option<&'a str>,
    /// Bags that came in during these days.
    pub period: Option<(Date, Date)>,
}

pub async fn bags(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: BagFilter<'_>,
) -> sqlx::Result<Vec<BagRow>> {
    sqlx::query_as!(
        BagRow,
        "SELECT b.id, b.number, b.component_id, k.name AS component, k.kind,
                k.price AS list_price, b.blood_group, b.rhesus, b.donation_id, b.source,
                b.collected_on, b.expires_on, b.status, b.issue_id, b.price, b.discard_reason
         FROM blood.bag b JOIN blood.component k ON k.id = b.component_id
         WHERE b.facility_id = $1 AND ($2::uuid[] IS NULL OR b.id = ANY($2))
           AND ($3::uuid IS NULL OR b.issue_id = $3) AND ($4::uuid IS NULL OR b.donation_id = $4)
           AND ($5::text IS NULL OR b.status = $5)
           AND ($6::date IS NULL OR b.collected_on BETWEEN $6 AND $7)
         ORDER BY b.expires_on, b.number LIMIT 2000",
        facility_id,
        f.ids,
        f.issue_id,
        f.donation_id,
        f.status,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

/// Locks bags in a fixed order, so that two people cannot hand out one.
pub async fn lock_bags(
    c: &mut PgConnection,
    facility_id: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<usize> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM blood.bag WHERE facility_id = $1 AND id = ANY($2) ORDER BY id FOR UPDATE",
        facility_id,
        ids
    )
    .fetch_all(c)
    .await?
    .len())
}

#[derive(Debug)]
pub struct NewBag<'a> {
    pub id: Uuid,
    pub number: &'a str,
    pub component_id: Uuid,
    pub blood_group: &'a str,
    pub rhesus: &'a str,
    pub donation_id: Option<Uuid>,
    pub source: Option<&'a str>,
    pub collected_on: Date,
    pub expires_on: Date,
}

/// False when a bag of this component with the number is there already.
pub async fn insert_bag(
    c: &mut PgConnection,
    facility_id: Uuid,
    b: &NewBag<'_>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "INSERT INTO blood.bag (id, facility_id, number, component_id, blood_group, rhesus,
                donation_id, source, collected_on, expires_on, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (facility_id, lower(number), component_id) DO NOTHING",
        b.id,
        facility_id,
        b.number,
        b.component_id,
        b.blood_group,
        b.rhesus,
        b.donation_id,
        b.source,
        b.collected_on,
        b.expires_on,
        by
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

pub async fn discard_bag(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE blood.bag SET status = 'discarded', discard_reason = $3
         WHERE facility_id = $1 AND id = $2 AND status = 'available'",
        facility_id,
        id,
        reason
    )
    .execute(c)
    .await?
    .rows_affected();
    Ok(n == 1)
}

// ----- handing out -----------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct IssueRow {
    pub id: Uuid,
    pub number: String,
    pub visit_id: Option<Uuid>,
    pub mrn: Option<String>,
    pub recipient: String,
    pub destination: Option<String>,
    pub blood_group: String,
    pub rhesus: String,
    pub crossmatch: String,
    pub received_by: String,
    pub exception: Option<String>,
    pub note: Option<String>,
    pub total: Decimal,
    pub adjustment_id: Option<Uuid>,
    pub issued_at: OffsetDateTime,
    pub issued_by_name: String,
    pub void_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct IssueFilter {
    pub id: Option<Uuid>,
    pub visit_id: Option<Uuid>,
    /// Days in the time zone of the facility.
    pub period: Option<(Date, Date)>,
}

pub async fn issues(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: IssueFilter,
) -> sqlx::Result<Vec<IssueRow>> {
    sqlx::query_as!(
        IssueRow,
        r#"SELECT i.id, i.number, i.visit_id, p.mrn AS "mrn?", i.recipient, i.destination,
                  i.blood_group, i.rhesus, i.crossmatch, i.received_by, i.exception, i.note,
                  i.total, i.adjustment_id, i.issued_at, u.display_name AS issued_by_name,
                  i.void_reason
           FROM blood.issue i
           JOIN iam.user_account u ON u.id = i.issued_by
           JOIN core.facility f ON f.id = i.facility_id
           LEFT JOIN visit.visit v ON v.id = i.visit_id
           LEFT JOIN patient.patient p ON p.id = v.patient_id
           WHERE i.facility_id = $1 AND ($2::uuid IS NULL OR i.id = $2)
             AND ($3::uuid IS NULL OR i.visit_id = $3)
             AND ($4::date IS NULL
                  OR (i.issued_at AT TIME ZONE f.time_zone)::date BETWEEN $4 AND $5)
           ORDER BY i.issued_at DESC LIMIT 2000"#,
        facility_id,
        f.id,
        f.visit_id,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

/// Records what is handed out and takes the bags out of the stock.
pub async fn insert_issue(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &IssueRow,
    bags: &[Uuid],
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO blood.issue (id, facility_id, number, visit_id, recipient, destination,
                blood_group, rhesus, crossmatch, received_by, exception, note, total,
                adjustment_id, issued_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        r.id,
        facility_id,
        r.number,
        r.visit_id,
        r.recipient,
        r.destination,
        r.blood_group,
        r.rhesus,
        r.crossmatch,
        r.received_by,
        r.exception,
        r.note,
        r.total,
        r.adjustment_id,
        by
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE blood.bag b SET status = 'issued', issue_id = $2, price = k.price
         FROM blood.component k
         WHERE k.id = b.component_id AND b.facility_id = $1 AND b.id = ANY($3)",
        facility_id,
        r.id,
        bags
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Takes a handing out back. The bags return to the stock, or are
/// discarded with a reason. False when it was taken back already.
pub async fn void_issue(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    reason: &str,
    discard: bool,
    by: Uuid,
) -> sqlx::Result<bool> {
    let n = sqlx::query!(
        "UPDATE blood.issue SET voided_at = now(), voided_by = $4, void_reason = $3
         WHERE facility_id = $1 AND id = $2 AND voided_at IS NULL",
        facility_id,
        id,
        reason,
        by
    )
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n == 0 {
        return Ok(false);
    }
    sqlx::query!(
        "UPDATE blood.bag SET issue_id = NULL, price = NULL,
                status = CASE WHEN $3 THEN 'discarded' ELSE 'available' END,
                discard_reason = CASE WHEN $3 THEN $4 END
         WHERE facility_id = $1 AND issue_id = $2",
        facility_id,
        id,
        discard,
        reason
    )
    .execute(c)
    .await?;
    Ok(true)
}
