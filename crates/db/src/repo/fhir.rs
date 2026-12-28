// SPDX-License-Identifier: AGPL-3.0-or-later
//! The FHIR API for outside parties: its clients and tokens, and the
//! records it reads. Every read takes the facility, and runs in that
//! facility's transaction.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ClientRow {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub client_id: String,
    pub name: String,
    pub purpose: String,
    pub secret_digest: String,
    pub resource_types: Vec<String>,
    /// Whether Patient carries telephone and address.
    pub include_contact: bool,
    pub is_active: bool,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}

pub async fn clients(c: &mut PgConnection, facility_id: Uuid) -> sqlx::Result<Vec<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, facility_id, client_id, name, purpose, secret_digest, resource_types,
                include_contact, is_active, created_at, last_used_at
         FROM fhir.client WHERE facility_id = $1 ORDER BY name",
        facility_id
    )
    .fetch_all(c)
    .await
}

pub async fn client(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, facility_id, client_id, name, purpose, secret_digest, resource_types,
                include_contact, is_active, created_at, last_used_at
         FROM fhir.client WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// A client by its public id, in any facility (the token endpoint does not
/// know the facility yet).
pub async fn client_by_client_id(
    c: &mut PgConnection,
    client_id: &str,
) -> sqlx::Result<Option<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT id, facility_id, client_id, name, purpose, secret_digest, resource_types,
                include_contact, is_active, created_at, last_used_at
         FROM fhir.client WHERE client_id = $1",
        client_id
    )
    .fetch_optional(c)
    .await
}

pub struct NewClient<'a> {
    pub id: Uuid,
    pub facility_id: Uuid,
    pub client_id: &'a str,
    pub name: &'a str,
    pub purpose: &'a str,
    pub secret_digest: &'a str,
    pub resource_types: &'a [String],
    pub include_contact: bool,
    pub created_by: Uuid,
}

/// False when the client id is taken.
pub async fn insert_client(c: &mut PgConnection, n: &NewClient<'_>) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "INSERT INTO fhir.client (id, facility_id, client_id, name, purpose, secret_digest,
                resource_types, include_contact, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT (client_id) DO NOTHING",
        n.id,
        n.facility_id,
        n.client_id,
        n.name,
        n.purpose,
        n.secret_digest,
        n.resource_types,
        n.include_contact,
        n.created_by
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Changes a client; narrowing it or turning it off ends its tokens.
#[allow(clippy::too_many_arguments)]
pub async fn update_client(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    name: &str,
    purpose: &str,
    resource_types: &[String],
    include_contact: bool,
    is_active: bool,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE fhir.client SET name = $3, purpose = $4, resource_types = $5,
                include_contact = $6, is_active = $7
         WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        name,
        purpose,
        resource_types,
        include_contact,
        is_active
    )
    .execute(&mut *c)
    .await?;
    end_tokens(c, id).await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_secret(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
    digest: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "UPDATE fhir.client SET secret_digest = $3 WHERE facility_id = $1 AND id = $2",
        facility_id,
        id,
        digest
    )
    .execute(&mut *c)
    .await?;
    end_tokens(c, id).await?;
    Ok(done.rows_affected() == 1)
}

async fn end_tokens(c: &mut PgConnection, client: Uuid) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM fhir.token WHERE client_id = $1", client)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn insert_token(
    c: &mut PgConnection,
    digest: &str,
    facility_id: Uuid,
    client: Uuid,
    expires_at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM fhir.token WHERE client_id = $1 AND expires_at < now()",
        client
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "INSERT INTO fhir.token (token_digest, facility_id, client_id, expires_at)
         VALUES ($1, $2, $3, $4)",
        digest,
        facility_id,
        client,
        expires_at
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE fhir.client SET last_used_at = now() WHERE id = $1",
        client
    )
    .execute(c)
    .await?;
    Ok(())
}

/// The active client of a live token.
pub async fn token_client(c: &mut PgConnection, digest: &str) -> sqlx::Result<Option<ClientRow>> {
    sqlx::query_as!(
        ClientRow,
        "SELECT c.id, c.facility_id, c.client_id, c.name, c.purpose, c.secret_digest,
                c.resource_types, c.include_contact, c.is_active, c.created_at, c.last_used_at
         FROM fhir.token t JOIN fhir.client c ON c.id = t.client_id
         WHERE t.token_digest = $1 AND t.expires_at > now() AND c.is_active",
        digest
    )
    .fetch_optional(c)
    .await
}

#[derive(Debug, Clone)]
pub struct PatientRow {
    pub id: Uuid,
    pub mrn: String,
    pub nik: Option<String>,
    pub ihs_number: Option<String>,
    pub full_name: String,
    pub birth_date: Date,
    pub sex: String,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub district: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub marital_status: Option<String>,
    pub updated_at: OffsetDateTime,
}

pub async fn patient(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PatientRow>> {
    sqlx::query_as!(
        PatientRow,
        "SELECT id, mrn, nik, ihs_number, full_name, birth_date, sex, phone, address, district,
                regency, province, marital_status, updated_at
         FROM patient.patient WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .fetch_optional(c)
    .await
}

/// Reads `PatientRow`: the columns and tables every query of it shares, then the
/// rest of the query.
macro_rules! select_patient {
    ($rest:literal, $($arg:expr),+ $(,)?) => {
        sqlx::query_as!(
            PatientRow,
            "SELECT id, mrn, nik, ihs_number, full_name, birth_date, sex, phone, address, district,
                regency, province, marital_status, updated_at
         FROM patient.patient" + $rest,
            $($arg),+
        )
    };
}

/// Patients with this NIK, medical record number or SATUSEHAT number.
pub async fn patients_by_identifier(
    c: &mut PgConnection,
    facility_id: Uuid,
    nik: Option<&str>,
    mrn: Option<&str>,
    ihs: Option<&str>,
) -> sqlx::Result<Vec<PatientRow>> {
    select_patient!(
        "
         WHERE facility_id = $1
           AND ($2::text IS NULL OR nik = $2)
           AND ($3::text IS NULL OR mrn = $3)
           AND ($4::text IS NULL OR ihs_number = $4)
         ORDER BY mrn LIMIT 10",
        facility_id,
        nik,
        mrn,
        ihs
    )
    .fetch_all(c)
    .await
}

/// Patients born on that day whose name contains the given text.
pub async fn patients_by_name(
    c: &mut PgConnection,
    facility_id: Uuid,
    name: &str,
    birth_date: Date,
) -> sqlx::Result<Vec<PatientRow>> {
    select_patient!(
        "
         WHERE facility_id = $1 AND birth_date = $3
           AND full_name ILIKE '%' || replace(replace($2, '%', ''), '_', '') || '%'
         ORDER BY full_name LIMIT 20",
        facility_id,
        name,
        birth_date
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct EncounterRow {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub unit_kind: String,
    pub unit_name: String,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    pub status: String,
    pub payer: String,
    pub registered_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
    pub admitted_at: Option<OffsetDateTime>,
    pub discharged_at: Option<OffsetDateTime>,
    pub discharge_kind: Option<String>,
}

/// A patient's visits, or one visit, newest first. Cancelled visits are
/// left out.
pub async fn encounters(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    id: Option<Uuid>,
    from: Option<Date>,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<EncounterRow>> {
    sqlx::query_as!(
        EncounterRow,
        r#"SELECT v.id, v.patient_id, u.kind AS unit_kind, u.name AS unit_name,
                  v.practitioner_id, e.full_name AS "practitioner_name?", v.status, v.payer,
                  v.registered_at, v.finished_at, a.admitted_at AS "admitted_at?",
                  a.discharged_at AS "discharged_at?", a.discharge_kind AS "discharge_kind?"
           FROM visit.visit v
           JOIN core.unit u ON u.id = v.unit_id
           LEFT JOIN core.employee e ON e.id = v.practitioner_id
           LEFT JOIN inpatient.admission a ON a.visit_id = v.id
           WHERE v.facility_id = $1 AND v.status <> 'cancelled'
             AND ($2::uuid IS NULL OR v.patient_id = $2)
             AND ($3::uuid IS NULL OR v.id = $3)
             AND ($4::date IS NULL OR v.visit_date >= $4)
           ORDER BY v.registered_at DESC, v.id
           LIMIT $5 OFFSET $6"#,
        facility_id,
        patient_id,
        id,
        from,
        limit,
        offset
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ConditionRow {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub code: String,
    pub display: String,
    pub kind: String,
    pub recorded_at: OffsetDateTime,
}

pub async fn conditions(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<ConditionRow>> {
    sqlx::query_as!(
        ConditionRow,
        "SELECT d.id, d.visit_id, d.patient_id, d.code, d.display, d.kind, d.recorded_at
         FROM emr.diagnosis d JOIN visit.visit v ON v.id = d.visit_id
         WHERE d.facility_id = $1 AND d.removed_at IS NULL AND v.status <> 'cancelled'
           AND ($2::uuid IS NULL OR d.patient_id = $2)
           AND ($3::uuid IS NULL OR d.visit_id = $3)
           AND ($4::uuid IS NULL OR d.id = $4)
         ORDER BY d.recorded_at DESC, d.id
         LIMIT $5 OFFSET $6",
        facility_id,
        patient_id,
        visit_id,
        id,
        limit,
        offset
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct LabResultRow {
    /// The order item, which is the Observation's id.
    pub id: Uuid,
    pub order_id: Uuid,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub test_name: String,
    pub loinc_code: Option<String>,
    pub specimen: String,
    pub unit: Option<String>,
    pub reference_low: Option<Decimal>,
    pub reference_high: Option<Decimal>,
    pub reference_text: Option<String>,
    pub value_numeric: Option<Decimal>,
    pub value_text: Option<String>,
    pub flag: String,
    pub validated_at: OffsetDateTime,
}

/// The latest result of each test of validated laboratory orders.
pub async fn lab_results(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<LabResultRow>> {
    sqlx::query_as!(
        LabResultRow,
        r#"SELECT i.id, o.id AS order_id, o.visit_id, o.patient_id, i.test_name, i.loinc_code,
                  i.specimen, i.unit, i.reference_low, i.reference_high, i.reference_text,
                  r.value_numeric, r.value_text, r.flag, o.validated_at AS "validated_at!"
           FROM lab.order o
           JOIN lab.order_item i ON i.order_id = o.id
           JOIN LATERAL (
               SELECT value_numeric, value_text, flag FROM lab.result
               WHERE order_item_id = i.id ORDER BY entered_at DESC LIMIT 1
           ) r ON true
           WHERE o.facility_id = $1 AND o.status = 'validated'
             AND ($2::uuid IS NULL OR o.patient_id = $2)
             AND ($3::uuid IS NULL OR o.visit_id = $3)
             AND ($4::uuid IS NULL OR i.id = $4)
           ORDER BY o.validated_at DESC, o.id, i.position
           LIMIT $5 OFFSET $6"#,
        facility_id,
        patient_id,
        visit_id,
        id,
        limit,
        offset
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct ReportRow {
    pub id: Uuid,
    /// `laboratory` or `radiology`.
    pub kind: String,
    pub number: String,
    pub visit_id: Uuid,
    pub patient_id: Uuid,
    pub name: String,
    pub loinc_code: Option<String>,
    pub modality: Option<String>,
    pub issued_at: OffsetDateTime,
    pub conclusion: Option<String>,
    pub findings: Option<String>,
    pub study_instance_uid: Option<String>,
    /// The order items with a result, for laboratory reports.
    pub results: Vec<Uuid>,
}

/// Validated laboratory orders and reported radiology examinations.
#[allow(clippy::too_many_arguments)]
pub async fn reports(
    c: &mut PgConnection,
    facility_id: Uuid,
    patient_id: Option<Uuid>,
    visit_id: Option<Uuid>,
    id: Option<Uuid>,
    kind: Option<&str>,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<ReportRow>> {
    sqlx::query_as!(
        ReportRow,
        r#"SELECT id AS "id!", kind AS "kind!", number AS "number!", visit_id AS "visit_id!",
                  patient_id AS "patient_id!", name AS "name!", loinc_code, modality,
                  issued_at AS "issued_at!", conclusion, findings, study_instance_uid,
                  results AS "results!"
           FROM (
               SELECT o.id, 'laboratory' AS kind, o.number, o.visit_id, o.patient_id,
                      'Pemeriksaan laboratorium ' || o.number AS name, NULL::text AS loinc_code,
                      NULL::text AS modality, o.validated_at AS issued_at, o.conclusion,
                      NULL::text AS findings, NULL::text AS study_instance_uid,
                      ARRAY(SELECT i.id FROM lab.order_item i
                            WHERE i.order_id = o.id
                              AND EXISTS (SELECT FROM lab.result r WHERE r.order_item_id = i.id)
                            ORDER BY i.position) AS results
               FROM lab.order o
               WHERE o.facility_id = $1 AND o.status = 'validated'
               UNION ALL
               SELECT o.id, 'radiology', o.number, o.visit_id, o.patient_id, o.exam_name,
                      o.loinc_code, o.modality, r.reported_at, r.impression, r.findings,
                      o.study_instance_uid, ARRAY[]::uuid[]
               FROM radiology.order o
               JOIN LATERAL (
                   SELECT findings, impression, reported_at FROM radiology.report
                   WHERE order_id = o.id ORDER BY reported_at DESC LIMIT 1
               ) r ON true
               WHERE o.facility_id = $1 AND o.status = 'reported'
           ) x
           WHERE ($2::uuid IS NULL OR patient_id = $2)
             AND ($3::uuid IS NULL OR visit_id = $3)
             AND ($4::uuid IS NULL OR id = $4)
             AND ($5::text IS NULL OR kind = $5)
           ORDER BY issued_at DESC, id
           LIMIT $6 OFFSET $7"#,
        facility_id,
        patient_id,
        visit_id,
        id,
        kind,
        limit,
        offset
    )
    .fetch_all(c)
    .await
}
