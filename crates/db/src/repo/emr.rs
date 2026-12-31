// SPDX-License-Identifier: AGPL-3.0-or-later
//! Electronic medical record entries. Nothing is deleted; a correction is a
//! new entry and the old one points to it.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct VitalSignRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub systolic: Option<i16>,
    pub diastolic: Option<i16>,
    pub pulse: Option<i16>,
    pub respiratory_rate: Option<i16>,
    pub temperature: Option<Decimal>,
    pub oxygen_saturation: Option<i16>,
    pub weight: Option<Decimal>,
    pub height: Option<Decimal>,
    pub pain_score: Option<i16>,
    pub note: Option<String>,
    pub recorded_at: OffsetDateTime,
    pub recorded_by: Uuid,
    pub recorded_by_name: String,
}

/// Records vital signs; the visit's earlier entry, if any, is marked as
/// replaced by this one.
pub async fn insert_vitals(c: &mut PgConnection, v: &VitalSignRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.vital_sign (id, facility_id, visit_id, patient_id, systolic, diastolic,
                pulse, respiratory_rate, temperature, oxygen_saturation, weight, height,
                pain_score, note, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)",
        v.id,
        v.facility_id,
        v.visit_id,
        v.patient_id,
        v.systolic,
        v.diastolic,
        v.pulse,
        v.respiratory_rate,
        v.temperature,
        v.oxygen_saturation,
        v.weight,
        v.height,
        v.pain_score,
        v.note,
        v.recorded_by
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE emr.vital_sign SET replaced_by = $3
         WHERE facility_id = $1 AND visit_id = $2 AND id <> $3 AND replaced_by IS NULL",
        v.facility_id,
        v.visit_id,
        v.id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Reads `VitalSignRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_vital_sign {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            VitalSignRow,
            "SELECT s.id, s.facility_id, s.visit_id, s.patient_id, s.systolic, s.diastolic, s.pulse,
                s.respiratory_rate, s.temperature, s.oxygen_saturation, s.weight, s.height,
                s.pain_score, s.note, s.recorded_at, s.recorded_by,
                u.display_name AS recorded_by_name
         FROM emr.vital_sign s" + $rest,
            $($arg),+
        )
    };
}

/// Every entry of a visit, newest first (corrected ones included).
pub async fn vitals_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<VitalSignRow>> {
    select_vital_sign!(
        "
         JOIN iam.user_account u ON u.id = s.recorded_by
         WHERE s.facility_id = $1 AND s.visit_id = $2
         ORDER BY s.recorded_at DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

/// The current entry of every visit of a day.
pub async fn current_vitals_of_day(
    c: &mut PgConnection,
    facility_id: Uuid,
    day: Date,
) -> sqlx::Result<Vec<VitalSignRow>> {
    select_vital_sign!(
        "
         JOIN visit.visit v ON v.id = s.visit_id
         JOIN iam.user_account u ON u.id = s.recorded_by
         WHERE s.facility_id = $1 AND v.visit_date = $2 AND s.replaced_by IS NULL",
        facility_id,
        day
    )
    .fetch_all(c)
    .await
}

// ----- allergies ---------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AllergyRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub patient_id: Uuid,
    pub substance: String,
    pub reaction: Option<String>,
    pub severity: Option<String>,
    /// Medicine, food, environment or biologic.
    pub category: Option<String>,
    pub recorded_at: OffsetDateTime,
    pub recorded_by: Uuid,
}

pub async fn insert_allergy(c: &mut PgConnection, a: &AllergyRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.allergy (id, facility_id, patient_id, substance, reaction, severity,
                                  recorded_by, category)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        a.id,
        a.facility_id,
        a.patient_id,
        a.substance,
        a.reaction,
        a.severity,
        a.recorded_by,
        a.category
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_allergy(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.allergy SET removed_at = now(), removed_by = $3, removed_reason = $4
         WHERE facility_id = $1 AND id = $2 AND removed_at IS NULL",
        facility_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Allergies of a patient that are not removed.
pub async fn allergies_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
) -> sqlx::Result<Vec<AllergyRow>> {
    sqlx::query_as!(
        AllergyRow,
        "SELECT id, facility_id, patient_id, substance, reaction, severity, category, recorded_at,
                recorded_by
         FROM emr.allergy
         WHERE facility_id = $1 AND patient_id = $2 AND removed_at IS NULL
         ORDER BY recorded_at",
        facility_id,
        patient_id
    )
    .fetch_all(c)
    .await
}

// ----- progress notes (CPPT) ---------------------------------------------------

#[derive(Debug, Clone)]
pub struct NoteRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub author_id: Uuid,
    pub author_name: String,
    pub author_profession: Option<String>,
    pub subjective: Option<String>,
    pub objective: Option<String>,
    pub assessment: Option<String>,
    pub plan: Option<String>,
    pub prognosis: Option<String>,
    pub status: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub signed_at: Option<OffsetDateTime>,
    pub replaces: Option<Uuid>,
    pub replaced_by: Option<Uuid>,
    pub correction_reason: Option<String>,
}

pub async fn insert_note(c: &mut PgConnection, n: &NoteRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.progress_note (id, facility_id, visit_id, patient_id, author_id,
                author_name, author_profession, subjective, objective, assessment, plan, status,
                signed_at, replaces, correction_reason, prognosis)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        n.id,
        n.facility_id,
        n.visit_id,
        n.patient_id,
        n.author_id,
        n.author_name,
        n.author_profession,
        n.subjective,
        n.objective,
        n.assessment,
        n.plan,
        n.status,
        n.signed_at,
        n.replaces,
        n.correction_reason,
        n.prognosis
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Changes the text of the author's draft.
pub async fn update_draft(c: &mut PgConnection, n: &NoteRow) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.progress_note SET subjective = $3, objective = $4, assessment = $5, plan = $6,
                prognosis = $7, updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'draft'",
        n.facility_id,
        n.id,
        n.subjective,
        n.objective,
        n.assessment,
        n.plan,
        n.prognosis
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn sign_note(c: &mut PgConnection, facility_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.progress_note SET status = 'signed', signed_at = now(), updated_at = now()
         WHERE facility_id = $1 AND id = $2 AND status = 'draft'",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn mark_replaced(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    by: Uuid,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.progress_note SET replaced_by = $3
         WHERE facility_id = $1 AND id = $2 AND status = 'signed' AND replaced_by IS NULL",
        facility_id,
        id,
        by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Reads `NoteRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_note {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            NoteRow,
            "SELECT id, facility_id, visit_id, patient_id, author_id, author_name, author_profession,
                subjective, objective, assessment, plan, prognosis, status, created_at, updated_at, signed_at,
                replaces, replaced_by, correction_reason" + $rest,
            $($arg),+
        )
    };
}

pub async fn get_note(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<NoteRow>> {
    select_note!(
        "
         FROM emr.progress_note WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Notes of a visit, oldest first. Other authors' drafts are left out.
pub async fn notes_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    viewer: Uuid,
) -> sqlx::Result<Vec<NoteRow>> {
    select_note!(
        "
         FROM emr.progress_note
         WHERE facility_id = $1 AND visit_id = $2 AND (status = 'signed' OR author_id = $3)
         ORDER BY created_at",
        facility_id,
        visit_id,
        viewer
    )
    .fetch_all(c)
    .await
}

// ----- diagnoses and procedures ------------------------------------------------

#[derive(Debug, Clone)]
pub struct DiagnosisRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub code_version: String,
    pub code: String,
    pub display: String,
    pub kind: String,
    pub case_status: String,
    pub recorded_at: OffsetDateTime,
    pub recorded_by: Uuid,
    pub removed_at: Option<OffsetDateTime>,
    pub removed_reason: Option<String>,
}

pub async fn insert_diagnosis(c: &mut PgConnection, d: &DiagnosisRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.diagnosis (id, facility_id, visit_id, patient_id, code_version, code,
                display, kind, case_status, recorded_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        d.id,
        d.facility_id,
        d.visit_id,
        d.patient_id,
        d.code_version,
        d.code,
        d.display,
        d.kind,
        d.case_status,
        d.recorded_by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_diagnosis(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.diagnosis SET removed_at = now(), removed_by = $4, removed_reason = $5
         WHERE facility_id = $1 AND visit_id = $2 AND id = $3 AND removed_at IS NULL",
        facility_id,
        visit_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Diagnoses of a visit, removed ones included (they show as struck out).
pub async fn diagnoses_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<DiagnosisRow>> {
    sqlx::query_as!(
        DiagnosisRow,
        "SELECT id, facility_id, visit_id, patient_id, code_version, code, display, kind,
                case_status, recorded_at, recorded_by, removed_at, removed_reason
         FROM emr.diagnosis WHERE facility_id = $1 AND visit_id = $2
         ORDER BY (kind = 'primary') DESC, recorded_at",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ProcedureRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub code_version: String,
    pub code: String,
    pub display: String,
    pub tariff_id: Option<Uuid>,
    pub doctor_id: Option<Uuid>,
    pub nurse_id: Option<Uuid>,
    pub quantity: i32,
    pub note: Option<String>,
    pub recorded_at: OffsetDateTime,
    pub recorded_by: Uuid,
    pub removed_at: Option<OffsetDateTime>,
    pub removed_reason: Option<String>,
}

pub async fn insert_procedure(c: &mut PgConnection, p: &ProcedureRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.procedure (id, facility_id, visit_id, patient_id, code_version, code,
                display, tariff_id, quantity, note, recorded_by, doctor_id, nurse_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        p.id,
        p.facility_id,
        p.visit_id,
        p.patient_id,
        p.code_version,
        p.code,
        p.display,
        p.tariff_id,
        p.quantity,
        p.note,
        p.recorded_by,
        p.doctor_id,
        p.nurse_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn remove_procedure(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    id: Uuid,
    by: Uuid,
    reason: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.procedure SET removed_at = now(), removed_by = $4, removed_reason = $5
         WHERE facility_id = $1 AND visit_id = $2 AND id = $3 AND removed_at IS NULL",
        facility_id,
        visit_id,
        id,
        by,
        reason
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn procedures_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<ProcedureRow>> {
    sqlx::query_as!(
        ProcedureRow,
        "SELECT id, facility_id, visit_id, patient_id, code_version, code, display, tariff_id,
                doctor_id, nurse_id, quantity, note, recorded_at, recorded_by, removed_at, removed_reason
         FROM emr.procedure WHERE facility_id = $1 AND visit_id = $2
         ORDER BY recorded_at",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- prescriptions -----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PrescriptionRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub prescriber_id: Uuid,
    pub status: String,
    pub purpose: String,
    pub note: Option<String>,
    pub created_at: OffsetDateTime,
    pub submitted_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone)]
pub struct PrescriptionItemRow {
    pub id: Uuid,
    pub position: i16,
    pub drug_id: Uuid,
    pub drug_name: String,
    pub dose: String,
    pub frequency: String,
    pub route: String,
    pub quantity: Decimal,
    pub instructions: Option<String>,
    /// The compounded drug it goes into, and how much per unit of it.
    pub compound_id: Option<Uuid>,
    pub per_unit: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CompoundRow {
    pub id: Uuid,
    pub position: i16,
    pub name: String,
    pub method: String,
    pub quantity: Decimal,
    pub unit: String,
    pub dose: String,
    pub frequency: String,
    pub route: String,
    pub instructions: Option<String>,
}

/// Reads `PrescriptionRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_prescription {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            PrescriptionRow,
            "SELECT id, facility_id, visit_id, patient_id, prescriber_id, status, purpose, note, created_at,
                submitted_at
         FROM emr.prescription WHERE facility_id = $1 AND visit_id = $2" + $rest,
            $($arg),+
        )
    };
}

/// The latest prescription of a visit. An outpatient visit has one; an
/// inpatient visit has one after another over its stay.
pub async fn prescription_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<PrescriptionRow>> {
    select_prescription!(
        "
         ORDER BY created_at DESC, id DESC LIMIT 1",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

/// Every prescription of a visit, newest first.
pub async fn prescriptions_of_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<PrescriptionRow>> {
    select_prescription!(
        "
         ORDER BY created_at DESC, id DESC",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

pub async fn get_prescription(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PrescriptionRow>> {
    sqlx::query_as!(
        PrescriptionRow,
        "SELECT id, facility_id, visit_id, patient_id, prescriber_id, status, purpose, note, created_at,
                submitted_at
         FROM emr.prescription WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

pub async fn insert_prescription(c: &mut PgConnection, p: &PrescriptionRow) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO emr.prescription (id, facility_id, visit_id, patient_id, prescriber_id, note,
                purpose)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        p.id,
        p.facility_id,
        p.visit_id,
        p.patient_id,
        p.prescriber_id,
        p.note,
        p.purpose
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Changes the note and purpose of a draft.
pub async fn set_prescription_note(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    note: Option<&str>,
    purpose: &str,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE emr.prescription SET note = $3, purpose = $4 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        note,
        purpose
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Replaces the items of a draft: the current ones are set aside and the
/// new list is added.
pub async fn replace_items(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
    compounds: &[CompoundRow],
    items: &[PrescriptionItemRow],
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE emr.prescription_compound SET removed_at = now()
         WHERE facility_id = $1 AND prescription_id = $2 AND removed_at IS NULL",
        facility_id,
        prescription_id
    )
    .execute(&mut *c)
    .await?;
    for k in compounds {
        sqlx::query!(
            "INSERT INTO emr.prescription_compound (id, facility_id, prescription_id, position,
                    name, method, quantity, unit, dose, frequency, route, instructions)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
            k.id,
            facility_id,
            prescription_id,
            k.position,
            k.name,
            k.method,
            k.quantity,
            k.unit,
            k.dose,
            k.frequency,
            k.route,
            k.instructions
        )
        .execute(&mut *c)
        .await?;
    }
    sqlx::query!(
        "UPDATE emr.prescription_item SET removed_at = now()
         WHERE facility_id = $1 AND prescription_id = $2 AND removed_at IS NULL",
        facility_id,
        prescription_id
    )
    .execute(&mut *c)
    .await?;
    for i in items {
        sqlx::query!(
            "INSERT INTO emr.prescription_item (id, facility_id, prescription_id, position, drug_id,
                    drug_name, dose, frequency, route, quantity, instructions, compound_id, per_unit)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            i.id,
            facility_id,
            prescription_id,
            i.position,
            i.drug_id,
            i.drug_name,
            i.dose,
            i.frequency,
            i.route,
            i.quantity,
            i.instructions,
            i.compound_id,
            i.per_unit
        )
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

pub async fn items_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Vec<PrescriptionItemRow>> {
    sqlx::query_as!(
        PrescriptionItemRow,
        "SELECT id, position, drug_id, drug_name, dose, frequency, route, quantity, instructions,
                compound_id, per_unit
         FROM emr.prescription_item
         WHERE facility_id = $1 AND prescription_id = $2 AND removed_at IS NULL
         ORDER BY position",
        facility_id,
        prescription_id
    )
    .fetch_all(c)
    .await
}

/// The compounded drugs of a prescription.
pub async fn compounds_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    prescription_id: Uuid,
) -> sqlx::Result<Vec<CompoundRow>> {
    sqlx::query_as!(
        CompoundRow,
        "SELECT id, position, name, method, quantity, unit, dose, frequency, route, instructions
         FROM emr.prescription_compound
         WHERE facility_id = $1 AND prescription_id = $2 AND removed_at IS NULL
         ORDER BY position",
        facility_id,
        prescription_id
    )
    .fetch_all(c)
    .await
}

/// Moves a prescription from one status to the next.
pub async fn set_prescription_status(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    expected: &str,
    status: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE emr.prescription SET status = $4,
                submitted_at = CASE WHEN $4 = 'submitted' THEN now() ELSE submitted_at END
         WHERE facility_id = $1 AND id = $2 AND status = $3",
        facility_id,
        id,
        expected,
        status
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

// ----- history -----------------------------------------------------------------

/// Earlier finished visits of a patient with their primary diagnosis.
#[derive(Debug, Clone)]
pub struct HistoryRow {
    pub visit_id: Uuid,
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub primary_code: Option<String>,
    pub primary_display: Option<String>,
}

pub async fn history_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    except_visit: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<HistoryRow>> {
    sqlx::query_as!(
        HistoryRow,
        r#"SELECT v.id AS visit_id, v.visit_date, u.name AS unit_name,
                  e.full_name AS "practitioner_name?",
                  d.code AS "primary_code?", d.display AS "primary_display?"
           FROM visit.visit v
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           LEFT JOIN emr.diagnosis d ON d.visit_id = v.id AND d.kind = 'primary' AND d.removed_at IS NULL
           WHERE v.facility_id = $1 AND v.patient_id = $2 AND v.id <> $3 AND v.status = 'finished'
           ORDER BY v.visit_date DESC, v.registered_at DESC
           LIMIT $4"#,
        facility_id,
        patient_id,
        except_visit,
        limit
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct OverviewRow {
    pub visit_id: Uuid,
    pub visit_date: Date,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub inpatient: bool,
    pub diagnoses: Vec<String>,
    pub procedures: Vec<String>,
    pub drugs: Vec<String>,
}

/// The finished visits of a patient with their diagnoses, procedures and
/// what was prescribed.
pub async fn overview_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<OverviewRow>> {
    sqlx::query_as!(
        OverviewRow,
        r#"SELECT v.id AS visit_id, v.visit_date, u.name AS unit_name,
                  e.full_name AS "practitioner_name?", u.kind = 'inpatient' AS "inpatient!",
                  ARRAY(SELECT d.code || ' ' || d.display FROM emr.diagnosis d
                        WHERE d.visit_id = v.id AND d.removed_at IS NULL
                        ORDER BY d.kind <> 'primary', d.recorded_at) AS "diagnoses!",
                  ARRAY(SELECT x.display FROM emr.procedure x
                        WHERE x.visit_id = v.id AND x.removed_at IS NULL
                        ORDER BY x.recorded_at) AS "procedures!",
                  ARRAY(SELECT DISTINCT i.drug_name || ' ' || i.dose || ', ' || i.frequency
                        FROM emr.prescription_item i
                        JOIN emr.prescription rx ON rx.id = i.prescription_id
                        WHERE rx.visit_id = v.id AND rx.status NOT IN ('draft', 'cancelled')
                          AND i.removed_at IS NULL AND i.compound_id IS NULL
                        UNION
                        SELECT k.name || ' ' || k.dose || ', ' || k.frequency
                        FROM emr.prescription_compound k
                        JOIN emr.prescription rx ON rx.id = k.prescription_id
                        WHERE rx.visit_id = v.id AND k.removed_at IS NULL AND rx.status NOT IN ('draft', 'cancelled')
                        ORDER BY 1) AS "drugs!"
           FROM visit.visit v
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           WHERE v.facility_id = $1 AND v.patient_id = $2 AND v.status = 'finished'
           ORDER BY v.visit_date DESC, v.registered_at DESC
           LIMIT $3"#,
        facility_id,
        patient_id,
        limit
    )
    .fetch_all(c)
    .await
}

/// True when the visit has a primary diagnosis that is not removed.
pub async fn has_primary_diagnosis(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM emr.diagnosis
            WHERE facility_id = $1 AND visit_id = $2 AND kind = 'primary' AND removed_at IS NULL)
           AS "exists!""#,
        facility_id,
        visit_id
    )
    .fetch_one(c)
    .await
}

/// The display name of a user and the practitioner kind of the employee
/// linked to the account, if any.
pub async fn author_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<(String, Option<String>)> {
    let row = sqlx::query!(
        r#"SELECT u.display_name, e.practitioner_kind AS "practitioner_kind?"
           FROM iam.user_account u
           LEFT JOIN iam.user_employee ue ON ue.user_id = u.id AND ue.facility_id = $1
           LEFT JOIN core.employee e ON e.id = ue.employee_id
           WHERE u.id = $2"#,
        facility_id,
        user_id
    )
    .fetch_one(c)
    .await?;
    Ok((row.display_name, row.practitioner_kind))
}

// ----- ward rounds --------------------------------------------------------------

/// The employee the user is in this facility: id, name and practitioner kind.
pub async fn employee_of_user(
    c: &mut PgConnection,
    facility_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<(Uuid, String, Option<String>)>> {
    let row = sqlx::query!(
        "SELECT e.id, e.full_name, e.practitioner_kind
         FROM iam.user_employee ue
         JOIN core.employee e ON e.id = ue.employee_id
         WHERE ue.facility_id = $1 AND ue.user_id = $2 AND e.is_active",
        facility_id,
        user_id
    )
    .fetch_optional(c)
    .await?;
    Ok(row.map(|r| (r.id, r.full_name, r.practitioner_kind)))
}

#[derive(Debug, Clone)]
pub struct NoteSummaryRow {
    pub visit_id: Uuid,
    pub signed: i64,
    pub my_draft: bool,
    pub last_signed_at: Option<OffsetDateTime>,
}

/// For each visit: how many current signed notes it has, whether the user
/// has a draft, and when the last note was signed.
pub async fn note_summaries(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_ids: &[Uuid],
    user_id: Uuid,
) -> sqlx::Result<Vec<NoteSummaryRow>> {
    sqlx::query_as!(
        NoteSummaryRow,
        r#"SELECT visit_id AS "visit_id!",
                  count(*) FILTER (WHERE status = 'signed' AND replaced_by IS NULL) AS "signed!",
                  bool_or(status = 'draft' AND author_id = $3) AS "my_draft!",
                  max(signed_at) AS last_signed_at
           FROM emr.progress_note
           WHERE facility_id = $1 AND visit_id = ANY($2)
           GROUP BY visit_id"#,
        facility_id,
        visit_ids,
        user_id
    )
    .fetch_all(c)
    .await
}
