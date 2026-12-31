// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical records sent to BPJS with a claim, and SNOMED CT terms for the
//! codes of diagnoses and procedures.

use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RecordRow {
    pub sep_id: Uuid,
    pub sep_number: String,
    pub sep_date: Date,
    pub service: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub patient_name: String,
    pub mrn: String,
    /// The visit is over, so its record is complete.
    pub finished: bool,
    pub state: Option<String>,
    pub message: Option<String>,
    pub sent_at: Option<OffsetDateTime>,
    pub sent_by_name: Option<String>,
}

/// The visits with a guarantee letter, those of a period or one.
pub async fn records(
    c: &mut PgConnection,
    facility_id: Uuid,
    sep_id: Option<Uuid>,
    days: Option<(Date, Date)>,
) -> sqlx::Result<Vec<RecordRow>> {
    let (from, to) = days.unzip();
    sqlx::query_as!(
        RecordRow,
        r#"SELECT s.id AS sep_id, s.number AS sep_number, s.sep_date, s.service, s.visit_id,
                  v.patient_id, p.full_name AS patient_name, p.mrn,
                  (v.finished_at IS NOT NULL OR a.discharged_at IS NOT NULL) AS "finished!",
                  r.state AS "state?", r.message, r.sent_at AS "sent_at?",
                  u.display_name AS "sent_by_name?"
           FROM integration.bpjs_sep s
           JOIN visit.visit v ON v.id = s.visit_id
           JOIN patient.patient p ON p.id = v.patient_id
           LEFT JOIN inpatient.admission a ON a.visit_id = v.id
           LEFT JOIN integration.bpjs_record r ON r.sep_id = s.id
           LEFT JOIN iam.user_account u ON u.id = r.sent_by
           WHERE s.facility_id = $1 AND s.deleted_at IS NULL AND v.status <> 'cancelled'
             AND ($2::uuid IS NULL OR s.id = $2)
             AND ($3::date IS NULL OR s.sep_date BETWEEN $3 AND $4)
           ORDER BY s.sep_date DESC, s.number DESC
           LIMIT 1000"#,
        facility_id,
        sep_id,
        from,
        to
    )
    .fetch_all(c)
    .await
}

pub async fn save_state(
    c: &mut PgConnection,
    facility_id: Uuid,
    sep_id: Uuid,
    state: &str,
    message: Option<&str>,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.bpjs_record (sep_id, facility_id, state, message, sent_by)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (sep_id) DO UPDATE SET state = EXCLUDED.state, message = EXCLUDED.message,
             sent_at = now(), sent_by = EXCLUDED.sent_by",
        sep_id,
        facility_id,
        state,
        message,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct SnomedRow {
    pub code: String,
    pub display: String,
    pub used: i64,
    pub snomed_code: Option<String>,
    pub snomed_name: Option<String>,
}

/// The codes used in the last year, most used first, with their terms.
pub async fn codes_in_use(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    without_term: bool,
) -> sqlx::Result<Vec<SnomedRow>> {
    sqlx::query_as!(
        SnomedRow,
        r#"SELECT x.code AS "code!", min(x.display) AS "display!", count(*) AS "used!",
                  min(s.snomed_code) AS snomed_code, min(s.snomed_name) AS snomed_name
           FROM (
               SELECT code, display FROM emr.diagnosis
               WHERE facility_id = $1 AND $2 = 'diagnosis' AND removed_at IS NULL
                 AND recorded_at > now() - interval '1 year'
               UNION ALL
               SELECT code, display FROM emr.procedure
               WHERE facility_id = $1 AND $2 = 'procedure' AND removed_at IS NULL
                 AND recorded_at > now() - interval '1 year'
           ) x
           LEFT JOIN integration.snomed_code s
               ON s.facility_id = $1 AND s.kind = $2 AND s.code = x.code
           WHERE NOT $3 OR s.code IS NULL
           GROUP BY x.code ORDER BY count(*) DESC, x.code LIMIT 500"#,
        facility_id,
        kind,
        without_term
    )
    .fetch_all(c)
    .await
}

/// The term of each code that has one.
pub async fn terms(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
) -> sqlx::Result<Vec<(String, String, String)>> {
    let rows = sqlx::query!(
        "SELECT code, snomed_code, snomed_name FROM integration.snomed_code
         WHERE facility_id = $1 AND kind = $2",
        facility_id,
        kind
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.code, r.snomed_code, r.snomed_name))
        .collect())
}

/// Gives a code its term, or takes it away.
pub async fn set_term(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    code: &str,
    term: Option<(&str, &str)>,
    by: Uuid,
) -> sqlx::Result<()> {
    if let Some((snomed_code, name)) = term {
        sqlx::query!(
            "INSERT INTO integration.snomed_code
                 (facility_id, kind, code, snomed_code, snomed_name, updated_by)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (facility_id, kind, code) DO UPDATE SET
                 snomed_code = EXCLUDED.snomed_code, snomed_name = EXCLUDED.snomed_name,
                 updated_at = now(), updated_by = EXCLUDED.updated_by",
            facility_id,
            kind,
            code,
            snomed_code,
            name,
            by
        )
        .execute(c)
        .await?;
    } else {
        sqlx::query!(
            "DELETE FROM integration.snomed_code
             WHERE facility_id = $1 AND kind = $2 AND code = $3",
            facility_id,
            kind,
            code
        )
        .execute(c)
        .await?;
    }
    Ok(())
}
