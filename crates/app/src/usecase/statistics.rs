// SPDX-License-Identifier: AGPL-3.0-or-later
//! Basic statistics of a facility: visits, patients, diagnoses, the
//! emergency department, orders and receipts over a range of days,
//! computed from the records on request.

use crate::dto::{Count, DayCount, Statistics, StatisticsQuery};
use crate::{App, AppError, AppResult};
use rosela_auth::authz::Principal;
use rosela_db::repo::{core, stats};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use time::Duration;
use uuid::Uuid;

/// The longest range one request may cover.
pub const MAX_DAYS: i64 = 366;

fn counts(rows: Vec<stats::CountRow>) -> Vec<Count> {
    rows.into_iter()
        .map(|r| Count {
            key: r.key,
            label: r.label,
            count: r.count,
        })
        .collect()
}

pub async fn get(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &StatisticsQuery,
) -> AppResult<Statistics> {
    let f = FacilityId(facility);
    p.require(f, codes::REPORT_STATISTICS)?;
    let mut tx = app.facility_tx(facility).await?;
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let to = q.to.unwrap_or(today);
    let from = q.from.unwrap_or(to - Duration::days(29));
    if from > to {
        return Err(AppError::invalid("from", "stats.range_reversed"));
    }
    if (to - from).whole_days() >= MAX_DAYS {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    let days = stats::visits_by_day(&mut tx, facility, from, to).await?;
    let (patients, new_patients) = stats::patients(&mut tx, facility, from, to).await?;
    let per_unit = stats::visits_by_unit(&mut tx, facility, from, to).await?;
    let per_payer = stats::visits_by_payer(&mut tx, facility, from, to).await?;
    let top = stats::top_diagnoses(&mut tx, facility, from, to, 10).await?;
    let (triage, disposition) = stats::emergency(&mut tx, facility, from, to).await?;
    let services = stats::services(&mut tx, facility, from, to).await?;
    let receipts = if p.can(f, codes::INVOICE_READ) {
        Some(stats::receipts(&mut tx, facility, from, to).await?)
    } else {
        None
    };
    tx.commit().await?;
    Ok(Statistics {
        from,
        to,
        visits: days.iter().map(|d| d.visits).sum(),
        cancelled_visits: days.iter().map(|d| d.cancelled).sum(),
        patients,
        new_patients,
        per_day: days
            .into_iter()
            .map(|d| DayCount {
                day: d.day,
                visits: d.visits,
                cancelled: d.cancelled,
            })
            .collect(),
        per_unit: counts(per_unit),
        per_payer: counts(per_payer),
        top_diagnoses: counts(top),
        emergency_triage: counts(triage),
        emergency_disposition: counts(disposition),
        lab_orders: services.lab_orders,
        radiology_orders: services.radiology_orders,
        dispenses: services.dispenses,
        paid_invoices: receipts.map(|r| r.0),
        receipts: receipts.map(|r| r.1),
    })
}
