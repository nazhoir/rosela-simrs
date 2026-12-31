// SPDX-License-Identifier: AGPL-3.0-or-later
//! PCare: codes of what is here, visits and group activities sent there.

use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

// ----- codes at a service -----------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CodeRow {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
    pub code_name: Option<String>,
}

/// What can have a code, by kind: active doctors, polyclinics and emergency
/// units, drugs or tariffs. Those without a code come first.
pub async fn codes(
    c: &mut PgConnection,
    facility_id: Uuid,
    service: &str,
    kind: &str,
    q: &str,
    limit: i64,
) -> sqlx::Result<Vec<CodeRow>> {
    sqlx::query_as!(
        CodeRow,
        r#"SELECT x.id AS "id!", x.name AS "name!", m.code AS "code?", m.name AS code_name
         FROM (
             SELECT 'doctor' AS kind, e.id, e.full_name AS name FROM core.employee e
             WHERE e.facility_id = $1 AND e.is_active
               AND e.practitioner_kind IN ('doctor', 'specialist', 'dentist')
             UNION ALL
             SELECT 'polyclinic', u.id, u.name FROM core.unit u
             WHERE u.facility_id = $1 AND u.is_active AND u.kind IN ('outpatient', 'emergency')
             UNION ALL
             SELECT 'drug', d.id, concat_ws(' ', d.name, d.strength) FROM pharmacy.drug d
             WHERE d.facility_id = $1 AND d.is_active
             UNION ALL
             SELECT 'procedure', t.id, t.name FROM core.tariff t
             WHERE t.facility_id = $1 AND t.is_active
         ) x
         LEFT JOIN integration.bpjs_code m ON m.facility_id = $1 AND m.service = $2
             AND m.kind = x.kind AND m.local_id = x.id
         WHERE x.kind = $3 AND ($4 = '' OR x.name ILIKE '%' || $4 || '%' OR m.code = $4)
         ORDER BY (m.code IS NOT NULL), x.name
         LIMIT $5"#,
        facility_id,
        service,
        kind,
        q,
        limit
    )
    .fetch_all(c)
    .await
}

/// Whether the id is one of the kind, in this facility.
pub async fn can_have_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    kind: &str,
    id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar!(
        r#"SELECT (CASE $2
             WHEN 'doctor' THEN EXISTS (SELECT 1 FROM core.employee
                                        WHERE facility_id = $1 AND id = $3)
             WHEN 'polyclinic' THEN EXISTS (SELECT 1 FROM core.unit
                                            WHERE facility_id = $1 AND id = $3)
             WHEN 'drug' THEN EXISTS (SELECT 1 FROM pharmacy.drug
                                      WHERE facility_id = $1 AND id = $3)
             ELSE EXISTS (SELECT 1 FROM core.tariff WHERE facility_id = $1 AND id = $3)
         END) AS "found!""#,
        facility_id,
        kind,
        id
    )
    .fetch_one(c)
    .await
}

pub async fn code_of(
    c: &mut PgConnection,
    facility_id: Uuid,
    service: &str,
    kind: &str,
    local_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar!(
        "SELECT code FROM integration.bpjs_code
         WHERE facility_id = $1 AND service = $2 AND kind = $3 AND local_id = $4",
        facility_id,
        service,
        kind,
        local_id
    )
    .fetch_optional(c)
    .await
}

/// Sets the code of something; without one the mapping goes.
pub async fn set_code(
    c: &mut PgConnection,
    facility_id: Uuid,
    service: &str,
    kind: &str,
    local_id: Uuid,
    code: Option<(&str, Option<&str>)>,
    by: Uuid,
) -> sqlx::Result<()> {
    let Some((code, name)) = code else {
        sqlx::query!(
            "DELETE FROM integration.bpjs_code
             WHERE facility_id = $1 AND service = $2 AND kind = $3 AND local_id = $4",
            facility_id,
            service,
            kind,
            local_id
        )
        .execute(c)
        .await?;
        return Ok(());
    };
    sqlx::query!(
        "INSERT INTO integration.bpjs_code (facility_id, service, kind, local_id, code, name,
                                            updated_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (facility_id, service, kind, local_id) DO UPDATE
         SET code = EXCLUDED.code, name = EXCLUDED.name, updated_at = now(),
             updated_by = EXCLUDED.updated_by",
        facility_id,
        service,
        kind,
        local_id,
        code,
        name,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

// ----- visits -------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PcareVisitRow {
    pub visit_id: Uuid,
    pub card_number: String,
    pub registered_on: Date,
    pub poli_code: String,
    pub care: String,
    pub sick: bool,
    pub complaint: Option<String>,
    pub waist_cm: Option<i16>,
    pub queue_number: String,
    pub visit_number: Option<String>,
    pub content: Option<Value>,
    pub sent_at: Option<OffsetDateTime>,
}

pub async fn visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Option<PcareVisitRow>> {
    sqlx::query_as!(
        PcareVisitRow,
        "SELECT visit_id, card_number, registered_on, poli_code, care, sick, complaint, waist_cm,
                queue_number, visit_number, content, sent_at
         FROM integration.pcare_visit WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .fetch_optional(c)
    .await
}

pub async fn insert_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    v: &PcareVisitRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.pcare_visit (visit_id, facility_id, card_number, registered_on,
             poli_code, care, sick, complaint, waist_cm, queue_number, registered_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        v.visit_id,
        facility_id,
        v.card_number,
        v.registered_on,
        v.poli_code,
        v.care,
        v.sick,
        v.complaint,
        v.waist_cm,
        v.queue_number,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_examination(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    number: &str,
    content: &Value,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE integration.pcare_visit
         SET visit_number = $3, content = $4, sent_at = now(), sent_by = $5
         WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id,
        number,
        content,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

/// Forgets the examination, with its medicines and procedures.
pub async fn clear_examination(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM integration.pcare_item WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .execute(&mut *c)
    .await?;
    sqlx::query!(
        "UPDATE integration.pcare_visit
         SET visit_number = NULL, content = NULL, sent_at = NULL, sent_by = NULL
         WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_visit(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM integration.pcare_visit WHERE facility_id = $1 AND visit_id = $2",
        facility_id,
        visit_id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct PcareItemRow {
    pub kind: String,
    pub source_id: Uuid,
    pub name: String,
    pub state: String,
    pub number: Option<String>,
    pub message: Option<String>,
}

pub async fn items(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<PcareItemRow>> {
    sqlx::query_as!(
        PcareItemRow,
        "SELECT kind, source_id, name, state, number, message
         FROM integration.pcare_item WHERE facility_id = $1 AND visit_id = $2
         ORDER BY kind, name",
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

pub async fn save_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    i: &PcareItemRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.pcare_item (visit_id, facility_id, kind, source_id, name, state,
                                             number, message)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (visit_id, kind, source_id) DO UPDATE
         SET name = EXCLUDED.name, state = EXCLUDED.state, number = EXCLUDED.number,
             message = EXCLUDED.message, updated_at = now()",
        visit_id,
        facility_id,
        i.kind,
        i.source_id,
        i.name,
        i.state,
        i.number,
        i.message
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_item(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    kind: &str,
    source_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM integration.pcare_item
         WHERE facility_id = $1 AND visit_id = $2 AND kind = $3 AND source_id = $4",
        facility_id,
        visit_id,
        kind,
        source_id
    )
    .execute(c)
    .await?;
    Ok(())
}

/// A medicine handed over, with its code at a service if it has one.
#[derive(Debug, Clone)]
pub struct HandedRow {
    pub id: Uuid,
    pub prescription_id: Uuid,
    pub drug_name: String,
    pub code: Option<String>,
    pub code_name: Option<String>,
    pub quantity: Decimal,
    pub prescribed: Decimal,
    pub dose: String,
    pub frequency: String,
    pub instructions: Option<String>,
    /// Which compounded medicine it is part of, counted from 1.
    pub compound: Option<i16>,
    pub compound_dose: Option<String>,
    pub compound_frequency: Option<String>,
}

pub async fn handed_over(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
    service: &str,
) -> sqlx::Result<Vec<HandedRow>> {
    sqlx::query_as!(
        HandedRow,
        r#"SELECT di.id, d.prescription_id, di.drug_name, m.code AS "code?", m.name AS code_name,
                di.quantity, pi.quantity AS prescribed, pi.dose, pi.frequency, pi.instructions,
                pc.position AS "compound?", pc.dose AS "compound_dose?",
                pc.frequency AS "compound_frequency?"
         FROM pharmacy.dispense d
         JOIN pharmacy.dispense_item di ON di.dispense_id = d.id
         JOIN emr.prescription_item pi ON pi.id = di.prescription_item_id
         LEFT JOIN emr.prescription_compound pc ON pc.id = pi.compound_id
         LEFT JOIN integration.bpjs_code m ON m.facility_id = $1 AND m.service = $3
             AND m.kind = 'drug' AND m.local_id = di.drug_id
         WHERE d.facility_id = $1 AND d.visit_id = $2 AND di.quantity > 0
         ORDER BY d.dispensed_at, pi.position"#,
        facility_id,
        visit_id,
        service
    )
    .fetch_all(c)
    .await
}

#[derive(Debug, Clone)]
pub struct DoneRow {
    pub id: Uuid,
    pub name: String,
    pub code: Option<String>,
    pub amount: Decimal,
    pub note: Option<String>,
}

/// Procedures done in a visit, with their PCare code by tariff.
pub async fn procedures_done(
    c: &mut PgConnection,
    facility_id: Uuid,
    visit_id: Uuid,
) -> sqlx::Result<Vec<DoneRow>> {
    sqlx::query_as!(
        DoneRow,
        r#"SELECT p.id, p.display AS name, m.code AS "code?",
                COALESCE(t.amount, 0) * p.quantity AS "amount!", p.note
         FROM emr.procedure p
         LEFT JOIN core.tariff t ON t.id = p.tariff_id
         LEFT JOIN integration.bpjs_code m ON m.facility_id = $1 AND m.service = 'pcare'
             AND m.kind = 'procedure' AND m.local_id = p.tariff_id
         WHERE p.facility_id = $1 AND p.visit_id = $2 AND p.removed_at IS NULL
         ORDER BY p.recorded_at"#,
        facility_id,
        visit_id
    )
    .fetch_all(c)
    .await
}

// ----- group activities ------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ActivityRow {
    pub id: Uuid,
    pub number: String,
    pub club_code: String,
    pub club_name: String,
    pub club_kind: String,
    pub kind: String,
    pub held_on: Date,
    pub topic: String,
    pub speaker: String,
    pub location: String,
    pub note: Option<String>,
    pub cost: Decimal,
}

pub async fn activities(
    c: &mut PgConnection,
    facility_id: Uuid,
    from: Date,
    to: Date,
    id: Option<Uuid>,
) -> sqlx::Result<Vec<ActivityRow>> {
    sqlx::query_as!(
        ActivityRow,
        "SELECT id, number, club_code, club_name, club_kind, kind, held_on, topic, speaker,
                location, note, cost
         FROM integration.pcare_activity
         WHERE facility_id = $1 AND CASE WHEN $4::uuid IS NULL THEN held_on BETWEEN $2 AND $3
                                         ELSE id = $4 END
         ORDER BY held_on DESC, created_at DESC",
        facility_id,
        from,
        to,
        id
    )
    .fetch_all(c)
    .await
}

pub async fn insert_activity(
    c: &mut PgConnection,
    facility_id: Uuid,
    a: &ActivityRow,
    by: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.pcare_activity (id, facility_id, number, club_code, club_name,
             club_kind, kind, held_on, topic, speaker, location, note, cost, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        a.id,
        facility_id,
        a.number,
        a.club_code,
        a.club_name,
        a.club_kind,
        a.kind,
        a.held_on,
        a.topic,
        a.speaker,
        a.location,
        a.note,
        a.cost,
        by
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_activity(
    c: &mut PgConnection,
    facility_id: Uuid,
    id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM integration.pcare_activity WHERE facility_id = $1 AND id = $2",
        facility_id,
        id
    )
    .execute(c)
    .await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ParticipantRow {
    pub activity_id: Uuid,
    pub card_number: String,
    pub full_name: String,
}

pub async fn participants(
    c: &mut PgConnection,
    facility_id: Uuid,
    activities: &[Uuid],
) -> sqlx::Result<Vec<ParticipantRow>> {
    sqlx::query_as!(
        ParticipantRow,
        "SELECT activity_id, card_number, full_name FROM integration.pcare_participant
         WHERE facility_id = $1 AND activity_id = ANY($2) ORDER BY added_at",
        facility_id,
        activities
    )
    .fetch_all(c)
    .await
}

pub async fn insert_participant(
    c: &mut PgConnection,
    facility_id: Uuid,
    x: &ParticipantRow,
) -> sqlx::Result<()> {
    sqlx::query!(
        "INSERT INTO integration.pcare_participant (activity_id, facility_id, card_number,
                                                    full_name)
         VALUES ($1, $2, $3, $4) ON CONFLICT (activity_id, card_number) DO NOTHING",
        x.activity_id,
        facility_id,
        x.card_number,
        x.full_name
    )
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_participant(
    c: &mut PgConnection,
    facility_id: Uuid,
    activity_id: Uuid,
    card_number: &str,
) -> sqlx::Result<bool> {
    let done = sqlx::query!(
        "DELETE FROM integration.pcare_participant
         WHERE facility_id = $1 AND activity_id = $2 AND card_number = $3",
        facility_id,
        activity_id,
        card_number
    )
    .execute(c)
    .await?;
    Ok(done.rows_affected() > 0)
}
