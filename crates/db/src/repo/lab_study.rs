// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anatomical pathology and microbiology: examinations, studies, reports
//! and the isolates behind the antibiogram.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ExamRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub kind: String,
    pub code: String,
    pub name: String,
    pub tariff_id: Option<Uuid>,
    pub is_active: bool,
}

pub async fn list_exams(
    c: &mut PgConnection,
    facility_id: Uuid,
    active_only: bool,
) -> sqlx::Result<Vec<ExamRow>> {
    sqlx::query_as!(
        ExamRow,
        "SELECT id, facility_id, kind, code, name, tariff_id, is_active
         FROM lab.study_exam WHERE facility_id = $1 AND (NOT $2 OR is_active)
         ORDER BY kind, name",
        facility_id,
        active_only
    )
    .fetch_all(c)
    .await
}

pub async fn insert_exam(c: &mut PgConnection, e: &ExamRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.study_exam (id, facility_id, kind, code, name, tariff_id, is_active)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        e.id,
        e.facility_id,
        e.kind,
        e.code,
        e.name,
        e.tariff_id,
        e.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn update_exam(c: &mut PgConnection, e: &ExamRow) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.study_exam SET name = $3, tariff_id = $4, is_active = $5
         WHERE facility_id = $1 AND id = $2",
        e.facility_id,
        e.id,
        e.name,
        e.tariff_id,
        e.is_active
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn next_number(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    year: i32,
) -> sqlx::Result<i32> {
    sqlx::query_scalar!(
        "INSERT INTO lab.study_counter (facility_id, kind, year, last_value) VALUES ($1, $2, $3, 1)
         ON CONFLICT (facility_id, kind, year)
         DO UPDATE SET last_value = lab.study_counter.last_value + 1
         RETURNING last_value",
        facility_id,
        kind,
        year
    )
    .fetch_one(c)
    .await
}

/// A study to add.
#[derive(Debug, Clone)]
pub struct NewStudy<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub number: &'a str,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub exam: &'a ExamRow,
    pub ordered_by: Uuid,
    pub priority: &'a str,
    pub clinical_note: Option<&'a str>,
    pub specimen: &'a str,
    pub site: Option<&'a str>,
    pub method: Option<&'a str>,
    pub preparation: Option<&'a str>,
}

pub async fn insert(c: &mut PgConnection, s: &NewStudy<'_>) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO lab.study (id, facility_id, kind, number, visit_id, patient_id, exam_id,
                exam_name, tariff_id, ordered_by, priority, clinical_note, specimen, site, method,
                preparation)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        s.id,
        s.facility_id,
        s.exam.kind,
        s.number,
        s.visit_id,
        s.patient_id,
        s.exam.id,
        s.exam.name,
        s.exam.tariff_id,
        s.ordered_by,
        s.priority,
        s.clinical_note,
        s.specimen,
        s.site,
        s.method,
        s.preparation
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct StudyRow {
    pub id: Uuid,
    pub kind: String,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: String,
    pub birth_date: Date,
    pub visit_date: Date,
    pub unit_name: String,
    pub exam_name: String,
    pub ordered_by: Uuid,
    pub ordered_by_name: String,
    pub ordered_at: OffsetDateTime,
    pub priority: String,
    pub clinical_note: Option<String>,
    pub specimen: String,
    pub site: Option<String>,
    pub method: Option<String>,
    pub preparation: Option<String>,
    pub status: String,
    pub received_at: Option<OffsetDateTime>,
    pub received_by_name: Option<String>,
    pub received_note: Option<String>,
    pub cancelled_reason: Option<String>,
}

/// Which studies to read. `open` keeps those not reported or cancelled,
/// however old: tissue and cultures take days.
#[derive(Debug, Clone, Copy, Default)]
pub struct StudyFilter<'a> {
    pub kind: Option<&'a str>,
    pub visit_id: Option<Uuid>,
    pub id: Option<Uuid>,
    pub open: bool,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Newest first.
pub async fn studies(
    c: &mut PgConnection,
    facility_id: Uuid,
    f: StudyFilter<'_>,
) -> sqlx::Result<Vec<StudyRow>> {
    sqlx::query_as!(
        StudyRow,
        "SELECT s.id, s.kind, s.number, s.visit_id, s.patient_id, p.mrn,
                p.full_name AS patient_name, p.sex, p.birth_date, v.visit_date,
                u.name AS unit_name, s.exam_name, s.ordered_by,
                a.display_name AS ordered_by_name, s.ordered_at, s.priority, s.clinical_note,
                s.specimen, s.site, s.method, s.preparation, s.status, s.received_at,
                r.display_name AS \"received_by_name?\", s.received_note, s.cancelled_reason
         FROM lab.study s
         JOIN visit.visit v ON v.id = s.visit_id
         JOIN patient.patient p ON p.id = s.patient_id
         JOIN core.unit u ON u.id = v.unit_id
         JOIN iam.user_account a ON a.id = s.ordered_by
         LEFT JOIN iam.user_account r ON r.id = s.received_by
         WHERE s.facility_id = $1
           AND ($2::text IS NULL OR s.kind = $2)
           AND ($3::uuid IS NULL OR s.visit_id = $3)
           AND ($4::uuid IS NULL OR s.id = $4)
           AND (NOT $5 OR s.status IN ('ordered', 'received'))
           AND ($6::date IS NULL OR s.ordered_at >= core.day_start($1, $6))
           AND ($7::date IS NULL OR s.ordered_at < core.day_start($1, $7::date + 1))
         ORDER BY s.ordered_at DESC, s.id DESC LIMIT 500",
        facility_id,
        f.kind,
        f.visit_id,
        f.id,
        f.open,
        f.from,
        f.to
    )
    .fetch_all(c)
    .await
}

pub async fn lock_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT status FROM lab.study WHERE facility_id = $1 AND id = $2 FOR UPDATE",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn set_received(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.study SET status = 'received', received_at = now(), received_by = $3,
                received_note = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        note
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_reported(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.study SET status = 'reported' WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_cancelled(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    user: Uuid,
    reason: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.study SET status = 'cancelled', cancelled_at = now(), cancelled_by = $3,
                cancelled_reason = $4
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        user,
        reason
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- reports --------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub id: Uuid,
    pub study_id: Uuid,
    pub findings: serde_json::Value,
    pub conclusion: Option<String>,
    pub suggestion: Option<String>,
    pub written_by_name: String,
    pub written_at: OffsetDateTime,
    pub released_by_name: Option<String>,
    pub released_at: Option<OffsetDateTime>,
    pub correction_reason: Option<String>,
}

/// The reports of these studies, newest first.
pub async fn reports_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    study_ids: &[Uuid],
) -> sqlx::Result<Vec<ReportRow>> {
    sqlx::query_as!(
        ReportRow,
        "SELECT r.id, r.study_id, r.findings, r.conclusion, r.suggestion,
                w.display_name AS written_by_name, r.written_at,
                v.display_name AS \"released_by_name?\", r.released_at, r.correction_reason
         FROM lab.study_report r
         JOIN iam.user_account w ON w.id = r.written_by
         LEFT JOIN iam.user_account v ON v.id = r.released_by
         WHERE r.facility_id = $1 AND r.study_id = ANY($2)
         ORDER BY r.written_at DESC, r.id DESC",
        facility_id,
        study_ids
    )
    .fetch_all(c)
    .await
}

/// The words of a report.
#[derive(Debug, Clone)]
pub struct ReportText<'a> {
    pub findings: &'a serde_json::Value,
    pub conclusion: Option<&'a str>,
    pub suggestion: Option<&'a str>,
    pub correction_reason: Option<&'a str>,
}

/// Writes the draft report of a study: the open one is replaced, else a new
/// one is added. Returns its id.
pub async fn save_draft(
    c: &mut PgConnection,
    facility_id: Uuid,
    study_id: Uuid,
    user: Uuid,
    t: &ReportText<'_>,
) -> sqlx::Result<Uuid> {
    let open = sqlx::query_scalar!(
        "UPDATE lab.study_report
         SET findings = $3, conclusion = $4, suggestion = $5, correction_reason = $6,
             written_by = $7, written_at = now()
         WHERE facility_id = $1 AND study_id = $2 AND released_at IS NULL
         RETURNING id",
        facility_id,
        study_id,
        t.findings,
        t.conclusion,
        t.suggestion,
        t.correction_reason,
        user
    )
    .fetch_optional(&mut *c)
    .await?;
    if let Some(id) = open {
        return Ok(id);
    }
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO lab.study_report (id, facility_id, study_id, findings, conclusion, suggestion,
                correction_reason, written_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        id,
        facility_id,
        study_id,
        t.findings,
        t.conclusion,
        t.suggestion,
        t.correction_reason,
        user
    )
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn release(
    c: &mut PgConnection,
    facility_id: Uuid,
    report_id: Uuid,
    user: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE lab.study_report SET released_at = now(), released_by = $3
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        report_id,
        user
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Keeps an isolate of a released report for the antibiogram.
pub async fn insert_isolate(
    c: &mut PgConnection,
    facility_id: Uuid,
    report_id: Uuid,
    organism: &str,
    antibiotics: &[String],
    results: &[String],
) -> sqlx::Result<()> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO lab.isolate (id, facility_id, study_id, report_id, patient_id, specimen, organism,
                released_at)
         SELECT $1, $2, s.id, r.id, s.patient_id, s.specimen, $4, r.released_at
         FROM lab.study_report r JOIN lab.study s ON s.id = r.study_id
         WHERE r.facility_id = $2 AND r.id = $3",
        id,
        facility_id,
        report_id,
        organism
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO lab.susceptibility (facility_id, isolate_id, antibiotic, result)
         SELECT $1, $2, a, r FROM unnest($3::text[], $4::text[]) AS x (a, r)",
        facility_id,
        id,
        antibiotics,
        results
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AntibiogramRow {
    pub organism: String,
    pub isolates: i64,
    pub antibiotic: Option<String>,
    pub tested: i64,
    pub susceptible: i64,
}

/// Susceptibility per organism over a period: the first isolate of each
/// organism per patient, from the reports in force (CLSI M39).
pub async fn antibiogram(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    specimen: Option<&str>,
) -> sqlx::Result<Vec<AntibiogramRow>> {
    sqlx::query_as!(
        AntibiogramRow,
        r#"WITH in_force AS (
               SELECT DISTINCT ON (study_id) id, study_id FROM lab.study_report
               WHERE facility_id = $1 AND released_at IS NOT NULL
               ORDER BY study_id, released_at DESC, id DESC
           ), first_isolate AS (
               SELECT DISTINCT ON (i.patient_id, lower(i.organism)) i.id, i.organism
               FROM lab.isolate i JOIN in_force f ON f.id = i.report_id
               WHERE i.facility_id = $1
                 AND i.released_at >= core.day_start($1, $2)
                 AND i.released_at < core.day_start($1, $3::date + 1)
                 AND ($4::text IS NULL OR i.specimen = $4)
               ORDER BY i.patient_id, lower(i.organism), i.released_at, i.id
           ), counted AS (
               SELECT min(organism) AS organism, lower(organism) AS key, count(*) AS isolates
               FROM first_isolate GROUP BY lower(organism)
           )
           SELECT c.organism AS "organism!", c.isolates AS "isolates!",
                  min(s.antibiotic) AS antibiotic, count(s.antibiotic) AS "tested!",
                  count(*) FILTER (WHERE s.result = 'susceptible') AS "susceptible!"
           FROM counted c
           JOIN first_isolate f ON lower(f.organism) = c.key
           LEFT JOIN lab.susceptibility s ON s.isolate_id = f.id
           GROUP BY c.organism, c.isolates, lower(s.antibiotic)
           ORDER BY c.isolates DESC, c.organism, 3"#,
        facility_id,
        from,
        to,
        specimen
    )
    .fetch_all(c)
    .await
}

/// Organisms and antibiotics reported before, to offer while typing.
pub async fn terms(
    c: &mut PgConnection,
    facility_id: Uuid,
) -> sqlx::Result<(Vec<String>, Vec<String>)> {
    let organisms = sqlx::query_scalar!(
        r#"SELECT DISTINCT organism AS "o!" FROM lab.isolate WHERE facility_id = $1 ORDER BY 1"#,
        facility_id
    )
    .fetch_all(&mut *c)
    .await?;
    let antibiotics = sqlx::query_scalar!(
        r#"SELECT DISTINCT antibiotic AS "a!" FROM lab.susceptibility WHERE facility_id = $1
           ORDER BY 1"#,
        facility_id
    )
    .fetch_all(c)
    .await?;
    Ok((organisms, antibiotics))
}

/// Studies with a tariff, not cancelled, for the cashier. The doctor is
/// whoever released the report, the responsible doctor until then.
pub async fn charges(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<super::billing::Charge>> {
    sqlx::query_as!(
        super::billing::Charge,
        r#"SELECT s.id AS source_id, t.name AS description, 1::numeric AS "quantity!",
                  t.amount AS unit_price, t.id AS "tariff_id?",
                  coalesce(
                      (SELECT iam.employee_of(r.facility_id, coalesce(r.released_by, r.written_by))
                       FROM lab.study_report r WHERE r.study_id = s.id
                       ORDER BY r.written_at DESC LIMIT 1),
                      (SELECT l.employee_id FROM core.service_lead l
                       WHERE l.facility_id = s.facility_id AND l.service = s.kind)
                  ) AS doctor_id,
                  iam.employee_of(s.facility_id, s.received_by) AS nurse_id,
                  NULL::uuid AS anaesthetist_id,
                  iam.employee_of(s.facility_id, s.ordered_by) AS referrer_id
           FROM lab.study s JOIN core.tariff t ON t.id = s.tariff_id
           WHERE s.facility_id = $1 AND s.visit_id = $2 AND s.status <> 'cancelled'
           ORDER BY s.ordered_at"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}
