// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reports that the user puts together from the records: any dataset by up
//! to eight properties and one across, with filters.

use super::audit_for;
use crate::dto::{
    PivotQuery, PivotReport, PivotRow, ReportDataset, ReportDimension, ReportMeasure,
};
use crate::{App, AppError, AppResult, RequestMeta};
use anyhow::Context;
use rosela_auth::authz::Principal;
use rosela_db::repo::pivot::{self as repo, Audience, Cell, Dataset, Measure, PERIODS, Request};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// Five years and a leap day, for reports per year.
const MAX_DAYS: i64 = 5 * 365 + 2;
const MAX_ROW_DIMENSIONS: usize = 8;
const MAX_MEASURES: usize = 8;
/// More groups than anyone reads.
const MAX_CELLS: i64 = 50_000;
fn may_count(p: &Principal, f: FacilityId, d: &Dataset) -> bool {
    match d.audience {
        Audience::Statistics => p.can(f, codes::REPORT_STATISTICS),
        Audience::Pharmacy => p.can(f, codes::REPORT_STATISTICS) || p.can(f, codes::STOCK_READ),
        Audience::Finance => p.can(f, codes::FINANCE_REPORT),
        Audience::Supplies => p.can(f, codes::SUPPLY_READ),
        Audience::Assets => p.can(f, codes::ASSET_READ),
        Audience::Blood => p.can(f, codes::BLOOD_MANAGE),
        Audience::Parking => p.can(f, codes::PARKING_MANAGE),
        Audience::Shop => p.can(f, codes::SHOP_READ),
        Audience::Library => p.can(f, codes::LIBRARY_MANAGE),
        Audience::EnvironmentLab => {
            p.can(f, codes::ENVLAB_MANAGE)
                || p.can(f, codes::ENVLAB_VALIDATE)
                || p.can(f, codes::FINANCE_REPORT)
        }
        Audience::Fees => p.can(f, codes::FEE_READ) || p.can(f, codes::FINANCE_REPORT),
        Audience::Payables => p.can(f, codes::PAYABLE_READ) || p.can(f, codes::FINANCE_REPORT),
        Audience::Receivables => {
            p.can(f, codes::RECEIVABLE_MANAGE) || p.can(f, codes::FINANCE_REPORT)
        }
    }
}

/// Names of patients are for who may read patients, and what happened to
/// them for who may read the medical record.
fn may_name(p: &Principal, f: FacilityId, d: &Dataset) -> bool {
    p.can(f, codes::PATIENT_READ) && (!d.clinical || p.can(f, codes::EMR_READ))
}

fn may_measure(p: &Principal, f: FacilityId, m: &Measure) -> bool {
    !m.cost || p.can(f, codes::FINANCE_REPORT)
}

/// What the user may count, and by what.
pub fn datasets(p: &Principal, facility: Uuid) -> AppResult<Vec<ReportDataset>> {
    let f = FacilityId(facility);
    let found: Vec<ReportDataset> = repo::DATASETS
        .iter()
        .filter(|d| may_count(p, f, d))
        .map(|d| ReportDataset {
            code: d.code.into(),
            dimensions: d
                .periods()
                .map(|code| ReportDimension {
                    code: code.into(),
                    labels: (code == "weekday").then(|| "weekday".into()),
                    values: Vec::new(),
                    personal: false,
                })
                .chain(
                    d.dimensions()
                        .filter(|x| !x.personal || may_name(p, f, d))
                        .map(|x| ReportDimension {
                            code: x.code.into(),
                            labels: x.labels.map(Into::into),
                            values: x.values.iter().map(|v| (*v).into()).collect(),
                            personal: x.personal,
                        }),
                )
                .collect(),
            measures: d
                .measures
                .iter()
                .filter(|m| may_measure(p, f, m))
                .map(|m| ReportMeasure {
                    code: m.code.into(),
                    unit: m.unit.as_str().into(),
                })
                .collect(),
        })
        .collect();
    if found.is_empty() {
        p.require(f, codes::REPORT_STATISTICS)?;
    }
    Ok(found)
}

/// How a value of a dimension sorts: by its own order when it has one,
/// what was not recorded last.
fn rank(d: &Dataset, code: &str, value: Option<&String>) -> (usize, String) {
    let Some(value) = value else {
        return (usize::MAX, String::new());
    };
    let place = d
        .dimension(code)
        .and_then(|x| x.values.iter().position(|v| v == value))
        .unwrap_or(0);
    (place, value.to_lowercase())
}

/// Rows follow time and ordered values; other rows go by size.
fn in_order(d: &Dataset, code: &str) -> bool {
    PERIODS.contains(&code) || d.dimension(code).is_some_and(|x| !x.values.is_empty())
}

pub async fn report(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    q: &PivotQuery,
) -> AppResult<PivotReport> {
    let f = FacilityId(facility);
    let d = repo::dataset(&q.dataset).ok_or(AppError::NotFound("pivot.dataset_not_found"))?;
    if !may_count(p, f, d) {
        let needed = match d.audience {
            Audience::Finance => codes::FINANCE_REPORT,
            Audience::Supplies => codes::SUPPLY_READ,
            Audience::Assets => codes::ASSET_READ,
            Audience::Blood => codes::BLOOD_MANAGE,
            Audience::Parking => codes::PARKING_MANAGE,
            Audience::Shop => codes::SHOP_READ,
            Audience::Library => codes::LIBRARY_MANAGE,
            Audience::EnvironmentLab => codes::ENVLAB_MANAGE,
            Audience::Receivables => codes::RECEIVABLE_MANAGE,
            Audience::Payables => codes::PAYABLE_READ,
            Audience::Fees => codes::FEE_READ,
            Audience::Statistics | Audience::Pharmacy => codes::REPORT_STATISTICS,
        };
        p.require(f, needed)?;
    }
    if q.from > q.to {
        return Err(AppError::invalid("from", "stats.range_reversed"));
    }
    if (q.to - q.from).whole_days() >= MAX_DAYS {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    let column = q.column.as_deref().filter(|c| !c.is_empty());
    let used: Vec<&str> = q.rows.iter().map(String::as_str).chain(column).collect();
    if q.rows.len() > MAX_ROW_DIMENSIONS || used.iter().collect::<BTreeSet<_>>().len() < used.len()
    {
        return Err(AppError::invalid("rows", "pivot.rows_invalid"));
    }
    let mut personal = false;
    for code in used
        .iter()
        .copied()
        .chain(q.filters.iter().map(|x| x.dimension.as_str()))
    {
        match d.dimension(code) {
            Some(x) if x.personal => {
                p.require(f, codes::PATIENT_READ)?;
                if d.clinical {
                    p.require(f, codes::EMR_READ)?;
                }
                personal = true;
            }
            Some(_) => {}
            None if d.periods().any(|x| x == code) => {}
            None => return Err(AppError::invalid("rows", "pivot.dimension_unknown")),
        }
    }
    let measures = q
        .measures
        .iter()
        .map(|code| {
            let m = d
                .measure(code)
                .ok_or(AppError::invalid("measures", "pivot.measure_unknown"))?;
            if m.cost {
                p.require(f, codes::FINANCE_REPORT)?;
            }
            Ok(m)
        })
        .collect::<AppResult<Vec<_>>>()?;
    if measures.is_empty()
        || measures.len() > MAX_MEASURES
        || (column.is_some() && measures.len() > 1)
    {
        return Err(AppError::invalid("measures", "pivot.measures_invalid"));
    }

    let filters: Vec<(String, Vec<Option<String>>)> = q
        .filters
        .iter()
        .map(|x| (x.dimension.clone(), x.values.clone()))
        .collect();
    let mut tx = app.facility_tx(facility).await?;
    let request = Request {
        dataset: d,
        from: q.from,
        to: q.to,
        rows: &q.rows,
        column,
        measures: &measures,
        filters: &filters,
        limit: MAX_CELLS + 1,
    };
    let cells = repo::count(&mut tx, facility, &request)
        .await?
        .ok_or(AppError::invalid("from", "pivot.too_slow"))?;
    if i64::try_from(cells.len()).unwrap_or(i64::MAX) > MAX_CELLS {
        return Err(AppError::invalid("rows", "pivot.too_many_rows"));
    }
    if personal {
        let mut a = audit_for(
            meta,
            p,
            facility,
            "report.patients.read",
            "report",
            facility,
        );
        a.reason = Some(format!("{} {} {}", d.code, q.from, q.to));
        rosela_db::repo::audit::append(&mut tx, &a).await?;
    }
    tx.commit().await?;
    lay_out(d, q, column, cells)
}

/// Puts the groups in rows and columns.
fn lay_out(
    d: &Dataset,
    q: &PivotQuery,
    column: Option<&str>,
    cells: Vec<Cell>,
) -> AppResult<PivotReport> {
    let mut columns: Vec<Option<String>> = Vec::new();
    if let Some(code) = column {
        let seen: BTreeSet<Option<String>> =
            cells.iter().filter_map(|x| x.column.clone()).collect();
        columns = seen.into_iter().collect();
        columns.sort_by_key(|v| rank(d, code, v.as_ref()));
    }
    let place: HashMap<Option<String>, usize> = columns
        .iter()
        .enumerate()
        .map(|(n, v)| (v.clone(), n))
        .collect();
    let width = if column.is_some() {
        columns.len()
    } else {
        q.measures.len()
    };
    let first = |x: &Cell| x.values.first().copied().flatten();
    let mut totals = vec![None; width];
    let mut total = None;
    let mut rows: HashMap<Vec<Option<String>>, PivotRow> = HashMap::new();
    for x in cells {
        // Without rows the database has no totals over them: its one group
        // is both.
        let labels = x.row.clone().filter(|r| !r.is_empty());
        let (values, sum) = match &labels {
            None => (&mut totals, &mut total),
            Some(labels) => {
                let r = rows.entry(labels.clone()).or_insert_with(|| PivotRow {
                    labels: labels.clone(),
                    values: vec![None; width],
                    total: None,
                });
                (&mut r.values, &mut r.total)
            }
        };
        match (&x.column, column) {
            (Some(value), Some(_)) => {
                let n = place.get(value).context("a column of the report")?;
                if let Some(v) = values.get_mut(*n) {
                    *v = first(&x);
                }
            }
            (_, Some(_)) => *sum = first(&x),
            (_, None) => {
                *sum = first(&x);
                values.clone_from(&x.values);
            }
        }
    }
    if column.is_none() {
        columns = q.measures.iter().cloned().map(Some).collect();
    }
    let mut rows: Vec<PivotRow> = rows.into_values().collect();
    let by_label = |a: &PivotRow, b: &PivotRow| {
        q.rows
            .iter()
            .zip(a.labels.iter().zip(&b.labels))
            .map(|(code, (x, y))| rank(d, code, x.as_ref()).cmp(&rank(d, code, y.as_ref())))
            .find(|o| *o != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    };
    // The leading rows group what follows, so only a single one is by size,
    // unless the largest are asked for.
    let ordered = q.top.is_none()
        && (q.rows.len() > 1 || q.rows.first().is_some_and(|code| in_order(d, code)));
    rows.sort_by(|a, b| {
        let size = b
            .total
            .unwrap_or(f64::MIN)
            .total_cmp(&a.total.unwrap_or(f64::MIN));
        if ordered {
            by_label(a, b)
        } else {
            size.then_with(|| by_label(a, b))
        }
    });
    let row_count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    if let Some(top) = q.top {
        rows.truncate(top.into());
    }
    Ok(PivotReport {
        columns,
        rows,
        totals,
        total,
        row_count,
    })
}
