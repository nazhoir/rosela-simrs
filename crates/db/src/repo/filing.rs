// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders: shelves, movements, loans and retention.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

// ----- folders ----------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct FolderRow {
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub birth_date: Date,
    /// None when the patient has no registered folder.
    pub status: Option<String>,
    pub place: Option<String>,
    pub hold_reason: Option<String>,
    /// Discharge counts, and someone still on a ward counts as today.
    pub last_visit: Date,
    /// Scanned documents in the electronic record.
    pub scans: i64,
    /// The latest move of any visit.
    pub last_move: Option<String>,
    pub moved_to: Option<String>,
    pub borrower: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FolderFilter<'a> {
    pub id: Option<Uuid>,
    pub search: Option<&'a str>,
    pub group: Option<&'a str>,
    /// The last visit was on or before this day.
    pub still_since: Option<Date>,
}

pub async fn folders(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: FolderFilter<'_>,
) -> sqlx::Result<Vec<FolderRow>> {
    let like = f
        .search
        .map(|s| format!("%{}%", s.replace(['%', '_', '\\'], "")));
    sqlx::query_as!(
        FolderRow,
        r#"SELECT p.id AS patient_id, p.mrn, p.full_name, p.birth_date, f.status AS "status?",
                  f.place, f.hold_reason, l.last_visit AS "last_visit!",
                  (SELECT count(*) FROM emr.file s
                   WHERE s.patient_id = p.id AND s.removed_at IS NULL) AS "scans!",
                  m.kind AS "last_move?", m.unit AS "moved_to?", b.borrower AS "borrower?"
           FROM patient.patient p
           JOIN core.facility h ON h.id = p.facility_id
           LEFT JOIN filing.folder f ON f.patient_id = p.id
           LEFT JOIN filing.loan b ON b.patient_id = p.id AND b.returned_at IS NULL
           LEFT JOIN LATERAL (
               SELECT m.kind, u.name AS unit FROM filing.movement m
               JOIN visit.visit v ON v.id = m.visit_id JOIN core.unit u ON u.id = v.unit_id
               WHERE m.patient_id = p.id AND m.undone_at IS NULL
               ORDER BY m.moved_at DESC, m.id DESC LIMIT 1) m ON true
           CROSS JOIN LATERAL (
               SELECT coalesce(max(greatest(v.visit_date, CASE WHEN a.visit_id IS NOT NULL
                          THEN (coalesce(a.discharged_at, now()) AT TIME ZONE h.time_zone)::date END)),
                      (p.created_at AT TIME ZONE h.time_zone)::date) AS last_visit
               FROM visit.visit v LEFT JOIN inpatient.admission a ON a.visit_id = v.id
               WHERE v.patient_id = p.id AND v.status NOT IN ('cancelled', 'skipped')) l
           WHERE p.facility_id = $1 AND ($2::uuid IS NULL OR p.id = $2)
             AND ($3::text IS NULL OR p.full_name ILIKE $3 OR p.mrn ILIKE $3
                  OR replace(p.mrn, '-', '') ILIKE $3 OR f.place ILIKE $3)
             AND CASE $4::text
                 WHEN 'to_inactive' THEN f.status = 'active' AND l.last_visit <= $5
                 WHEN 'to_destroy' THEN f.status IN ('active', 'inactive')
                      AND f.hold_reason IS NULL AND b.id IS NULL AND l.last_visit <= $5
                      AND coalesce(m.kind, 'returned') NOT IN ('sent', 'received', 'to_ward')
                 WHEN 'held' THEN f.hold_reason IS NOT NULL
                 WHEN 'destroyed' THEN f.status = 'destroyed'
                 ELSE true END
           ORDER BY CASE WHEN $4 IS NULL THEN NULL ELSE l.last_visit END, p.mrn LIMIT 500"#,
        facility_id,
        f.id,
        like,
        f.group,
        f.still_since
    )
    .fetch_all(c)
    .await
}

pub async fn save_folder(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    (status, place, hold_reason): (&str, Option<&str>, Option<&str>),
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.folder (patient_id, facility_id, status, place, hold_reason, updated_by)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (patient_id) DO UPDATE SET status = EXCLUDED.status, place = EXCLUDED.place,
             hold_reason = EXCLUDED.hold_reason, updated_at = now(), updated_by = EXCLUDED.updated_by",
        patient_id,
        facility_id,
        status,
        place,
        hold_reason,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Registers a folder that turns up in use; one destroyed before starts anew.
pub async fn use_folder(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.folder (patient_id, facility_id, updated_by) VALUES ($1, $2, $3)
         ON CONFLICT (patient_id) DO UPDATE SET status = 'active',
             place = CASE WHEN folder.status = 'destroyed' THEN NULL ELSE folder.place END,
             updated_at = now(), updated_by = EXCLUDED.updated_by
             WHERE folder.status <> 'active'",
        patient_id,
        facility_id,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Registers a folder for every patient up to a day who has none yet.
pub async fn register_all(
    c: &mut PgConnection,
    facility_id: Uuid,
    until: Date,
    by: Uuid,
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "INSERT INTO filing.folder (patient_id, facility_id, updated_by)
         SELECT p.id, p.facility_id, $3 FROM patient.patient p
         JOIN core.facility h ON h.id = p.facility_id
         WHERE p.facility_id = $1 AND (p.created_at AT TIME ZONE h.time_zone)::date <= $2
         ON CONFLICT (patient_id) DO NOTHING",
        facility_id,
        until,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

/// Takes folders off the active shelves, to `place` when one is given.
pub async fn retire(
    c: &mut PgConnection,
    facility_id: Uuid,
    patients: &[Uuid],
    place: Option<&str>,
    by: Uuid,
) -> sqlx::Result<u64> {
    let done = sqlx::query!(
        "UPDATE filing.folder SET status = 'inactive', place = coalesce($3, place),
                updated_at = now(), updated_by = $4
         WHERE facility_id = $1 AND patient_id = ANY($2) AND status = 'active'",
        facility_id,
        patients,
        place,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected())
}

// ----- the way of a folder for a visit ------------------------------------------

#[derive(Debug, Clone)]
pub struct VisitFolderRow {
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub unit: String,
    pub payer: String,
    pub registered_at: OffsetDateTime,
    pub is_inpatient: bool,
    pub folder_status: Option<String>,
    pub place: Option<String>,
    pub sent_at: Option<OffsetDateTime>,
    pub received_at: Option<OffsetDateTime>,
    pub to_ward_at: Option<OffsetDateTime>,
    pub returned_at: Option<OffsetDateTime>,
    pub last_move: Option<String>,
    pub last_at: Option<OffsetDateTime>,
    pub last_by: Option<String>,
    pub last_note: Option<String>,
    pub borrower: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct VisitFilter<'a> {
    pub id: Option<Uuid>,
    pub period: Option<(Date, Date)>,
    pub unit_id: Option<Uuid>,
    pub search: Option<&'a str>,
    /// waiting, out, returned or missing
    pub state: Option<&'a str>,
}

pub async fn visits(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: VisitFilter<'_>,
) -> sqlx::Result<Vec<VisitFolderRow>> {
    let like = f
        .search
        .map(|s| format!("%{}%", s.replace(['%', '_', '\\'], "")));
    sqlx::query_as!(
        VisitFolderRow,
        r#"SELECT v.id AS visit_id, v.patient_id, p.mrn, p.full_name, u.name AS unit, v.payer,
                  v.registered_at, (a.visit_id IS NOT NULL) AS "is_inpatient!",
                  f.status AS "folder_status?", f.place AS "place?",
                  m.sent_at, m.received_at, m.to_ward_at, m.returned_at,
                  l.kind AS "last_move?", l.moved_at AS "last_at?", l.by_name AS "last_by?",
                  l.note AS "last_note?", b.borrower AS "borrower?"
           FROM visit.visit v
           JOIN patient.patient p ON p.id = v.patient_id
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN inpatient.admission a ON a.visit_id = v.id
           LEFT JOIN filing.folder f ON f.patient_id = v.patient_id
           LEFT JOIN filing.loan b ON b.patient_id = v.patient_id AND b.returned_at IS NULL
           CROSS JOIN LATERAL (
               SELECT min(x.moved_at) FILTER (WHERE x.kind = 'sent') AS sent_at,
                      min(x.moved_at) FILTER (WHERE x.kind = 'received') AS received_at,
                      min(x.moved_at) FILTER (WHERE x.kind = 'to_ward') AS to_ward_at,
                      max(x.moved_at) FILTER (WHERE x.kind = 'returned') AS returned_at
               FROM filing.movement x WHERE x.visit_id = v.id AND x.undone_at IS NULL) m
           LEFT JOIN LATERAL (
               SELECT x.kind, x.moved_at, x.note, w.display_name AS by_name
               FROM filing.movement x JOIN iam.user_account w ON w.id = x.moved_by
               WHERE x.visit_id = v.id AND x.undone_at IS NULL
               ORDER BY x.moved_at DESC, x.id DESC LIMIT 1) l ON true
           WHERE v.facility_id = $1 AND v.status NOT IN ('cancelled', 'skipped')
             AND ($2::uuid IS NULL OR v.id = $2)
             AND ($3::date IS NULL OR v.visit_date BETWEEN $3 AND $4)
             AND ($5::uuid IS NULL OR v.unit_id = $5)
             AND ($6::text IS NULL OR p.full_name ILIKE $6 OR p.mrn ILIKE $6
                  OR replace(p.mrn, '-', '') ILIKE $6)
             AND CASE $7::text
                 WHEN 'waiting' THEN l.kind IS NULL
                 WHEN 'out' THEN l.kind IN ('sent', 'received', 'to_ward')
                 WHEN 'returned' THEN l.kind = 'returned'
                 WHEN 'missing' THEN l.kind = 'missing'
                 ELSE true END
           ORDER BY v.registered_at, v.id LIMIT 1000"#,
        facility_id,
        f.id,
        f.period.map(|p| p.0),
        f.period.map(|p| p.1),
        f.unit_id,
        like,
        f.state
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct UnitSummaryRow {
    pub unit: String,
    pub visits: i64,
    pub sent: i64,
    pub received: i64,
    pub to_ward: i64,
    pub returned: i64,
    pub missing: i64,
    pub out: i64,
    /// From registration until the folder left the record room.
    pub prepare_average: Option<f64>,
    pub prepare_median: Option<f64>,
    /// From leaving the record room until it was back.
    pub away_average: Option<f64>,
}

/// What happened to the folders of a period, by clinic; times in minutes.
pub async fn summary(
    c: &mut PgConnection,
    facility_id: Uuid,
    (from, to): (Date, Date),
) -> sqlx::Result<Vec<UnitSummaryRow>> {
    sqlx::query_as!(
        UnitSummaryRow,
        r#"WITH way AS (
               SELECT v.id, v.unit_id, v.registered_at,
                      min(x.moved_at) FILTER (WHERE x.kind = 'sent') AS sent_at,
                      max(x.moved_at) FILTER (WHERE x.kind = 'returned') AS returned_at,
                      bool_or(x.kind = 'received') AS received,
                      bool_or(x.kind = 'to_ward') AS to_ward,
                      (array_agg(x.kind ORDER BY x.moved_at DESC, x.id DESC))[1] AS last
               FROM visit.visit v
               LEFT JOIN filing.movement x ON x.visit_id = v.id AND x.undone_at IS NULL
               WHERE v.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3
                 AND v.status NOT IN ('cancelled', 'skipped')
               GROUP BY v.id)
           SELECT u.name AS unit, count(*) AS "visits!", count(w.sent_at) AS "sent!",
                  count(*) FILTER (WHERE w.received) AS "received!",
                  count(*) FILTER (WHERE w.to_ward) AS "to_ward!",
                  count(*) FILTER (WHERE w.last = 'returned') AS "returned!",
                  count(*) FILTER (WHERE w.last = 'missing') AS "missing!",
                  count(*) FILTER (WHERE w.last IN ('sent', 'received', 'to_ward')) AS "out!",
                  avg(extract(epoch FROM w.sent_at - w.registered_at) / 60)::float8 AS prepare_average,
                  percentile_cont(0.5) WITHIN GROUP (
                      ORDER BY extract(epoch FROM w.sent_at - w.registered_at)::float8 / 60)
                      AS prepare_median,
                  (avg(extract(epoch FROM w.returned_at - w.sent_at) / 60)
                      FILTER (WHERE w.last = 'returned'))::float8 AS away_average
           FROM way w JOIN core.unit u ON u.id = w.unit_id
           GROUP BY u.id, u.name ORDER BY u.name"#,
        facility_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn add_movement(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    kind: &str,
    (by, at, note): (Uuid, OffsetDateTime, Option<&str>),
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.movement (id, facility_id, visit_id, patient_id, kind, moved_at, moved_by, note)
         SELECT $1, v.facility_id, v.id, v.patient_id, $4, $5, $6, $7
         FROM visit.visit v WHERE v.facility_id = $2 AND v.id = $3",
        Uuid::now_v7(),
        facility_id,
        visit_id,
        kind,
        at,
        by,
        note
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Other visits of the patient for which the folder is still away.
pub async fn others_out(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar!(
        "SELECT t.visit_id FROM (
             SELECT DISTINCT ON (m.visit_id) m.visit_id, m.kind FROM filing.movement m
             WHERE m.facility_id = $1 AND m.patient_id = $2 AND m.undone_at IS NULL
             ORDER BY m.visit_id, m.moved_at DESC, m.id DESC) t
         WHERE t.visit_id <> $3 AND t.kind IN ('sent', 'received', 'to_ward')",
        facility_id,
        patient_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// Takes back the latest move of a visit, with the moves of other visits that
/// were written along with it.
pub async fn undo_movement(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    by: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "WITH last AS (
             SELECT patient_id, moved_at, moved_by, kind FROM filing.movement
             WHERE facility_id = $1 AND visit_id = $2 AND undone_at IS NULL
             ORDER BY moved_at DESC, id DESC LIMIT 1)
         UPDATE filing.movement m SET undone_at = now(), undone_by = $3 FROM last
         WHERE m.facility_id = $1 AND m.patient_id = last.patient_id
           AND m.moved_at = last.moved_at AND m.moved_by = last.moved_by AND m.undone_at IS NULL
         RETURNING m.kind",
        facility_id,
        visit_id,
        by
    )
    .fetch_all(c)
    .await
    .map(|mut kinds| kinds.pop())
}

// ----- loans --------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct LoanRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub borrower: String,
    pub unit_id: Option<Uuid>,
    pub unit: Option<String>,
    pub purpose: String,
    pub lent_at: OffsetDateTime,
    pub lent_by: String,
    pub due_on: Date,
    pub returned_at: Option<OffsetDateTime>,
    pub returned_by: Option<String>,
    pub return_note: Option<String>,
}

/// Loans that are open, or that began in a period.
pub async fn loans(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
    period: Option<(Date, Date)>,
) -> sqlx::Result<Vec<LoanRow>> {
    sqlx::query_as!(
        LoanRow,
        r#"SELECT l.id, l.patient_id, p.mrn, p.full_name, l.borrower, l.unit_id,
                  u.name AS "unit?", l.purpose, l.lent_at, a.display_name AS lent_by, l.due_on,
                  l.returned_at, b.display_name AS "returned_by?", l.return_note
           FROM filing.loan l
           JOIN patient.patient p ON p.id = l.patient_id
           JOIN core.facility h ON h.id = l.facility_id
           JOIN iam.user_account a ON a.id = l.lent_by
           LEFT JOIN iam.user_account b ON b.id = l.returned_by
           LEFT JOIN core.unit u ON u.id = l.unit_id
           WHERE l.facility_id = $1
             AND CASE WHEN $2::uuid IS NOT NULL THEN l.id = $2
                      WHEN $3::date IS NULL THEN l.returned_at IS NULL
                      ELSE (l.lent_at AT TIME ZONE h.time_zone)::date BETWEEN $3 AND $4 END
           ORDER BY (l.returned_at IS NOT NULL), l.due_on, l.lent_at LIMIT 1000"#,
        facility_id,
        id,
        period.map(|p| p.0),
        period.map(|p| p.1)
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct NewLoan<'a> {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub borrower: &'a str,
    pub unit_id: Option<Uuid>,
    pub purpose: &'a str,
    pub due_on: Date,
    pub by: Uuid,
}

pub async fn lend(c: &mut PgConnection, facility_id: Uuid, l: &NewLoan<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.loan (id, facility_id, patient_id, borrower, unit_id, purpose, due_on, lent_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        l.id,
        facility_id,
        l.patient_id,
        l.borrower,
        l.unit_id,
        l.purpose,
        l.due_on,
        l.by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn take_back(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    note: Option<&str>,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE filing.loan SET returned_at = now(), returned_by = $3, return_note = $4
         WHERE facility_id = $1 AND id = $2 AND returned_at IS NULL",
        facility_id,
        id,
        by,
        note
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- retention ------------------------------------------------------------------

pub async fn setting(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Option<(i16, i16)>> {
    let row = sqlx::query!(
        "SELECT active_years, keep_years FROM filing.setting WHERE facility_id = $1",
        facility_id
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.active_years, r.keep_years)))
}

pub async fn save_setting(
    c: &mut PgConnection,
    facility_id: Uuid,
    (active_years, keep_years): (i16, i16),
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.setting (facility_id, active_years, keep_years, updated_by)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (facility_id) DO UPDATE SET active_years = EXCLUDED.active_years,
             keep_years = EXCLUDED.keep_years, updated_at = now(), updated_by = EXCLUDED.updated_by",
        facility_id,
        active_years,
        keep_years,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Locks folders for the rest of the transaction, so that none is lent or
/// held while its destruction is written down.
pub async fn lock_folders(
    c: &mut PgConnection,
    facility_id: Uuid,
    patients: &[Uuid],
) -> sqlx::Result<()> {
    sqlx::query!(
        "SELECT patient_id FROM filing.folder WHERE facility_id = $1 AND patient_id = ANY($2)
         ORDER BY patient_id FOR UPDATE",
        facility_id,
        patients
    )
    .fetch_all(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DisposalRow {
    pub id: Uuid,
    pub number: String,
    pub destroyed_on: Date,
    pub method: String,
    pub team: String,
    pub kept: Option<String>,
    pub keep_years: i16,
    pub recorded_by: String,
    pub folders: i64,
}

pub async fn disposals(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<DisposalRow>> {
    sqlx::query_as!(
        DisposalRow,
        r#"SELECT d.id, d.number, d.destroyed_on, d.method, d.team, d.kept, d.keep_years,
                  u.display_name AS recorded_by,
                  (SELECT count(*) FROM filing.disposal_folder i
                   WHERE i.disposal_id = d.id) AS "folders!"
           FROM filing.disposal d JOIN iam.user_account u ON u.id = d.recorded_by
           WHERE d.facility_id = $1 AND ($2::uuid IS NULL OR d.id = $2)
           ORDER BY d.destroyed_on DESC, d.number DESC LIMIT 500"#,
        facility_id,
        id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DisposedRow {
    pub mrn: String,
    pub full_name: String,
    pub last_visit: Date,
    pub place: Option<String>,
}

pub async fn disposed(
    c: &mut PgConnection,
    facility_id: Uuid,
    disposal_id: Uuid,
) -> sqlx::Result<Vec<DisposedRow>> {
    sqlx::query_as!(
        DisposedRow,
        "SELECT p.mrn, p.full_name, i.last_visit, i.place
         FROM filing.disposal_folder i JOIN patient.patient p ON p.id = i.patient_id
         WHERE i.facility_id = $1 AND i.disposal_id = $2 ORDER BY p.mrn",
        facility_id,
        disposal_id
    )
    .fetch_all(c)
    .await
}

pub async fn add_disposal(
    c: &mut PgConnection,
    facility_id: Uuid,
    d: &DisposalRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.disposal (id, facility_id, number, destroyed_on, method, team, kept,
                keep_years, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        d.id,
        facility_id,
        d.number,
        d.destroyed_on,
        d.method,
        d.team,
        d.kept,
        d.keep_years,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Writes a folder into the minutes and marks it destroyed.
pub async fn dispose(
    c: &mut PgConnection,
    facility_id: Uuid,
    disposal_id: Uuid,
    folder: &FolderRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO filing.disposal_folder (disposal_id, patient_id, facility_id, last_visit, place)
         VALUES ($1, $2, $3, $4, $5)",
        disposal_id,
        folder.patient_id,
        facility_id,
        folder.last_visit,
        folder.place
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE filing.folder SET status = 'destroyed', place = NULL, updated_at = now(), updated_by = $3
         WHERE facility_id = $1 AND patient_id = $2",
        facility_id,
        folder.patient_id,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- is the record of a visit filled in? --------------------------------------------

#[derive(Debug, Clone)]
pub struct CompletenessRow {
    pub visit_id: Uuid,
    pub mrn: String,
    pub full_name: String,
    pub unit: String,
    pub doctor: Option<String>,
    pub payer: String,
    pub registered_at: OffsetDateTime,
    /// None outside the emergency department.
    pub triage: Option<bool>,
    pub note: bool,
    pub nursing: bool,
    pub medical: bool,
    pub diagnosis: bool,
    pub procedure: bool,
    /// None for who was not admitted.
    pub discharge_summary: Option<bool>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CompletenessFilter<'a> {
    pub unit_id: Option<Uuid>,
    pub payer: Option<&'a str>,
    pub incomplete: bool,
}

pub async fn completeness(
    c: &mut PgConnection,
    facility_id: Uuid,
    (from, to): (Date, Date),
    f: CompletenessFilter<'_>,
) -> sqlx::Result<Vec<CompletenessRow>> {
    sqlx::query_as!(
        CompletenessRow,
        r#"SELECT t.visit_id AS "visit_id!", t.mrn AS "mrn!", t.full_name AS "full_name!",
                  t.unit AS "unit!", t.doctor AS "doctor?", t.payer AS "payer!",
                  t.registered_at AS "registered_at!", t.triage AS "triage?", t.note AS "note!",
                  t.nursing AS "nursing!", t.medical AS "medical!", t.diagnosis AS "diagnosis!",
                  t.procedure AS "procedure!", t.discharge_summary AS "discharge_summary?"
           FROM (
               SELECT v.id AS visit_id, p.mrn, p.full_name, u.name AS unit, e.full_name AS doctor,
                      v.payer, v.registered_at,
                      CASE WHEN r.visit_id IS NOT NULL THEN r.triaged_at IS NOT NULL END AS triage,
                      EXISTS (SELECT 1 FROM emr.progress_note n
                              WHERE n.visit_id = v.id AND n.status = 'signed') AS note,
                      EXISTS (SELECT 1 FROM emr.form_record q WHERE q.visit_id = v.id
                              AND q.status = 'signed' AND q.category = 'assessment'
                              AND q.form_code LIKE 'nursing\_%') AS nursing,
                      EXISTS (SELECT 1 FROM emr.form_record q WHERE q.visit_id = v.id
                              AND q.status = 'signed' AND q.category = 'assessment'
                              AND q.form_code LIKE 'medical\_%') AS medical,
                      EXISTS (SELECT 1 FROM emr.diagnosis d
                              WHERE d.visit_id = v.id AND d.removed_at IS NULL) AS diagnosis,
                      EXISTS (SELECT 1 FROM emr.procedure o
                              WHERE o.visit_id = v.id AND o.removed_at IS NULL) AS procedure,
                      CASE WHEN a.visit_id IS NOT NULL
                           THEN a.hospital_course IS NOT NULL END AS discharge_summary
               FROM visit.visit v
               JOIN patient.patient p ON p.id = v.patient_id
               JOIN core.unit u ON u.id = v.unit_id
               LEFT JOIN core.employee e ON e.id = v.practitioner_id
               LEFT JOIN emergency.arrival r ON r.visit_id = v.id
               LEFT JOIN inpatient.admission a ON a.visit_id = v.id
               WHERE v.facility_id = $1 AND v.visit_date BETWEEN $2 AND $3
                 AND v.status NOT IN ('cancelled', 'skipped')
                 AND ($4::uuid IS NULL OR v.unit_id = $4)
                 AND ($5::text IS NULL OR v.payer = $5)) t
           WHERE NOT $6 OR NOT (t.note AND t.nursing AND t.diagnosis AND coalesce(t.triage, true)
                                AND coalesce(t.discharge_summary, true))
           ORDER BY t.registered_at, t.visit_id LIMIT 1000"#,
        facility_id,
        from,
        to,
        f.unit_id,
        f.payer,
        f.incomplete
    )
    .fetch_all(c)
    .await
}
