// SPDX-License-Identifier: AGPL-3.0-or-later
//! The round list of the mobile app. A doctor sees the open visits whose
//! practitioner is their employee record; a nurse picks a unit and sees all
//! of its open visits. Visits from yesterday that are still open (an
//! emergency patient past midnight) are included.

use crate::dto::{RoundPatient, Rounds, RoundsQuery};
use crate::usecase::queue::vitals_dto;
use crate::usecase::visits::visit_dto;
use crate::{App, AppResult};
use rosela_auth::authz::Principal;
use rosela_db::repo::emr::{self, NoteSummaryRow, VitalSignRow};
use rosela_db::repo::{core, visit as repo};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::visit::VisitStatus;
use std::collections::HashMap;
use time::Duration;
use uuid::Uuid;

pub async fn list(app: &App, p: &Principal, facility: Uuid, q: &RoundsQuery) -> AppResult<Rounds> {
    let f = FacilityId(facility);
    p.require(f, codes::VISIT_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let me = emr::employee_of_user(&mut tx, facility, p.user_id.0).await?;
    let practitioner = match (q.unit_id, &me) {
        (Some(_), _) => None,
        (None, Some((id, _, _))) => Some(*id),
        (None, None) => {
            tx.commit().await?;
            return Ok(Rounds {
                practitioner_name: None,
                practitioner_kind: None,
                unit_id: None,
                patients: Vec::new(),
            });
        }
    };
    let (today, _) = core::facility_today(&mut tx, facility).await?;
    let mut visits = Vec::new();
    let mut vitals: HashMap<Uuid, VitalSignRow> = HashMap::new();
    let read_record = p.can(f, codes::EMR_READ);
    for day in [today - Duration::days(1), today] {
        visits.extend(
            repo::list_day(&mut tx, facility, day, q.unit_id, practitioner)
                .await?
                .into_iter()
                .filter(|v| VisitStatus::parse(&v.status).is_some_and(VisitStatus::is_open)),
        );
        if read_record {
            vitals.extend(
                emr::current_vitals_of_day(&mut tx, facility, day)
                    .await?
                    .into_iter()
                    .map(|v| (v.visit_id, v)),
            );
        }
    }
    let ids: Vec<Uuid> = visits.iter().map(|v| v.id).collect();
    let mut notes: HashMap<Uuid, NoteSummaryRow> = if read_record {
        emr::note_summaries(&mut tx, facility, &ids, p.user_id.0)
            .await?
            .into_iter()
            .map(|n| (n.visit_id, n))
            .collect()
    } else {
        HashMap::new()
    };
    tx.commit().await?;
    let patients = visits
        .into_iter()
        .map(|v| {
            let n = notes.remove(&v.id);
            RoundPatient {
                vitals: vitals.remove(&v.id).map(|x| vitals_dto(x, true)),
                notes_signed: n.as_ref().map_or(0, |n| n.signed),
                my_draft: n.as_ref().is_some_and(|n| n.my_draft),
                last_note_at: n.and_then(|n| n.last_signed_at),
                visit: visit_dto(v),
            }
        })
        .collect();
    let (name, kind) = me.map_or((None, None), |(_, n, k)| (Some(n), k));
    Ok(Rounds {
        practitioner_name: name,
        practitioner_kind: kind,
        unit_id: q.unit_id,
        patients,
    })
}
