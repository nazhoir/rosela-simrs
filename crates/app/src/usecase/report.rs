// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hospital reports computed from the records on request: the inpatient
//! census and indicators of each ward (as in RL 3.1), morbidity by ICD-10
//! code, age group and sex (RL 4a and 4b) and outpatient visits by new
//! and returning patients (RL 5).

use super::lookup;
use crate::dto::{
    BedCount, InpatientReport, MorbidityQuery, MorbidityReport, MorbidityRow, OutpatientReport,
    ReportQuery, UnitVisits, WardCensus,
};
use crate::state::Tx;
use crate::usecase::statistics::MAX_DAYS;
use crate::{App, AppError, AppResult};
use rosela_auth::authz::Principal;
use rosela_db::repo::report as repo;
use rosela_domain::ids::FacilityId;
use rosela_domain::inpatient::CareClass;
use rosela_domain::permission::codes;
use rosela_domain::report::{self as domain, AgeGroup, Census, MorbidityCare};
use std::collections::BTreeMap;
use time::Date;
use uuid::Uuid;

async fn period(
    tx: &mut Tx,
    facility: Uuid,
    from: Option<Date>,
    to: Option<Date>,
) -> AppResult<(Date, Date)> {
    let (from, to) = lookup::period(tx, facility, from, to, "stats.range_reversed").await?;
    if (to - from).whole_days() >= MAX_DAYS {
        return Err(AppError::invalid("from", "stats.range_too_long"));
    }
    Ok((from, to))
}

fn round(v: Option<f64>) -> Option<f64> {
    v.map(|x| (x * 100.0).round() / 100.0)
}

fn census_dto(unit_id: Option<Uuid>, unit_name: String, c: &Census, days: i64) -> WardCensus {
    let i = c.indicators(days);
    WardCensus {
        unit_id,
        unit_name,
        beds: c.beds,
        patients_at_start: c.patients_at_start,
        admitted: c.admitted,
        transferred_in: c.transferred_in,
        transferred_out: c.transferred_out,
        discharged_alive: c.discharged_alive,
        died_before_48h: c.died_before_48h,
        died_after_48h: c.died_after_48h,
        length_of_stay_days: c.length_of_stay_days,
        patient_days: c.patient_days,
        patients_at_end: c.patients_at_end,
        bor: round(i.bor),
        alos: round(i.alos),
        toi: round(i.toi),
        bto: round(i.bto),
        gdr: round(i.gdr),
        ndr: round(i.ndr),
    }
}

/// How many beds each ward has, by care class.
pub async fn beds(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<BedCount>> {
    p.require(FacilityId(facility), codes::REPORT_STATISTICS)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(repo::beds(&mut tx, facility)
        .await?
        .into_iter()
        .map(|b| BedCount {
            unit_id: b.unit_id,
            unit_name: b.unit_name,
            care_class: CareClass::parse(&b.care_class).unwrap_or(CareClass::Class3),
            beds: b.beds,
            occupied: b.occupied,
            out_of_use: b.out_of_use,
        })
        .collect())
}

pub async fn inpatient(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ReportQuery,
) -> AppResult<InpatientReport> {
    p.require(FacilityId(facility), codes::REPORT_STATISTICS)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q.from, q.to).await?;
    let wards = repo::wards(&mut tx, facility).await?;
    let stays: Vec<domain::Stay<Uuid>> = repo::stays(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .map(|s| domain::Stay {
            visit: s.visit_id,
            ward: s.unit_id,
            start: s.start_day,
            end: s.end_day,
        })
        .collect();
    let admissions: Vec<domain::Admission<Uuid>> = repo::admissions(&mut tx, facility, from, to)
        .await?
        .into_iter()
        .map(|a| domain::Admission {
            visit: a.visit_id,
            admitted: a.admitted_day,
            discharged: a.discharged_day,
            died: a.died,
            died_after_48h: a.died_after_48h,
        })
        .collect();
    tx.commit().await?;
    let beds: Vec<(Uuid, i64)> = wards.iter().map(|w| (w.unit_id, w.beds)).collect();
    let census = domain::census(&stays, &admissions, &beds, from, to);
    let days = (to - from).whole_days() + 1;
    let rows = wards
        .iter()
        .map(|w| {
            let c = census.get(&w.unit_id).cloned().unwrap_or_default();
            census_dto(Some(w.unit_id), w.name.clone(), &c, days)
        })
        .collect();
    let total = domain::total(census.values());
    Ok(InpatientReport {
        from,
        to,
        days,
        wards: rows,
        total: census_dto(None, String::new(), &total, days),
    })
}

pub async fn morbidity(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &MorbidityQuery,
) -> AppResult<MorbidityReport> {
    p.require(FacilityId(facility), codes::REPORT_STATISTICS)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q.from, q.to).await?;
    let cases = match q.care {
        MorbidityCare::Inpatient => repo::inpatient_diagnoses(&mut tx, facility, from, to).await?,
        MorbidityCare::Outpatient => {
            repo::outpatient_diagnoses(&mut tx, facility, from, to).await?
        }
    };
    tx.commit().await?;
    let groups = AgeGroup::ALL.to_vec();
    let mut rows: BTreeMap<String, MorbidityRow> = BTreeMap::new();
    for c in cases {
        let row = rows.entry(c.code.clone()).or_insert_with(|| MorbidityRow {
            code: c.code.clone(),
            display: c.display.clone(),
            by_age: vec![0; groups.len()],
            male: 0,
            female: 0,
            total: 0,
            died: 0,
        });
        let g = domain::age_group(c.birth_date, c.day);
        if let Some(i) = groups.iter().position(|x| *x == g) {
            row.by_age[i] += 1;
        }
        match c.sex.as_str() {
            "male" => row.male += 1,
            "female" => row.female += 1,
            _ => {}
        }
        row.total += 1;
        if c.died {
            row.died += 1;
        }
    }
    let mut rows: Vec<MorbidityRow> = rows.into_values().collect();
    rows.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.code.cmp(&b.code)));
    Ok(MorbidityReport {
        from,
        to,
        care: q.care,
        age_groups: groups,
        rows,
    })
}

pub async fn outpatient(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &ReportQuery,
) -> AppResult<OutpatientReport> {
    p.require(FacilityId(facility), codes::REPORT_STATISTICS)?;
    let mut tx = app.facility_tx(facility).await?;
    let (from, to) = period(&mut tx, facility, q.from, q.to).await?;
    let rows = repo::unit_visits(&mut tx, facility, from, to).await?;
    tx.commit().await?;
    let units: Vec<UnitVisits> = rows
        .into_iter()
        .map(|r| UnitVisits {
            unit_id: r.unit_id,
            unit_name: r.name,
            unit_kind: r.kind,
            new_patients: r.new_patients,
            returning: r.returning,
            total: r.new_patients + r.returning,
        })
        .collect();
    Ok(OutpatientReport {
        from,
        to,
        new_patients: units.iter().map(|u| u.new_patients).sum(),
        returning: units.iter().map(|u| u.returning).sum(),
        total: units.iter().map(|u| u.total).sum(),
        units,
    })
}
