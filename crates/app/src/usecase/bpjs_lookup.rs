// SPDX-License-Identifier: AGPL-3.0-or-later
//! Questions people ask BPJS: references, referrals, claims, the queue.
//!
//! Every answer is made into one table, whatever its shape, because the
//! screen only shows it; nothing is stored. [`BpjsLookup`] says where a
//! question goes.

use super::{audit_for, bpjs, bpjs_service, jkn, validate};
use crate::dto::{BpjsLookupInfo, BpjsLookupQuery, BpjsTable};
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_domain::bpjs::{BpjsService, check_card};
use rosela_domain::bpjs_lookup::{BpjsLookup, LookupGateway, LookupParam};
use rosela_domain::ids::FacilityId;
use rosela_domain::pcare::pcare_day;
use rosela_domain::permission::codes;
use serde_json::Value;
use uuid::Uuid;

/// The questions there are and what each needs.
pub fn list(p: &Principal, facility: Uuid) -> AppResult<Vec<BpjsLookupInfo>> {
    p.require(FacilityId(facility), codes::BPJS_PARTICIPANT_READ)?;
    Ok(BpjsLookup::ALL
        .iter()
        .map(|l| {
            let r = l.route();
            BpjsLookupInfo {
                lookup: *l,
                group: r.group,
                params: r.params.to_vec(),
            }
        })
        .collect())
}

/// One segment of a path: letters, digits and a few marks as they are, the
/// rest percent-encoded. Dots alone would climb the path, so they do not go.
pub(crate) fn segment(value: &str) -> String {
    if value.trim().bytes().all(|b| b == b'.') {
        return "-".into();
    }
    let mut out = String::with_capacity(value.len());
    for b in value.trim().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn param(q: &BpjsLookupQuery, p: LookupParam, gateway: LookupGateway) -> AppResult<String> {
    let field = p.as_str();
    let text = |v: &Option<String>, max: usize| {
        validate::required(field, v.as_deref().unwrap_or_default(), max)
    };
    let day = |d: Option<time::Date>| {
        d.map(|d| match gateway {
            LookupGateway::Pcare => pcare_day(d),
            _ => d.to_string(),
        })
        .ok_or(AppError::invalid(field, "common.required"))
    };
    let one_of = |v: &Option<String>, allowed: &[&str]| {
        v.as_deref()
            .filter(|x| allowed.contains(x))
            .map(str::to_owned)
            .ok_or(AppError::invalid(field, "bpjs.choice_invalid"))
    };
    Ok(match p {
        LookupParam::Keyword => {
            let v = text(&q.keyword, 100)?;
            if v.chars().count() < 3 {
                return Err(AppError::invalid(field, "bpjs.keyword_short"));
            }
            segment(&v)
        }
        LookupParam::Number => segment(&text(&q.number, 50)?),
        LookupParam::Card => check_card(&text(&q.card, 20)?)?,
        LookupParam::Date => day(q.date)?,
        LookupParam::From => day(q.from)?,
        LookupParam::To => {
            if let (Some(from), Some(to)) = (q.from, q.to)
                && to < from
            {
                return Err(AppError::invalid(field, "stats.range_reversed"));
            }
            day(q.to)?
        }
        LookupParam::Month => match q.month {
            Some(m) if (1..=12).contains(&m) => m.to_string(),
            _ => return Err(AppError::invalid(field, "common.required")),
        },
        LookupParam::Year => match q.year {
            Some(y) if (2014..=2100).contains(&y) => y.to_string(),
            _ => return Err(AppError::invalid(field, "common.required")),
        },
        // 1 inpatient, 2 outpatient.
        LookupParam::Service => one_of(&q.service, &["1", "2"])?,
        // 1 being verified, 2 pending, 3 paid.
        LookupParam::ClaimStatus => one_of(&q.claim_status, &["1", "2", "3"])?,
        // 1 primary care, 2 hospital.
        LookupParam::Level => one_of(&q.level, &["1", "2"])?,
        LookupParam::Polyclinic => segment(&text(&q.polyclinic, 10)?),
        LookupParam::Area => segment(&text(&q.area, 10)?),
        LookupParam::Care => one_of(&q.care, &["10", "20", "50"])?,
        LookupParam::Inpatient => one_of(&q.inpatient, &["true", "false"])?,
        LookupParam::Allergy => one_of(&q.allergy, &["01", "02", "03"])?,
        LookupParam::Club => one_of(&q.club, &["01", "02"])?,
        LookupParam::DrugKind => one_of(&q.drug_kind, &["0", "1", "2", "3"])?,
        LookupParam::DrugClaimStatus => one_of(&q.drug_claim_status, &["0", "1"])?,
        LookupParam::Specialty => segment(&text(&q.specialty, 20)?),
        LookupParam::Subspecialty => segment(&text(&q.subspecialty, 20)?),
        LookupParam::FacilityType => segment(&text(&q.facility_type, 20)?),
        LookupParam::Special => segment(&text(&q.special, 20)?),
    })
}

pub async fn ask(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    lookup: BpjsLookup,
    q: &BpjsLookupQuery,
) -> AppResult<BpjsTable> {
    p.require(FacilityId(facility), codes::BPJS_PARTICIPANT_READ)?;
    let route = lookup.route();
    let mut path = route.path.to_owned();
    for x in route.params {
        path = path.replace(
            &format!("{{{}}}", x.as_str()),
            &param(q, *x, route.gateway)?,
        );
    }
    let mut facility_code = String::new();
    let client = match route.gateway {
        LookupGateway::Vclaim => bpjs::connect(app, facility).await?.client,
        LookupGateway::Antrean => jkn::connect(app, facility).await?,
        LookupGateway::Pcare => {
            bpjs_service::connect(app, facility, BpjsService::Pcare)
                .await?
                .0
        }
        LookupGateway::Pharmacy => {
            let (client, code) =
                bpjs_service::connect(app, facility, BpjsService::Pharmacy).await?;
            facility_code = code;
            client
        }
        LookupGateway::PrimaryQueue => {
            bpjs_service::connect(app, facility, BpjsService::PrimaryQueue)
                .await?
                .0
        }
    };
    let asked = match lookup {
        // The one question with a body.
        BpjsLookup::PharmacyPrescriptions => {
            let say = |x| param(q, x, route.gateway);
            let body = serde_json::json!({
                "kdppk": facility_code,
                "KdJnsObat": say(LookupParam::DrugKind)?,
                "JnsTgl": "TGLPELSJP",
                "TglMulai": format!("{} 00:00:00", say(LookupParam::From)?),
                "TglAkhir": format!("{} 23:59:59", say(LookupParam::To)?),
            });
            client.post(&path, &body).await
        }
        _ => client.get(&path).await,
    };
    let answer = match asked {
        Ok(v) => v,
        Err(e) if bpjs::not_found(&e) => Value::Null,
        Err(e) => return Err(bpjs::upstream(e)),
    };
    if route.patients {
        let mut tx = app.facility_tx(facility).await?;
        let mut r = audit_for(meta, p, facility, "bpjs.lookup", "facility", facility);
        r.details = serde_json::json!({ "lookup": lookup.as_str() });
        rosela_db::repo::audit::append(&mut tx, &r).await?;
        tx.commit().await?;
    }
    Ok(table(&answer))
}

/// The first list of an answer, however deep; an answer without one is a
/// table of one row.
fn list_in(v: &Value) -> Option<&Vec<Value>> {
    match v {
        Value::Array(a) => Some(a),
        Value::Object(o) => o.values().find_map(list_in),
        _ => None,
    }
}

fn flatten(prefix: &str, v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                let name = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix} {k}")
                };
                flatten(&name, x, out);
            }
        }
        Value::Array(a) => {
            let parts: Vec<String> = a
                .iter()
                .map(|x| {
                    let mut cells = Vec::new();
                    flatten("", x, &mut cells);
                    let words: Vec<String> = cells.into_iter().map(|(_, c)| c).collect();
                    words.join(" ")
                })
                .collect();
            out.push((prefix.to_owned(), parts.join(", ")));
        }
        Value::Null => out.push((prefix.to_owned(), String::new())),
        Value::String(s) => out.push((prefix.to_owned(), s.trim().to_owned())),
        other => out.push((prefix.to_owned(), other.to_string())),
    }
}

/// One table out of any answer, with a column for every field that some row
/// has a value for.
pub(crate) fn table(answer: &Value) -> BpjsTable {
    let single;
    let rows: &[Value] = match (list_in(answer), answer) {
        (Some(list), _) => list,
        (None, Value::Null) => &[],
        (None, other) => {
            single = [other.clone()];
            &single
        }
    };
    let flat: Vec<Vec<(String, String)>> = rows
        .iter()
        .map(|r| {
            let mut cells = Vec::new();
            flatten("", r, &mut cells);
            cells
        })
        .collect();
    let mut columns: Vec<String> = Vec::new();
    for (name, value) in flat.iter().flatten() {
        if !value.is_empty() && !columns.contains(name) {
            columns.push(name.clone());
        }
    }
    let rows = flat
        .into_iter()
        .map(|cells| {
            columns
                .iter()
                .map(|c| {
                    cells
                        .iter()
                        .find(|(name, _)| name == c)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    BpjsTable { columns, rows }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn any_answer_becomes_a_table() {
        let t = table(&json!({ "count": 2, "rujukan": [
            { "noKunjungan": "1", "poli": { "kode": "INT", "nama": "Dalam" }, "kosong": null },
            { "noKunjungan": "2", "obat": [{ "nama": "A" }, { "nama": "B" }] },
        ] }));
        assert_eq!(t.columns, ["noKunjungan", "poli kode", "poli nama", "obat"]);
        assert_eq!(t.rows[1], ["2", "", "", "A, B"]);
        let one = table(&json!({ "noSep": "0301", "kelas": 3 }));
        assert_eq!(one.rows.len(), 1);
        assert!(table(&Value::Null).rows.is_empty());
    }

    #[test]
    fn a_keyword_cannot_leave_its_segment() {
        assert_eq!(segment("../a b/c?d"), "..%2Fa%20b%2Fc%3Fd");
        assert_eq!(segment(" .. "), "-");
        assert_eq!(segment("I10.1"), "I10.1");
    }
}
