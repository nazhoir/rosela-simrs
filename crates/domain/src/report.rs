// SPDX-License-Identifier: AGPL-3.0-or-later
//! Hospital reports: the inpatient census of each ward over a period with
//! the usual indicators (BOR, ALOS, TOI, BTO, GDR, NDR), and the age groups
//! of the morbidity reports.
//!
//! Patient days are counted at the midnight census: a patient counts for
//! each day they are still in the ward at its end. A stay that begins and
//! ends on the same day counts as one day for the ward the patient left
//! from. Length of stay is the discharge day minus the admission day, at
//! least one day.

use crate::code_enum;
use std::collections::BTreeMap;
use time::Date;

/// One bed stay, in the order of the admission's stays.
#[derive(Debug, Clone)]
pub struct Stay<K> {
    pub visit: K,
    pub ward: K,
    pub start: Date,
    pub end: Option<Date>,
}

#[derive(Debug, Clone)]
pub struct Admission<K> {
    pub visit: K,
    pub admitted: Date,
    pub discharged: Option<Date>,
    pub died: bool,
    /// Died 48 hours or more after admission.
    pub died_after_48h: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Census {
    pub beds: i64,
    pub patients_at_start: i64,
    pub admitted: i64,
    pub transferred_in: i64,
    pub transferred_out: i64,
    pub discharged_alive: i64,
    pub died_before_48h: i64,
    pub died_after_48h: i64,
    /// Sum of the lengths of stay of the patients discharged.
    pub length_of_stay_days: i64,
    pub patient_days: i64,
    pub patients_at_end: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Indicators {
    /// Bed occupancy rate, percent.
    pub bor: Option<f64>,
    /// Average length of stay, days.
    pub alos: Option<f64>,
    /// Turn over interval, days.
    pub toi: Option<f64>,
    /// Bed turn over, times.
    pub bto: Option<f64>,
    /// Gross death rate, per 1000 discharges.
    pub gdr: Option<f64>,
    /// Net death rate (48 hours or more), per 1000 discharges.
    pub ndr: Option<f64>,
}

impl Census {
    pub fn discharges(&self) -> i64 {
        self.discharged_alive + self.died_before_48h + self.died_after_48h
    }

    /// The indicators over a period of `days` days; `None` where the
    /// divisor is zero.
    pub fn indicators(&self, days: i64) -> Indicators {
        let ratio = |a: f64, b: f64| if b > 0.0 { Some(a / b) } else { None };
        let bed_days = (self.beds * days) as f64;
        let out = self.discharges() as f64;
        let deaths = (self.died_before_48h + self.died_after_48h) as f64;
        Indicators {
            bor: ratio(self.patient_days as f64 * 100.0, bed_days),
            alos: ratio(self.length_of_stay_days as f64, out),
            toi: ratio(bed_days - self.patient_days as f64, out),
            bto: ratio(out, self.beds as f64),
            gdr: ratio(deaths * 1000.0, out),
            ndr: ratio(self.died_after_48h as f64 * 1000.0, out),
        }
    }

    fn add(&mut self, o: &Census) {
        self.beds += o.beds;
        self.patients_at_start += o.patients_at_start;
        self.admitted += o.admitted;
        self.transferred_in += o.transferred_in;
        self.transferred_out += o.transferred_out;
        self.discharged_alive += o.discharged_alive;
        self.died_before_48h += o.died_before_48h;
        self.died_after_48h += o.died_after_48h;
        self.length_of_stay_days += o.length_of_stay_days;
        self.patient_days += o.patient_days;
        self.patients_at_end += o.patients_at_end;
    }
}

/// The census of every ward between `from` and `to`, both included.
/// `stays` are grouped by admission and ordered by start within it;
/// `beds` gives the beds in use per ward. Wards without beds or patients
/// still appear when they are in `beds`.
pub fn census<K: Ord + Clone>(
    stays: &[Stay<K>],
    admissions: &[Admission<K>],
    beds: &[(K, i64)],
    from: Date,
    to: Date,
) -> BTreeMap<K, Census> {
    let mut out: BTreeMap<K, Census> = beds
        .iter()
        .map(|(w, n)| {
            (
                w.clone(),
                Census {
                    beds: *n,
                    ..Census::default()
                },
            )
        })
        .collect();
    let within = |d: Date| d >= from && d <= to;
    let mut by_visit: BTreeMap<&K, Vec<&Stay<K>>> = BTreeMap::new();
    for s in stays {
        by_visit.entry(&s.visit).or_default().push(s);
    }
    for list in by_visit.values() {
        for (i, s) in list.iter().enumerate() {
            let c = out.entry(s.ward.clone()).or_default();
            let previous = i.checked_sub(1).map(|j| list[j]);
            let next = list.get(i + 1);
            let moved_in = previous.is_some_and(|p| p.ward != s.ward);
            let moves_out = next.is_some_and(|n| n.ward != s.ward);
            if s.start < from && s.end.is_none_or(|e| e >= from) {
                c.patients_at_start += 1;
            }
            if within(s.start) {
                if previous.is_none() {
                    c.admitted += 1;
                } else if moved_in {
                    c.transferred_in += 1;
                }
            }
            if let Some(e) = s.end
                && within(e)
                && moves_out
            {
                c.transferred_out += 1;
            }
            if s.start <= to && s.end.is_none_or(|e| e > to) {
                c.patients_at_end += 1;
            }
            // Midnight census.
            let first = s.start.max(from);
            let last = match s.end {
                Some(e) => e.min(to + time::Duration::days(1)),
                None => to + time::Duration::days(1),
            };
            if last > first {
                c.patient_days += (last - first).whole_days();
            }
        }
    }
    for a in admissions {
        let Some(day) = a.discharged else { continue };
        if !within(day) {
            continue;
        }
        let Some(last) = by_visit.get(&a.visit).and_then(|l| l.last()) else {
            continue;
        };
        let c = out.entry(last.ward.clone()).or_default();
        if a.died && a.died_after_48h {
            c.died_after_48h += 1;
        } else if a.died {
            c.died_before_48h += 1;
        } else {
            c.discharged_alive += 1;
        }
        c.length_of_stay_days += (day - a.admitted).whole_days().max(1);
        if day == a.admitted {
            c.patient_days += 1;
        }
    }
    out
}

/// The hospital as a whole: the sum of its wards, without the moves
/// between them.
pub fn total<'a>(wards: impl IntoIterator<Item = &'a Census>) -> Census {
    let mut t = Census::default();
    for w in wards {
        t.add(w);
    }
    t.transferred_in = 0;
    t.transferred_out = 0;
    t
}

code_enum! {
    /// The age groups of the morbidity reports.
    pub enum AgeGroup {
        #[serde(rename = "d0_6")]
        Days0To6 => "d0_6",
        #[serde(rename = "d7_28")]
        Days7To28 => "d7_28",
        #[serde(rename = "d29_1y")]
        Days29ToYear => "d29_1y",
        #[serde(rename = "y1_4")]
        Years1To4 => "y1_4",
        #[serde(rename = "y5_14")]
        Years5To14 => "y5_14",
        #[serde(rename = "y15_24")]
        Years15To24 => "y15_24",
        #[serde(rename = "y25_44")]
        Years25To44 => "y25_44",
        #[serde(rename = "y45_64")]
        Years45To64 => "y45_64",
        #[serde(rename = "y65")]
        Years65Up => "y65",
    }
}

/// The age group of someone born on `birth` on day `on`.
pub fn age_group(birth: Date, on: Date) -> AgeGroup {
    let days = (on - birth).whole_days();
    if days <= 6 {
        return AgeGroup::Days0To6;
    }
    if days <= 28 {
        return AgeGroup::Days7To28;
    }
    let mut years = on.year() - birth.year();
    if (on.month() as u8, on.day()) < (birth.month() as u8, birth.day()) {
        years -= 1;
    }
    match years {
        i32::MIN..=0 => AgeGroup::Days29ToYear,
        1..=4 => AgeGroup::Years1To4,
        5..=14 => AgeGroup::Years5To14,
        15..=24 => AgeGroup::Years15To24,
        25..=44 => AgeGroup::Years25To44,
        45..=64 => AgeGroup::Years45To64,
        _ => AgeGroup::Years65Up,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    fn stay(visit: u8, ward: u8, start: Date, end: Option<Date>) -> Stay<u8> {
        Stay {
            visit,
            ward,
            start,
            end,
        }
    }

    #[test]
    fn census_of_two_wards() {
        let from = date!(2026 - 12 - 01);
        let to = date!(2026 - 12 - 10);
        let stays = [
            // Admitted before the period to ward 1, moved to ward 2, discharged.
            stay(1, 1, date!(2026 - 11 - 28), Some(date!(2026 - 12 - 03))),
            stay(1, 2, date!(2026 - 12 - 03), Some(date!(2026 - 12 - 06))),
            // Admitted in the period, still there; a move within ward 1.
            stay(2, 1, date!(2026 - 12 - 08), Some(date!(2026 - 12 - 09))),
            stay(2, 1, date!(2026 - 12 - 09), None),
            // Moved within ward 1 before the period, still there.
            stay(4, 1, date!(2026 - 11 - 20), Some(date!(2026 - 11 - 25))),
            stay(4, 1, date!(2026 - 11 - 25), None),
            // Same-day stay that died.
            stay(3, 2, date!(2026 - 12 - 05), Some(date!(2026 - 12 - 05))),
        ];
        let admissions = [
            Admission {
                visit: 1,
                admitted: date!(2026 - 11 - 28),
                discharged: Some(date!(2026 - 12 - 06)),
                died: false,
                died_after_48h: false,
            },
            Admission {
                visit: 2,
                admitted: date!(2026 - 12 - 08),
                discharged: None,
                died: false,
                died_after_48h: false,
            },
            Admission {
                visit: 3,
                admitted: date!(2026 - 12 - 05),
                discharged: Some(date!(2026 - 12 - 05)),
                died: true,
                died_after_48h: false,
            },
        ];
        let c = census(&stays, &admissions, &[(1, 4), (2, 2), (9, 1)], from, to);
        let w1 = &c[&1];
        assert_eq!(w1.patients_at_start, 2);
        assert_eq!(w1.transferred_out, 1);
        assert_eq!(w1.admitted, 1);
        assert_eq!(w1.transferred_in, 0);
        assert_eq!(w1.patients_at_end, 2);
        // Dec 1 and 2 for the first patient, Dec 8, 9 and 10 for the second,
        // the whole period for the fourth.
        assert_eq!(w1.patient_days, 15);
        let w2 = &c[&2];
        assert_eq!(w2.transferred_in, 1);
        assert_eq!(w2.admitted, 1);
        assert_eq!(w2.discharged_alive, 1);
        assert_eq!(w2.died_before_48h, 1);
        assert_eq!(w2.length_of_stay_days, 8 + 1);
        assert_eq!(w2.patient_days, 3 + 1);
        assert_eq!(w2.patients_at_end, 0);
        assert_eq!(
            c[&9],
            Census {
                beds: 1,
                ..Census::default()
            }
        );
        for w in c.values() {
            assert_eq!(
                w.patients_at_start + w.admitted + w.transferred_in
                    - w.transferred_out
                    - w.discharges(),
                w.patients_at_end
            );
        }
        let t = total(c.values());
        assert_eq!(t.beds, 7);
        assert_eq!(t.transferred_in, 0);
        assert_eq!(t.discharges(), 2);
        let i = t.indicators(10);
        assert_eq!(i.bor, Some(19.0 * 100.0 / 70.0));
        assert_eq!(i.alos, Some(4.5));
        assert_eq!(i.toi, Some((70.0 - 19.0) / 2.0));
        assert_eq!(i.gdr, Some(500.0));
        assert_eq!(i.ndr, Some(0.0));
        assert_eq!(Census::default().indicators(10).bor, None);
    }

    #[test]
    fn age_group_codes_match_json() {
        for g in AgeGroup::ALL {
            let json = serde_json::to_value(g).unwrap_or_default();
            assert_eq!(json.as_str(), Some(g.as_str()));
        }
    }

    #[test]
    fn age_groups() {
        let on = date!(2026 - 12 - 24);
        assert_eq!(age_group(date!(2026 - 12 - 20), on), AgeGroup::Days0To6);
        assert_eq!(age_group(date!(2026 - 12 - 01), on), AgeGroup::Days7To28);
        assert_eq!(age_group(date!(2026 - 06 - 01), on), AgeGroup::Days29ToYear);
        assert_eq!(age_group(date!(2025 - 12 - 25), on), AgeGroup::Days29ToYear);
        assert_eq!(age_group(date!(2025 - 12 - 24), on), AgeGroup::Years1To4);
        assert_eq!(age_group(date!(1990 - 01 - 01), on), AgeGroup::Years25To44);
        assert_eq!(age_group(date!(1950 - 01 - 01), on), AgeGroup::Years65Up);
    }
}

code_enum! {
    /// Which patients a morbidity report covers.
    pub enum MorbidityCare {
        /// Inpatients discharged in the period, by primary diagnosis.
        Inpatient => "inpatient",
        /// New cases in outpatient and emergency visits.
        Outpatient => "outpatient",
    }
}
