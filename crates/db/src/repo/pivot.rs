// SPDX-License-Identifier: AGPL-3.0-or-later
//! Counts of the records of a facility by any of their properties: visits
//! per unit and month, drugs per doctor, minutes until a result.
//!
//! Every piece of SQL here is a constant of this file. Requests only pick
//! pieces by name and give values, which are always bound.

use sqlx::{PgConnection, Postgres, QueryBuilder, Row};
use time::Date;
use uuid::Uuid;

/// A property to count by.
#[derive(Debug, Clone, Copy)]
pub struct Dimension {
    pub code: &'static str,
    /// Text, or null when it was not recorded.
    sql: &'static str,
    /// The values are codes with a translation under this key.
    pub labels: Option<&'static str>,
    /// The values in their order, when there are few.
    pub values: &'static [&'static str],
    /// Names a patient.
    pub personal: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Count,
    Quantity,
    Money,
    Minutes,
    Days,
    Percent,
}

impl Unit {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Quantity => "quantity",
            Self::Money => "money",
            Self::Minutes => "minutes",
            Self::Days => "days",
            Self::Percent => "percent",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Measure {
    pub code: &'static str,
    sql: &'static str,
    pub unit: Unit,
    /// Shows what the facility pays for its drugs.
    pub cost: bool,
}

/// Who may count a dataset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience {
    Statistics,
    Pharmacy,
    Finance,
    Supplies,
    Assets,
    Blood,
    Parking,
    Shop,
    Library,
    EnvironmentLab,
    Receivables,
    Payables,
    Fees,
}

#[derive(Debug, Clone, Copy)]
pub struct Dataset {
    pub code: &'static str,
    from: &'static str,
    /// The column with the facility of a record.
    facility: &'static str,
    /// The calendar day a record counts for.
    day: &'static str,
    /// Its time of day, where there is one.
    at: Option<&'static str>,
    only: &'static str,
    dimensions: &'static [&'static [Dimension]],
    pub measures: &'static [Measure],
    pub audience: Audience,
    /// Counting patients by name shows something about their health.
    pub clinical: bool,
}

/// Dimensions of time, which every dataset has.
pub const PERIODS: &[&str] = &["day", "month", "year", "weekday", "hour"];

const YES_NO: &[&str] = &["yes", "no"];

/// Kinds of goods the facility buys.
const DOMAINS: &[&str] = &["pharmacy", "general", "kitchen", "asset", "shop"];

/// Kinds of invoice line.
const LINES: &[&str] = &[
    "registration",
    "consultation",
    "procedure",
    "drug",
    "laboratory",
    "radiology",
    "room",
    "doctor_visit",
    "surgery",
    "extra",
    "discount",
];

/// Ways of paying an invoice.
const METHODS: &[&str] = &[
    "cash",
    "edc",
    "transfer",
    "virtual_account",
    "qris",
    "bpjs",
    "deposit",
    "receivable",
];

/// Free values.
const fn text(code: &'static str, sql: &'static str) -> Dimension {
    Dimension {
        code,
        sql,
        labels: None,
        values: &[],
        personal: false,
    }
}

/// Codes with a translation.
const fn coded(
    code: &'static str,
    sql: &'static str,
    labels: &'static str,
    values: &'static [&'static str],
) -> Dimension {
    Dimension {
        code,
        sql,
        labels: Some(labels),
        values,
        personal: false,
    }
}

const fn measure(code: &'static str, sql: &'static str, unit: Unit) -> Measure {
    Measure {
        code,
        sql,
        unit,
        cost: false,
    }
}

const fn cost(code: &'static str, sql: &'static str) -> Measure {
    Measure {
        code,
        sql,
        unit: Unit::Money,
        cost: true,
    }
}

/// Average, middle and slowest tenth of the minutes between two moments.
macro_rules! minutes {
    ($prefix:literal, $from:literal, $to:literal) => {
        [
            measure(
                concat!($prefix, "_average"),
                concat!("avg(extract(epoch FROM ", $to, " - ", $from, ") / 60)"),
                Unit::Minutes,
            ),
            measure(
                concat!($prefix, "_median"),
                concat!(
                    "percentile_cont(0.5) WITHIN GROUP (ORDER BY extract(epoch FROM ",
                    $to,
                    " - ",
                    $from,
                    ") / 60)"
                ),
                Unit::Minutes,
            ),
            measure(
                concat!($prefix, "_p90"),
                concat!(
                    "percentile_cont(0.9) WITHIN GROUP (ORDER BY extract(epoch FROM ",
                    $to,
                    " - ",
                    $from,
                    ") / 60)"
                ),
                Unit::Minutes,
            ),
        ]
    };
}

const PATIENTS: Measure = measure("patients", "count(DISTINCT v.patient_id)", Unit::Count);

// ----- shared dimensions ----------------------------------------------------------

/// Joins for a record with a visit `v`.
macro_rules! of_visit {
    ($from:literal) => {
        concat!(
            $from,
            " JOIN patient.patient p ON p.id = v.patient_id
              JOIN core.unit u ON u.id = v.unit_id
              JOIN core.facility f ON f.id = v.facility_id
              LEFT JOIN core.employee doc ON doc.id = v.practitioner_id
              LEFT JOIN inpatient.admission ad ON ad.visit_id = v.id"
        )
    };
}

/// Groups of the morbidity reports (RL 4).
const AGE_GROUPS: &[&str] = &[
    "d0_6", "d7_28", "d29_1y", "y1_4", "y5_14", "y15_24", "y25_44", "y45_64", "y65",
];

/// The disease a visit was for; only in datasets about care, never in those
/// about money.
const DISEASE: &[Dimension] = &[text(
    "primary_diagnosis",
    "(SELECT d.code || ' ' || d.display FROM emr.diagnosis d
      WHERE d.visit_id = v.id AND d.kind = 'primary' AND d.removed_at IS NULL LIMIT 1)",
)];

/// Left out of datasets about money, like the disease.
const DISABILITY: &[Dimension] = &[coded(
    "disability",
    "(SELECT CASE cardinality(d.disabilities) WHEN 0 THEN NULL
              WHEN 1 THEN d.disabilities[1] ELSE 'several' END
          FROM patient.detail d WHERE d.patient_id = p.id)",
    "disability",
    &[
        "physical",
        "vision",
        "hearing",
        "speech",
        "intellectual",
        "mental",
        "several",
    ],
)];

/// What a note says; whoever may not open records does not see it.
const fn words(code: &'static str, sql: &'static str) -> Dimension {
    Dimension {
        code,
        sql,
        labels: None,
        values: &[],
        personal: true,
    }
}

const PATIENT: &[Dimension] = &[
    coded("sex", "p.sex", "sex", &["male", "female", "unknown"]),
    coded(
        "age_group",
        "CASE WHEN v.visit_date - p.birth_date < 7 THEN 'd0_6'
              WHEN v.visit_date - p.birth_date < 29 THEN 'd7_28'
              WHEN age(v.visit_date, p.birth_date) < interval '1 year' THEN 'd29_1y'
              WHEN age(v.visit_date, p.birth_date) < interval '5 years' THEN 'y1_4'
              WHEN age(v.visit_date, p.birth_date) < interval '15 years' THEN 'y5_14'
              WHEN age(v.visit_date, p.birth_date) < interval '25 years' THEN 'y15_24'
              WHEN age(v.visit_date, p.birth_date) < interval '45 years' THEN 'y25_44'
              WHEN age(v.visit_date, p.birth_date) < interval '65 years' THEN 'y45_64'
              ELSE 'y65' END",
        "report.age",
        AGE_GROUPS,
    ),
    coded(
        "religion",
        "p.religion",
        "religion",
        &[
            "islam",
            "protestant",
            "catholic",
            "hindu",
            "buddhist",
            "confucian",
            "other",
        ],
    ),
    coded(
        "education",
        "p.education",
        "education",
        &[
            "none",
            "primary",
            "junior_high",
            "senior_high",
            "diploma",
            "bachelor",
            "master",
            "doctorate",
        ],
    ),
    coded(
        "marital_status",
        "p.marital_status",
        "marital",
        &["single", "married", "divorced", "widowed"],
    ),
    text("occupation", "nullif(initcap(trim(p.occupation)), '')"),
    text("province", "nullif(initcap(trim(p.province)), '')"),
    text("regency", "nullif(initcap(trim(p.regency)), '')"),
    text("district", "nullif(initcap(trim(p.district)), '')"),
    text("village", "nullif(initcap(trim(p.village)), '')"),
    coded(
        "has_nik",
        "CASE WHEN p.nik IS NULL THEN 'no' ELSE 'yes' END",
        "report.yes_no",
        YES_NO,
    ),
    text(
        "ethnicity",
        "(SELECT nullif(initcap(trim(d.ethnicity)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    text(
        "language",
        "(SELECT nullif(initcap(trim(d.language)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    text(
        "employer",
        "(SELECT nullif(initcap(trim(d.employer)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    coded(
        "force",
        "(SELECT d.force FROM patient.detail d WHERE d.patient_id = p.id)",
        "force",
        &["army", "navy", "air_force", "police"],
    ),
    coded(
        "force_status",
        "(SELECT d.force_status FROM patient.detail d WHERE d.patient_id = p.id)",
        "force.status",
        &["active", "retired", "civil_servant", "family"],
    ),
    text(
        "force_grade",
        "(SELECT nullif(initcap(trim(d.force_grade)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    text(
        "force_rank",
        "(SELECT nullif(initcap(trim(d.force_rank)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    text(
        "force_unit",
        "(SELECT nullif(initcap(trim(d.force_unit)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    text(
        "force_position",
        "(SELECT nullif(initcap(trim(d.force_position)), '') FROM patient.detail d WHERE d.patient_id = p.id)",
    ),
    Dimension {
        code: "patient",
        sql: "p.mrn || ' ' || p.full_name",
        labels: None,
        values: &[],
        personal: true,
    },
];

const VISIT: &[Dimension] = &[
    coded(
        "care",
        "CASE WHEN ad.visit_id IS NOT NULL THEN 'inpatient'
              WHEN u.kind = 'emergency' THEN 'emergency'
              WHEN u.kind IS NOT NULL THEN 'outpatient' END",
        "unit.kind",
        &["outpatient", "emergency", "inpatient"],
    ),
    text("unit", "u.name"),
    text("doctor", "doc.full_name"),
    coded("payer", "v.payer", "payer", &["self_pay", "bpjs"]),
];

// ----- diseases -------------------------------------------------------------------

/// Chapters of ICD-10 by their range of codes.
const CHAPTER: &str = "CASE
    WHEN d.code < 'C' THEN 'A00-B99' WHEN d.code < 'D50' THEN 'C00-D48'
    WHEN d.code < 'E' THEN 'D50-D89' WHEN d.code < 'F' THEN 'E00-E90'
    WHEN d.code < 'G' THEN 'F00-F99' WHEN d.code < 'H' THEN 'G00-G99'
    WHEN d.code < 'H60' THEN 'H00-H59' WHEN d.code < 'I' THEN 'H60-H95'
    WHEN d.code < 'J' THEN 'I00-I99' WHEN d.code < 'K' THEN 'J00-J99'
    WHEN d.code < 'L' THEN 'K00-K93' WHEN d.code < 'M' THEN 'L00-L99'
    WHEN d.code < 'N' THEN 'M00-M99' WHEN d.code < 'O' THEN 'N00-N99'
    WHEN d.code < 'P' THEN 'O00-O99' WHEN d.code < 'Q' THEN 'P00-P96'
    WHEN d.code < 'R' THEN 'Q00-Q99' WHEN d.code < 'S' THEN 'R00-R99'
    WHEN d.code < 'U' THEN 'S00-T98' WHEN d.code < 'V' THEN 'U00-U99'
    WHEN d.code < 'Z' THEN 'V01-Y98' ELSE 'Z00-Z99' END";
const CHAPTERS: &[&str] = &[
    "A00-B99", "C00-D48", "D50-D89", "E00-E90", "F00-F99", "G00-G99", "H00-H59", "H60-H95",
    "I00-I99", "J00-J99", "K00-K93", "L00-L99", "M00-M99", "N00-N99", "O00-O99", "P00-P96",
    "Q00-Q99", "R00-R99", "S00-T98", "U00-U99", "V01-Y98", "Z00-Z99",
];

/// Communicable, noncommunicable and injury after the cause groups of the
/// WHO Global Health Estimates (WHO methods and data sources for
/// country-level causes of death 2000-2021, annex table A).
const DISEASE_KIND: &str = "CASE
    WHEN d.code < 'C' OR d.code BETWEEN 'G00' AND 'G04.99' OR d.code LIKE 'G14%'
      OR d.code BETWEEN 'H65' AND 'H66.99' OR d.code BETWEEN 'J00' AND 'J22.99'
      OR d.code BETWEEN 'N70' AND 'N73.99' OR d.code LIKE 'P23%'
      OR d.code LIKE 'P37.3%' OR d.code LIKE 'P37.4%' OR d.code LIKE 'U04%'
      OR d.code LIKE 'U07%' OR d.code LIKE 'U09%' OR d.code LIKE 'U10%' THEN 'communicable'
    WHEN d.code BETWEEN 'O00' AND 'P96.99' THEN 'maternal_perinatal'
    WHEN d.code BETWEEN 'D50' AND 'D53.99' OR d.code LIKE 'D64.9%'
      OR d.code BETWEEN 'E00' AND 'E02.99' OR d.code BETWEEN 'E40' AND 'E46.99'
      OR d.code BETWEEN 'E50' AND 'E64.99' THEN 'nutritional'
    WHEN d.code BETWEEN 'S' AND 'T98.99' OR d.code BETWEEN 'V' AND 'Y98.99' THEN 'injury'
    WHEN d.code BETWEEN 'R' AND 'R99.99' OR d.code >= 'U' THEN 'other'
    ELSE 'noncommunicable' END";

/// Diseases that are watched or reported, by ICD-10 code. A diagnosis is a
/// signal here, not yet a confirmed case.
const WATCHED: &str = "CASE
    WHEN d.code LIKE 'A00%' THEN 'cholera'
    WHEN d.code LIKE 'A01%' THEN 'typhoid'
    WHEN d.code LIKE 'A03%' OR d.code LIKE 'A06.0%' THEN 'dysentery'
    WHEN d.code LIKE 'A09%' THEN 'diarrhoea'
    WHEN d.code BETWEEN 'A15' AND 'A19.99' THEN 'tuberculosis'
    WHEN d.code LIKE 'A22%' THEN 'anthrax'
    WHEN d.code LIKE 'A27%' THEN 'leptospirosis'
    WHEN d.code LIKE 'A30%' THEN 'leprosy'
    WHEN d.code LIKE 'A33%' THEN 'neonatal_tetanus'
    WHEN d.code LIKE 'A34%' OR d.code LIKE 'A35%' THEN 'tetanus'
    WHEN d.code LIKE 'A36%' THEN 'diphtheria'
    WHEN d.code LIKE 'A37%' THEN 'pertussis'
    WHEN d.code LIKE 'A80%' OR d.code LIKE 'G61.0%' OR d.code LIKE 'G82.0%' THEN 'acute_flaccid_paralysis'
    WHEN d.code LIKE 'A82%' OR d.code LIKE 'Z20.3%' THEN 'rabies'
    WHEN d.code BETWEEN 'A83' AND 'A87.99' OR d.code BETWEEN 'G00' AND 'G05.99' THEN 'encephalitis'
    WHEN d.code LIKE 'A90%' OR d.code LIKE 'A91%' OR d.code LIKE 'A97%' THEN 'dengue'
    WHEN d.code LIKE 'A92.0%' THEN 'chikungunya'
    WHEN d.code LIKE 'B05%' THEN 'measles'
    WHEN d.code LIKE 'B06%' OR d.code LIKE 'P35.0%' THEN 'rubella'
    WHEN d.code LIKE 'B08.4%' THEN 'hand_foot_mouth'
    WHEN d.code BETWEEN 'B15' AND 'B19.99' OR d.code LIKE 'R17%' THEN 'hepatitis'
    WHEN d.code BETWEEN 'B20' AND 'B24.99' THEN 'hiv'
    WHEN d.code BETWEEN 'B50' AND 'B54.99' THEN 'malaria'
    WHEN d.code LIKE 'B74%' THEN 'filariasis'
    WHEN d.code LIKE 'J09%' THEN 'avian_influenza'
    WHEN d.code LIKE 'J10%' OR d.code LIKE 'J11%' THEN 'influenza'
    WHEN d.code BETWEEN 'J12' AND 'J18.99' THEN 'pneumonia'
    WHEN d.code LIKE 'U07.1%' OR d.code LIKE 'U07.2%' THEN 'covid19' END";
const WATCHED_CODES: &[&str] = &[
    "acute_flaccid_paralysis",
    "anthrax",
    "avian_influenza",
    "chikungunya",
    "cholera",
    "covid19",
    "dengue",
    "diarrhoea",
    "diphtheria",
    "dysentery",
    "encephalitis",
    "filariasis",
    "hand_foot_mouth",
    "hepatitis",
    "hiv",
    "influenza",
    "leprosy",
    "leptospirosis",
    "malaria",
    "measles",
    "neonatal_tetanus",
    "pertussis",
    "pneumonia",
    "rabies",
    "rubella",
    "tetanus",
    "tuberculosis",
    "typhoid",
];

// ----- datasets -------------------------------------------------------------------

/// Where a patient stays, or stayed last.
macro_rules! of_stay {
    ($from:literal) => {
        concat!(
            of_visit!($from),
            " LEFT JOIN LATERAL (
                  SELECT w.name AS ward, r.name AS room, s.care_class
                  FROM inpatient.bed_stay s
                  JOIN inpatient.bed b ON b.id = s.bed_id
                  JOIN inpatient.room r ON r.id = b.room_id
                  JOIN core.unit w ON w.id = r.unit_id
                  WHERE s.visit_id = v.id ORDER BY s.started_at DESC LIMIT 1) stay ON true
              LEFT JOIN core.employee att ON att.id = ad.attending_id
              LEFT JOIN visit.visit ov ON ov.id = ad.origin_visit_id
              LEFT JOIN core.unit ou ON ou.id = ov.unit_id
              LEFT JOIN core.employee od ON od.id = ov.practitioner_id"
        )
    };
}

const STAY: &[Dimension] = &[
    text("ward", "stay.ward"),
    text("room", "stay.room"),
    coded(
        "care_class",
        "stay.care_class",
        "care_class",
        &[
            "vvip",
            "vip",
            "class_1",
            "class_2",
            "class_3",
            "icu",
            "iccu",
            "nicu",
            "picu",
            "hcu",
            "isolation",
        ],
    ),
    text("attending", "att.full_name"),
    coded(
        "origin",
        "ad.origin",
        "admission.origin",
        &["emergency", "outpatient", "direct"],
    ),
    text("origin_unit", "ou.name"),
    text("origin_doctor", "od.full_name"),
    coded("payer", "v.payer", "payer", &["self_pay", "bpjs"]),
    coded(
        "discharge_kind",
        "ad.discharge_kind",
        "discharge.kind",
        &[
            "on_advice",
            "against_advice",
            "referred",
            "absconded",
            "died",
        ],
    ),
    coded(
        "discharge_condition",
        "ad.discharge_condition",
        "discharge.condition",
        &["recovered", "improved", "not_improved", "died"],
    ),
];

const LENGTH_OF_STAY: &str = "avg(greatest(1,
    (coalesce(ad.discharged_at, now()) AT TIME ZONE f.time_zone)::date
    - (ad.admitted_at AT TIME ZONE f.time_zone)::date))";

const VISIT_ONLY: &[Dimension] = &[
    coded(
        "returning",
        "CASE WHEN EXISTS (SELECT FROM visit.visit e
             WHERE e.patient_id = v.patient_id AND e.facility_id = v.facility_id
               AND e.status <> 'cancelled' AND (e.visit_date, e.registered_at, e.id)
                   < (v.visit_date, v.registered_at, v.id)) THEN 'yes' ELSE 'no' END",
        "report.returning",
        YES_NO,
    ),
    coded(
        "status",
        "v.status",
        "visit.status",
        &[
            "waiting",
            "ready",
            "called",
            "in_exam",
            "finished",
            "skipped",
            "cancelled",
        ],
    ),
    coded(
        "source",
        "v.source",
        "visit.source",
        &["desk", "kiosk", "mobile_jkn", "import"],
    ),
    text("cancelled_reason", "nullif(trim(v.cancelled_reason), '')"),
    text(
        "registered_by",
        "(SELECT a.display_name FROM iam.user_account a WHERE a.id = v.registered_by)",
    ),
    coded(
        "has_note",
        "CASE WHEN EXISTS (SELECT FROM emr.progress_note n
             WHERE n.visit_id = v.id AND n.status = 'signed') THEN 'yes' ELSE 'no' END",
        "report.yes_no",
        YES_NO,
    ),
    coded(
        "has_diagnosis",
        "CASE WHEN EXISTS (SELECT FROM emr.diagnosis d
             WHERE d.visit_id = v.id AND d.removed_at IS NULL) THEN 'yes' ELSE 'no' END",
        "report.yes_no",
        YES_NO,
    ),
];

const ARRIVAL: &[Dimension] = &[
    coded(
        "arrival_mode",
        "er.arrival_mode",
        "emergency.mode",
        &["walk_in", "ambulance", "referral", "police", "other"],
    ),
    text("referred_from", "nullif(trim(er.referred_from), '')"),
    coded(
        "case_kind",
        "er.case_kind",
        "emergency.case",
        &["trauma", "non_trauma"],
    ),
    coded(
        "triage",
        "er.triage_level::text",
        "emergency.triage",
        &["1", "2", "3", "4", "5"],
    ),
    coded(
        "disposition",
        "er.disposition",
        "emergency.disposition",
        &[
            "discharged",
            "admitted",
            "referred",
            "against_advice",
            "left_unseen",
            "died",
            "dead_on_arrival",
        ],
    ),
];

const WAIT: [Measure; 3] = minutes!("wait", "v.registered_at", "v.exam_started_at");
const EXAM: [Measure; 3] = minutes!("exam", "v.exam_started_at", "v.finished_at");
const WHOLE: [Measure; 3] = minutes!("whole", "v.registered_at", "v.finished_at");
const LAB: [Measure; 3] = minutes!("result", "o.ordered_at", "o.validated_at");
const LAB_WORK: [Measure; 3] = minutes!("work", "o.collected_at", "o.validated_at");
const RAD: [Measure; 3] = minutes!("result", "o.ordered_at", "rep.reported_at");
const STUDY_WAIT: [Measure; 3] = minutes!("result", "s.ordered_at", "rep.released_at");
const STUDY_WORK: [Measure; 3] = minutes!("work", "s.received_at", "rep.released_at");
const RAD_WAIT: [Measure; 3] = minutes!("wait", "o.ordered_at", "o.performed_at");
/// What the drug list says of a drug, read as `dr`.
const DRUG_ITEM: &[Dimension] = &[
    coded(
        "drug_kind",
        "dr.kind",
        "drug.kind",
        &["drug", "supply", "device"],
    ),
    coded(
        "drug_class",
        "dr.drug_class",
        "drug.class",
        &[
            "otc",
            "limited_otc",
            "prescription",
            "psychotropic",
            "narcotic",
            "precursor",
            "traditional",
        ],
    ),
    text("drug_category", "nullif(trim(dr.category), '')"),
    text("maker", "nullif(trim(dr.manufacturer), '')"),
];
const DRUG: [Measure; 3] = minutes!("wait", "rx.submitted_at", "ds.dispensed_at");
const JOB_WAIT: [Measure; 3] = minutes!("wait", "w.requested_at", "w.started_at");
const JOB: [Measure; 3] = minutes!("whole", "w.requested_at", "w.finished_at");
const SURGERY: [Measure; 3] = minutes!("surgery", "b.started_at", "b.ended_at");

pub const DATASETS: &[Dataset] = &[
    Dataset {
        code: "visits",
        from: of_visit!("visit.visit v LEFT JOIN emergency.arrival er ON er.visit_id = v.id"),
        facility: "v.facility_id",
        day: "v.visit_date",
        at: Some("v.registered_at"),
        only: "true",
        dimensions: &[VISIT, VISIT_ONLY, ARRIVAL, DISABILITY, PATIENT],
        measures: &[
            measure("visits", "count(*)", Unit::Count),
            PATIENTS,
            WAIT[0],
            WAIT[1],
            WAIT[2],
            EXAM[0],
            EXAM[1],
            EXAM[2],
            WHOLE[0],
            WHOLE[1],
            WHOLE[2],
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "admissions",
        from: of_stay!("visit.visit v"),
        facility: "ad.facility_id",
        day: "(ad.admitted_at AT TIME ZONE f.time_zone)::date",
        at: Some("ad.admitted_at"),
        only: "v.status <> 'cancelled'",
        dimensions: &[STAY, DISABILITY, PATIENT],
        measures: &[
            measure("admissions", "count(*)", Unit::Count),
            PATIENTS,
            measure("stay_average", LENGTH_OF_STAY, Unit::Days),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "discharges",
        from: of_stay!("visit.visit v"),
        facility: "ad.facility_id",
        day: "(ad.discharged_at AT TIME ZONE f.time_zone)::date",
        at: Some("ad.discharged_at"),
        only: "ad.discharged_at IS NOT NULL",
        dimensions: &[STAY, PATIENT],
        measures: &[
            measure("discharges", "count(*)", Unit::Count),
            PATIENTS,
            measure("stay_average", LENGTH_OF_STAY, Unit::Days),
            measure(
                "deaths",
                "count(*) FILTER (WHERE ad.discharge_condition = 'died')",
                Unit::Count,
            ),
            measure(
                "death_rate",
                "100.0 * count(*) FILTER (WHERE ad.discharge_condition = 'died')
                 / nullif(count(*), 0)",
                Unit::Percent,
            ),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "notes",
        from: of_visit!("emr.progress_note n JOIN visit.visit v ON v.id = n.visit_id"),
        facility: "n.facility_id",
        day: "(n.signed_at AT TIME ZONE f.time_zone)::date",
        at: Some("n.signed_at"),
        only: "n.status = 'signed' AND n.replaced_by IS NULL",
        dimensions: &[
            &[
                text("recorded_by", "n.author_name"),
                words("subjective", "n.subjective"),
                words("objective", "n.objective"),
                words("assessment", "n.assessment"),
                words("plan", "n.plan"),
            ],
            VISIT,
            DISEASE,
            DISABILITY,
            PATIENT,
        ],
        measures: &[measure("notes", "count(*)", Unit::Count), PATIENTS],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "vitals",
        from: of_visit!("emr.vital_sign x JOIN visit.visit v ON v.id = x.visit_id"),
        facility: "x.facility_id",
        day: "(x.recorded_at AT TIME ZONE f.time_zone)::date",
        at: Some("x.recorded_at"),
        only: "x.replaced_by IS NULL",
        dimensions: &[VISIT, DISEASE, DISABILITY, PATIENT],
        measures: &[
            measure("checks", "count(*)", Unit::Count),
            PATIENTS,
            measure("systolic", "avg(x.systolic)", Unit::Quantity),
            measure("diastolic", "avg(x.diastolic)", Unit::Quantity),
            measure("pulse", "avg(x.pulse)", Unit::Quantity),
            measure("respiratory_rate", "avg(x.respiratory_rate)", Unit::Quantity),
            measure("temperature", "avg(x.temperature)", Unit::Quantity),
            measure("oxygen_saturation", "avg(x.oxygen_saturation)", Unit::Quantity),
            measure("weight", "avg(x.weight)", Unit::Quantity),
            measure("height", "avg(x.height)", Unit::Quantity),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "appointments",
        from: "visit.appointment a JOIN core.unit u ON u.id = a.unit_id
               JOIN core.facility f ON f.id = a.facility_id
               JOIN iam.user_account by ON by.id = a.created_by
               LEFT JOIN core.employee e ON e.id = a.practitioner_id",
        facility: "a.facility_id",
        day: "a.day",
        at: None,
        only: "true",
        dimensions: &[&[
            coded(
                "appointment_status",
                "CASE WHEN a.status = 'booked' AND a.day < (now() AT TIME ZONE f.time_zone)::date
                      THEN 'absent' ELSE a.status END",
                "visit.appointment.status",
                &["booked", "arrived", "cancelled", "absent"],
            ),
            text("unit", "u.name"),
            text("doctor", "e.full_name"),
            coded("payer", "a.payer", "payer", &["self_pay", "bpjs"]),
            text("cancelled_reason", "a.cancelled_reason"),
            text("recorded_by", "by.display_name"),
        ]],
        measures: &[measure("appointments", "count(*)", Unit::Count)],
        audience: Audience::Statistics,
        clinical: false,
    },
    Dataset {
        code: "referrals",
        from: of_visit!(
            "visit.referral r JOIN visit.visit v ON v.id = r.visit_id
             JOIN iam.user_account by ON by.id = r.recorded_by"
        ),
        facility: "r.facility_id",
        day: "r.referred_on",
        at: None,
        only: "r.voided_at IS NULL",
        dimensions: &[
            &[
                coded(
                    "referral_direction",
                    "r.direction",
                    "visit.referral.direction",
                    &["in", "out"],
                ),
                text("other_facility", "r.other_facility"),
                text("other_doctor", "r.other_doctor"),
                coded(
                    "referral_kind",
                    "r.kind",
                    "visit.referral.kind",
                    &["surgical", "non_surgical", "obstetric", "child", "other"],
                ),
                text("referral_diagnosis", "r.diagnosis"),
                coded(
                    "transport",
                    "r.transport",
                    "visit.referral.transport",
                    &["own", "our_ambulance", "other_ambulance"],
                ),
                text("recorded_by", "by.display_name"),
            ],
            VISIT,
            DISEASE,
            PATIENT,
        ],
        measures: &[measure("referrals", "count(*)", Unit::Count), PATIENTS],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "consultations",
        from: of_visit!(
            "emr.consultation k JOIN visit.visit v ON v.id = k.visit_id
             JOIN core.employee ke ON ke.id = k.practitioner_id"
        ),
        facility: "k.facility_id",
        day: "(k.requested_at AT TIME ZONE f.time_zone)::date",
        at: Some("k.requested_at"),
        only: "k.status <> 'cancelled'",
        dimensions: &[
            &[
                coded(
                    "consultation_kind",
                    "k.kind",
                    "emr.consultation.kind",
                    &["medical", "nursing"],
                ),
                coded(
                    "consultation_purpose",
                    "k.purpose",
                    "emr.consultation.purpose",
                    &[
                        "opinion",
                        "evaluation",
                        "joint_care",
                        "take_over",
                        "perioperative",
                        "report",
                    ],
                ),
                coded(
                    "consultation_status",
                    "k.status",
                    "emr.consultation.status",
                    &["requested", "answered"],
                ),
                text("consulted", "ke.full_name"),
                text("asked_by", "k.requested_by_name"),
                text("answered_by", "k.answered_by_name"),
            ],
            VISIT,
            DISEASE,
            PATIENT,
        ],
        measures: &[
            measure("consultations", "count(*)", Unit::Count),
            PATIENTS,
            measure(
                "answer_average",
                "avg(extract(epoch FROM k.answered_at - k.requested_at) / 60)",
                Unit::Minutes,
            ),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "form_answers",
        // One line per option chosen. The questions and options come from the
        // definition the form was filled with. An imported form may have no
        // visit; the day it was made then stands for the day of the visit.
        from: "(SELECT r.id, r.facility_id, r.visit_id, r.patient_id, r.observed_at, r.signed_at, r.author_name, r.outcome,
                     r.level, d.definition ->> 'title' AS form, i ->> 'label' AS question,
                     coalesce(o ->> 'label', CASE a WHEN 'true' THEN 'Ya' ELSE 'Tidak' END)
                         AS answer
              FROM emr.form_record r
              JOIN emr.form_definition d ON d.digest = r.definition
              CROSS JOIN LATERAL jsonb_array_elements(d.definition -> 'sections') s
              CROSS JOIN LATERAL jsonb_array_elements(s -> 'items') i
              CROSS JOIN LATERAL (SELECT r.answers -> (i ->> 'id')) x (a)
              LEFT JOIN LATERAL jsonb_array_elements(i -> 'options') o
                  ON i ? 'options' AND (a = o -> 'value' OR a @> jsonb_build_array(o -> 'value'))
              WHERE r.status = 'signed' AND r.replaced_by IS NULL
                AND (o IS NOT NULL OR jsonb_typeof(a) = 'boolean')) fa
             JOIN patient.patient p ON p.id = fa.patient_id
             JOIN core.facility f ON f.id = fa.facility_id
             LEFT JOIN visit.visit vv ON vv.id = fa.visit_id
             CROSS JOIN LATERAL (
                 SELECT vv.id, vv.unit_id, vv.practitioner_id, vv.payer, fa.patient_id,
                        coalesce(vv.visit_date, (fa.observed_at AT TIME ZONE f.time_zone)::date)
                            AS visit_date) v
             LEFT JOIN core.unit u ON u.id = v.unit_id
             LEFT JOIN core.employee doc ON doc.id = v.practitioner_id
             LEFT JOIN inpatient.admission ad ON ad.visit_id = v.id",
        facility: "fa.facility_id",
        day: "(fa.signed_at AT TIME ZONE f.time_zone)::date",
        at: Some("fa.signed_at"),
        only: "true",
        dimensions: &[
            &[
                text("clinical_form", "fa.form"),
                text("question", "fa.question"),
                text("answer", "fa.answer"),
                text("outcome", "fa.outcome"),
                coded(
                    "level",
                    "fa.level",
                    "form.level",
                    &["normal", "low", "moderate", "high", "critical"],
                ),
                text("recorded_by", "fa.author_name"),
            ],
            VISIT,
            DISEASE,
            DISABILITY,
            PATIENT,
        ],
        measures: &[
            measure("answers", "count(*)", Unit::Count),
            measure("forms", "count(DISTINCT fa.id)", Unit::Count),
            PATIENTS,
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "diagnoses",
        from: of_visit!("emr.diagnosis d JOIN visit.visit v ON v.id = d.visit_id"),
        facility: "d.facility_id",
        day: "v.visit_date",
        at: Some("d.recorded_at"),
        only: "d.removed_at IS NULL AND v.status <> 'cancelled'",
        dimensions: &[
            &[
                text("diagnosis", "d.code || ' ' || d.display"),
                text("category", "left(d.code, 3)"),
                coded("chapter", CHAPTER, "report.icd_chapter", CHAPTERS),
                coded(
                    "disease_kind",
                    DISEASE_KIND,
                    "report.disease_kind",
                    &[
                        "communicable",
                        "noncommunicable",
                        "maternal_perinatal",
                        "nutritional",
                        "injury",
                        "other",
                    ],
                ),
                coded("watched", WATCHED, "report.watched", WATCHED_CODES),
                coded(
                    "diagnosis_kind",
                    "d.kind",
                    "diagnosis.kind",
                    &["primary", "secondary"],
                ),
                coded(
                    "case_status",
                    "d.case_status",
                    "diagnosis.case",
                    &["new", "old"],
                ),
            ],
            VISIT,
            DISABILITY,
            PATIENT,
        ],
        measures: &[measure("cases", "count(*)", Unit::Count), PATIENTS],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "procedures",
        from: of_visit!(
            "emr.procedure pr JOIN visit.visit v ON v.id = pr.visit_id
             LEFT JOIN core.tariff pt ON pt.id = pr.tariff_id
             LEFT JOIN LATERAL (
                 SELECT sum(l.amount) AS amount FROM billing.invoice_line l
                 JOIN billing.invoice i ON i.id = l.invoice_id AND i.status <> 'void'
                 WHERE l.source_id = pr.id AND l.kind = 'procedure'
                   AND l.removed_at IS NULL) bill ON true"
        ),
        facility: "pr.facility_id",
        day: "(pr.recorded_at AT TIME ZONE f.time_zone)::date",
        at: Some("pr.recorded_at"),
        only: "pr.removed_at IS NULL AND v.status <> 'cancelled'",
        dimensions: &[
            &[
                text("procedure", "coalesce(pr.code || ' ', '') || pr.display"),
                text("tariff", "pt.name"),
                text(
                    "recorded_by",
                    "(SELECT a.display_name FROM iam.user_account a WHERE a.id = pr.recorded_by)",
                ),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("procedures", "sum(pr.quantity)", Unit::Count),
            PATIENTS,
            measure("billed", "sum(bill.amount)", Unit::Money),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "surgeries",
        from: of_visit!(
            "surgery.booking b JOIN visit.visit v ON v.id = b.visit_id
             JOIN surgery.theatre th ON th.id = b.theatre_id
             LEFT JOIN core.employee sg ON sg.id = b.surgeon_id
             LEFT JOIN core.employee an ON an.id = b.anaesthetist_id
             LEFT JOIN LATERAL (SELECT count(*) AS done FROM surgery.checklist k
                 WHERE k.booking_id = b.id) safe ON true"
        ),
        facility: "b.facility_id",
        day: "(coalesce(b.started_at, b.scheduled_at) AT TIME ZONE f.time_zone)::date",
        at: Some("coalesce(b.started_at, b.scheduled_at)"),
        only: "true",
        dimensions: &[
            &[
                text("operation", "b.planned_procedure"),
                text("surgeon", "sg.full_name"),
                text("anaesthetist", "an.full_name"),
                text("theatre", "th.name"),
                coded(
                    "urgency",
                    "b.urgency",
                    "surgery.urgency",
                    &["elective", "urgent", "emergency"],
                ),
                coded(
                    "anaesthesia",
                    "b.anaesthesia",
                    "surgery.anaesthesia",
                    &["general", "regional", "local", "sedation"],
                ),
                text("asa", "'ASA ' || b.asa_class"),
                coded(
                    "surgery_status",
                    "b.status",
                    "surgery.status",
                    &["scheduled", "in_progress", "completed", "cancelled"],
                ),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("surgeries", "count(*)", Unit::Count),
            PATIENTS,
            SURGERY[0],
            SURGERY[1],
            SURGERY[2],
            measure(
                "checklist_rate",
                "100.0 * count(*) FILTER (WHERE b.status = 'completed' AND safe.done = 3)
                 / nullif(count(*) FILTER (WHERE b.status = 'completed'), 0)",
                Unit::Percent,
            ),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "laboratory",
        from: of_visit!(
            "lab.order_item i JOIN lab.\"order\" o ON o.id = i.order_id
             JOIN visit.visit v ON v.id = o.visit_id
             LEFT JOIN iam.user_employee ue ON ue.user_id = o.ordered_by AND ue.facility_id = o.facility_id
             LEFT JOIN core.employee req ON req.id = ue.employee_id"
        ),
        facility: "o.facility_id",
        day: "(o.ordered_at AT TIME ZONE f.time_zone)::date",
        at: Some("o.ordered_at"),
        only: "true",
        dimensions: &[
            &[
                text("test", "i.test_name"),
                text("section", "nullif(trim(i.section), '')"),
                text("requested_by", "req.full_name"),
                coded(
                    "priority",
                    "o.priority",
                    "lab.priority",
                    &["routine", "urgent"],
                ),
                coded(
                    "order_status",
                    "o.status",
                    "lab.status",
                    &["ordered", "collected", "resulted", "validated", "cancelled"],
                ),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("tests", "count(*)", Unit::Count),
            measure("orders", "count(DISTINCT o.id)", Unit::Count),
            PATIENTS,
            LAB[0],
            LAB[1],
            LAB[2],
            LAB_WORK[0],
            LAB_WORK[1],
            LAB_WORK[2],
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "births",
        from: of_visit!(
            "patient.birth b JOIN visit.visit v ON v.id = b.visit_id
             LEFT JOIN core.employee att ON att.id = b.attendant_id"
        ),
        facility: "b.facility_id",
        day: "(b.born_at AT TIME ZONE f.time_zone)::date",
        at: Some("b.born_at"),
        only: "b.voided_at IS NULL",
        dimensions: &[
            &[
                coded(
                    "birth_outcome",
                    "b.outcome",
                    "birth.outcome",
                    &["live", "stillborn"],
                ),
                coded(
                    "delivery",
                    "b.delivery",
                    "birth.delivery",
                    &[
                        "spontaneous",
                        "assisted_breech",
                        "vacuum",
                        "forceps",
                        "caesarean",
                    ],
                ),
                coded(
                    "child_sex",
                    "b.sex",
                    "sex",
                    &["male", "female", "unknown"],
                ),
                coded(
                    "birth_weight",
                    "CASE WHEN b.weight_g < 1500 THEN 'very_low' WHEN b.weight_g < 2500 THEN 'low'
                          WHEN b.weight_g < 4000 THEN 'normal' WHEN b.weight_g >= 4000 THEN 'high' END",
                    "birth.weight",
                    &["very_low", "low", "normal", "high"],
                ),
                coded(
                    "gestation",
                    "CASE WHEN b.gestation_weeks < 37 THEN 'preterm'
                          WHEN b.gestation_weeks < 42 THEN 'term'
                          WHEN b.gestation_weeks >= 42 THEN 'postterm' END",
                    "birth.gestation",
                    &["preterm", "term", "postterm"],
                ),
                text("attendant", "att.full_name"),
                text("complication", "b.complication"),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("births", "count(*)", Unit::Count),
            measure("weight_average", "avg(b.weight_g)", Unit::Quantity),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "deaths",
        from: "patient.death d JOIN patient.patient p ON p.id = d.patient_id
               JOIN core.facility f ON f.id = d.facility_id
               LEFT JOIN visit.visit v ON v.id = d.visit_id
               LEFT JOIN core.unit u ON u.id = v.unit_id",
        facility: "d.facility_id",
        day: "(d.died_at AT TIME ZONE f.time_zone)::date",
        at: Some("d.died_at"),
        only: "true",
        dimensions: &[&[
            coded(
                "death_place",
                "d.place",
                "death.place",
                &["here", "before_arrival", "home", "other_facility", "other"],
            ),
            text(
                "underlying_cause",
                "nullif(concat_ws(' ', d.underlying_code, d.underlying_cause), '')",
            ),
            text("immediate_cause", "d.immediate_cause"),
            text("unit", "u.name"),
            coded("sex", "p.sex", "sex", &["male", "female", "unknown"]),
            coded(
                "age_group",
                "CASE WHEN d.died_at::date - p.birth_date < 7 THEN 'd0_6'
                      WHEN d.died_at::date - p.birth_date < 29 THEN 'd7_28'
                      WHEN age(d.died_at::date, p.birth_date) < interval '1 year' THEN 'd29_1y'
                      WHEN age(d.died_at::date, p.birth_date) < interval '5 years' THEN 'y1_4'
                      WHEN age(d.died_at::date, p.birth_date) < interval '15 years' THEN 'y5_14'
                      WHEN age(d.died_at::date, p.birth_date) < interval '25 years' THEN 'y15_24'
                      WHEN age(d.died_at::date, p.birth_date) < interval '45 years' THEN 'y25_44'
                      WHEN age(d.died_at::date, p.birth_date) < interval '65 years' THEN 'y45_64'
                      ELSE 'y65' END",
                "report.age",
                AGE_GROUPS,
            ),
            text("regency", "nullif(initcap(trim(p.regency)), '')"),
        ]],
        measures: &[measure("deaths", "count(*)", Unit::Count)],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "immunizations",
        from: "emr.immunization i JOIN patient.patient p ON p.id = i.patient_id
               JOIN core.facility f ON f.id = i.facility_id",
        facility: "i.facility_id",
        day: "i.given_on",
        at: None,
        only: "i.removed_at IS NULL",
        dimensions: &[&[
            text("vaccine", "i.vaccine"),
            text("dose_number", "i.dose_number::text"),
            coded(
                "given_elsewhere",
                "CASE WHEN i.elsewhere THEN 'yes' ELSE 'no' END",
                "report.yes_no",
                YES_NO,
            ),
            text("batch", "i.batch_no"),
            coded(
                "had_reaction",
                "CASE WHEN i.reaction IS NULL THEN 'no' ELSE 'yes' END",
                "report.yes_no",
                YES_NO,
            ),
            coded("sex", "p.sex", "sex", &["male", "female", "unknown"]),
            text("village", "nullif(initcap(trim(p.village)), '')"),
        ]],
        measures: &[
            measure("immunizations", "count(*)", Unit::Count),
            measure("patients", "count(DISTINCT i.patient_id)", Unit::Count),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "lab_studies",
        from: of_visit!(
            "lab.study s JOIN visit.visit v ON v.id = s.visit_id
             LEFT JOIN LATERAL (SELECT min(r.released_at) AS released_at
                 FROM lab.study_report r WHERE r.study_id = s.id) rep ON true"
        ),
        facility: "s.facility_id",
        day: "(s.ordered_at AT TIME ZONE f.time_zone)::date",
        at: Some("s.ordered_at"),
        only: "true",
        dimensions: &[
            &[
                coded(
                    "study_kind",
                    "s.kind",
                    "lab.study.kind",
                    &["pathology", "microbiology"],
                ),
                text("exam", "s.exam_name"),
                text("specimen", "s.specimen"),
                coded(
                    "priority",
                    "s.priority",
                    "lab.priority",
                    &["routine", "urgent"],
                ),
                coded(
                    "order_status",
                    "s.status",
                    "lab.study.status",
                    &["ordered", "received", "reported", "cancelled"],
                ),
            ],
            VISIT,
            DISEASE,
            PATIENT,
        ],
        measures: &[
            measure("exams", "count(*)", Unit::Count),
            PATIENTS,
            STUDY_WAIT[0],
            STUDY_WAIT[1],
            STUDY_WAIT[2],
            STUDY_WORK[0],
            STUDY_WORK[1],
            STUDY_WORK[2],
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "radiology",
        from: of_visit!(
            "radiology.\"order\" o JOIN visit.visit v ON v.id = o.visit_id
             LEFT JOIN iam.user_employee ue ON ue.user_id = o.ordered_by AND ue.facility_id = o.facility_id
             LEFT JOIN core.employee req ON req.id = ue.employee_id
             LEFT JOIN LATERAL (SELECT min(r.reported_at) AS reported_at
                 FROM radiology.report r WHERE r.order_id = o.id) rep ON true"
        ),
        facility: "o.facility_id",
        day: "(o.ordered_at AT TIME ZONE f.time_zone)::date",
        at: Some("o.ordered_at"),
        only: "true",
        dimensions: &[
            &[
                text("exam", "o.exam_name"),
                text("modality", "o.modality"),
                text("body_part", "nullif(trim(o.body_part), '')"),
                text("requested_by", "req.full_name"),
                coded(
                    "priority",
                    "o.priority",
                    "lab.priority",
                    &["routine", "urgent"],
                ),
                coded(
                    "order_status",
                    "o.status",
                    "radiology.status",
                    &["ordered", "performed", "reported", "cancelled"],
                ),
                coded(
                    "dose_unit",
                    "o.dose_unit",
                    "radiology.dose_unit",
                    &["mgy", "mgy_cm", "gy_cm2", "mgy_cm2", "msv"],
                ),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("exams", "count(*)", Unit::Count),
            PATIENTS,
            RAD_WAIT[0],
            RAD_WAIT[1],
            RAD_WAIT[2],
            RAD[0],
            RAD[1],
            RAD[2],
            measure("exposures", "sum(o.exposures)", Unit::Quantity),
            measure("dose_average", "avg(o.dose)", Unit::Quantity),
            measure("dose_most", "max(o.dose)", Unit::Quantity),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "drugs",
        from: of_visit!(
            "pharmacy.dispense_item it JOIN pharmacy.dispense ds ON ds.id = it.dispense_id
             JOIN visit.visit v ON v.id = ds.visit_id
             JOIN emr.prescription_item pi ON pi.id = it.prescription_item_id
             JOIN emr.prescription rx ON rx.id = ds.prescription_id
             LEFT JOIN pharmacy.drug dr ON dr.id = it.drug_id
             LEFT JOIN iam.user_employee ue ON ue.user_id = rx.prescriber_id AND ue.facility_id = rx.facility_id
             LEFT JOIN core.employee req ON req.id = ue.employee_id
             LEFT JOIN LATERAL (
                 SELECT sum(b.quantity * c.unit_cost) AS cost
                 FROM pharmacy.dispense_batch b
                 LEFT JOIN LATERAL (
                     SELECT sum(ri.quantity * ri.unit_cost) / nullif(sum(ri.quantity), 0)
                         AS unit_cost
                     FROM pharmacy.receipt_item ri WHERE ri.batch_id = b.batch_id) c ON true
                 WHERE b.dispense_item_id = it.id) spent ON true
             LEFT JOIN pharmacy.price_setting px ON px.facility_id = ds.facility_id"
        ),
        facility: "ds.facility_id",
        day: "(ds.dispensed_at AT TIME ZONE f.time_zone)::date",
        at: Some("ds.dispensed_at"),
        only: "true",
        dimensions: &[
            DRUG_ITEM,
            &[
                text("drug", "it.drug_name"),
                text("generic", "nullif(trim(dr.generic_name), '')"),
                coded(
                    "form",
                    "dr.form",
                    "drug.form",
                    &[
                        "tablet",
                        "capsule",
                        "syrup",
                        "suspension",
                        "injection",
                        "infusion",
                        "cream",
                        "ointment",
                        "drops",
                        "inhaler",
                        "suppository",
                        "powder",
                        "other",
                    ],
                ),
                coded(
                    "purpose",
                    "rx.purpose",
                    "prescription.purpose",
                    &["treatment", "ward_stock", "discharge"],
                ),
                coded(
                    "compounded",
                    "CASE WHEN pi.compound_id IS NULL THEN 'no' ELSE 'yes' END",
                    "report.yes_no",
                    YES_NO,
                ),
                text("requested_by", "req.full_name"),
            ],
            VISIT,
            DISEASE,
            PATIENT,
        ],
        measures: &[
            measure("quantity", "sum(it.quantity)", Unit::Quantity),
            measure("lines", "count(*)", Unit::Count),
            measure(
                "prescriptions",
                "count(DISTINCT ds.prescription_id)",
                Unit::Count,
            ),
            PATIENTS,
            measure("sales", "sum(it.quantity * it.unit_price)", Unit::Money),
            measure(
                "vat",
                "sum(it.quantity * it.unit_price * px.vat_percent / (100 + px.vat_percent))",
                Unit::Money,
            ),
            cost("cost", "sum(spent.cost)"),
            cost(
                "margin",
                "sum(it.quantity * it.unit_price) FILTER (WHERE spent.cost IS NOT NULL)
                 - sum(spent.cost)",
            ),
            DRUG[0],
            DRUG[1],
            DRUG[2],
        ],
        audience: Audience::Pharmacy,
        clinical: true,
    },
    Dataset {
        code: "drugs_used",
        from: of_visit!(
            "pharmacy.visit_use x JOIN visit.visit v ON v.id = x.visit_id
             JOIN pharmacy.drug dr ON dr.id = x.drug_id"
        ),
        facility: "x.facility_id",
        day: "(x.used_at AT TIME ZONE f.time_zone)::date",
        at: Some("x.used_at"),
        only: "x.cancelled_at IS NULL",
        dimensions: &[
            DRUG_ITEM,
            &[
                text("drug", "x.drug_name"),
                text(
                    "recorded_by",
                    "(SELECT a.display_name FROM iam.user_account a WHERE a.id = x.used_by)",
                ),
            ],
            VISIT,
            DISEASE,
            PATIENT,
        ],
        measures: &[
            measure("quantity", "sum(x.quantity)", Unit::Quantity),
            measure("lines", "count(*)", Unit::Count),
            PATIENTS,
            measure("sales", "sum(x.quantity * x.unit_price)", Unit::Money),
        ],
        audience: Audience::Pharmacy,
        clinical: true,
    },
    Dataset {
        code: "doses",
        from: of_visit!(
            "emr.medication_dose x JOIN visit.visit v ON v.id = x.visit_id
             LEFT JOIN core.employee chk ON chk.id = x.checked_by"
        ),
        facility: "x.facility_id",
        day: "(x.given_at AT TIME ZONE f.time_zone)::date",
        at: Some("x.given_at"),
        only: "x.cancelled_at IS NULL",
        dimensions: &[
            &[
                text("drug", "x.drug_name"),
                coded(
                    "dose_status",
                    "x.status",
                    "dose.status",
                    &["given", "held", "refused", "missed"],
                ),
                text(
                    "recorded_by",
                    "(SELECT a.display_name FROM iam.user_account a WHERE a.id = x.recorded_by)",
                ),
                text("checked_by", "chk.full_name"),
                text("reason", "CASE WHEN x.status <> 'given' THEN x.note END"),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("doses", "count(*)", Unit::Count),
            PATIENTS,
            measure(
                "doses_not_given",
                "count(*) FILTER (WHERE x.status <> 'given')",
                Unit::Count,
            ),
        ],
        audience: Audience::Statistics,
        clinical: true,
    },
    Dataset {
        code: "drug_sales",
        // Goods given back count against the sale, on the day they came back.
        from: "(SELECT i.facility_id, i.sale_id, i.drug_id, i.drug_name, s.sold_at AS at, b.quantity,
                       b.quantity * i.unit_price
                         * (1 - s.discount / nullif(s.items_total, 0)) AS sales,
                       b.quantity * b.unit_cost AS cost
                FROM pharmacy.sale_batch b JOIN pharmacy.sale_item i ON i.id = b.sale_item_id
                JOIN pharmacy.sale s ON s.id = i.sale_id
                UNION ALL
                SELECT i.facility_id, i.sale_id, i.drug_id, i.drug_name, t.created_at, -ri.quantity,
                       -ri.amount, -ri.quantity * b.unit_cost
                FROM pharmacy.sale_return_item ri JOIN pharmacy.sale_return t ON t.id = ri.return_id
                JOIN pharmacy.sale_batch b ON b.id = ri.sale_batch_id
                JOIN pharmacy.sale_item i ON i.id = b.sale_item_id) x
               JOIN pharmacy.sale s ON s.id = x.sale_id
               JOIN core.facility f ON f.id = x.facility_id
               JOIN pharmacy.drug dr ON dr.id = x.drug_id
               JOIN pharmacy.store st ON st.id = s.store_id
               LEFT JOIN pharmacy.price_setting px ON px.facility_id = x.facility_id",
        facility: "x.facility_id",
        day: "(x.at AT TIME ZONE f.time_zone)::date",
        at: Some("x.at"),
        only: "true",
        dimensions: &[
            DRUG_ITEM,
            &[
                text("drug", "x.drug_name"),
                coded(
                    "sale_kind",
                    "s.kind",
                    "sale.kind",
                    &["otc", "outside_prescription"],
                ),
                coded(
                    "sale_payment",
                    "coalesce(s.method, 'receivable')",
                    "payment.method",
                    METHODS,
                ),
                text("store", "st.name"),
                text("document", "s.number"),
                text("prescriber", "s.prescriber"),
                text(
                    "recorded_by",
                    "(SELECT a.display_name FROM iam.user_account a WHERE a.id = s.sold_by)",
                ),
            ],
        ],
        measures: &[
            measure("quantity", "sum(x.quantity)", Unit::Quantity),
            measure(
                "quantity_returned",
                "-sum(x.quantity) FILTER (WHERE x.quantity < 0)",
                Unit::Quantity,
            ),
            measure("documents", "count(DISTINCT s.id)", Unit::Count),
            measure("sales", "sum(x.sales)", Unit::Money),
            measure(
                "vat",
                "sum(x.sales * px.vat_percent / (100 + px.vat_percent))",
                Unit::Money,
            ),
            cost("cost", "sum(x.cost)"),
            cost("margin", "sum(x.sales) - sum(x.cost)"),
        ],
        audience: Audience::Pharmacy,
        clinical: false,
    },
    Dataset {
        code: "shop_sales",
        // Goods brought back count against the sale, on the day they came back.
        from: "supply.line l
               JOIN supply.document d ON d.id = l.document_id AND d.kind IN ('sale', 'sale_return')
               JOIN supply.shop_sale s ON s.document_id = coalesce(d.source_id, d.id)
               JOIN supply.document o ON o.id = s.document_id
               JOIN supply.item i ON i.id = l.item_id
               JOIN core.facility f ON f.id = l.facility_id
               LEFT JOIN supply.shop_member m ON m.id = s.member_id
               CROSS JOIN LATERAL (SELECT CASE d.kind WHEN 'sale' THEN 1 ELSE -1 END AS sign) x",
        facility: "l.facility_id",
        day: "d.document_date",
        at: Some("d.created_at"),
        only: "true",
        dimensions: &[&[
            text("item", "i.name"),
            text("item_kind", "i.kind"),
            text("buyer", "s.buyer_name"),
            text("member", "m.name"),
            coded(
                "sale_payment",
                "coalesce(s.method, 'receivable')",
                "payment.method",
                METHODS,
            ),
            text("document", "o.number"),
            text("recorded_by", "d.created_by_name"),
        ]],
        measures: &[
            measure("quantity", "sum(x.sign * l.quantity)", Unit::Quantity),
            measure(
                "quantity_returned",
                "sum(l.quantity) FILTER (WHERE x.sign < 0)",
                Unit::Quantity,
            ),
            measure("documents", "count(DISTINCT s.document_id)", Unit::Count),
            measure(
                "sales",
                "sum(x.sign * l.quantity * l.unit_price
                     * (1 - s.discount / nullif(s.items_total, 0)))",
                Unit::Money,
            ),
            cost("cost", "sum(x.sign * l.quantity * l.unit_cost)"),
            cost(
                "margin",
                "sum(x.sign * l.quantity * (l.unit_price
                     * (1 - s.discount / nullif(s.items_total, 0)) - l.unit_cost))",
            ),
        ],
        audience: Audience::Shop,
        clinical: false,
    },
    Dataset {
        code: "stock",
        from: "pharmacy.stock_movement m
               JOIN core.facility f ON f.id = m.facility_id
               JOIN pharmacy.drug dr ON dr.id = m.drug_id
               JOIN pharmacy.store st ON st.id = m.store_id",
        facility: "m.facility_id",
        day: "(m.created_at AT TIME ZONE f.time_zone)::date",
        at: Some("m.created_at"),
        only: "true",
        dimensions: &[DRUG_ITEM, &[
            text("drug", "dr.name"),
            text("store", "st.name"),
            coded(
                "movement",
                "m.kind",
                "movement.kind",
                &["receipt", "transfer_out", "transfer_in", "dispense", "adjustment", "grant", "issue", "disposal", "supplier_return", "visit_use", "patient_return", "sale", "sale_return"],
            ),
            text(
                "recorded_by",
                "(SELECT a.display_name FROM iam.user_account a WHERE a.id = m.created_by)",
            ),
        ]],
        measures: &[
            measure(
                "quantity_in",
                "coalesce(sum(m.quantity) FILTER (WHERE m.quantity > 0), 0)",
                Unit::Quantity,
            ),
            measure(
                "quantity_out",
                "coalesce(-sum(m.quantity) FILTER (WHERE m.quantity < 0), 0)",
                Unit::Quantity,
            ),
            measure("quantity_net", "sum(m.quantity)", Unit::Quantity),
        ],
        audience: Audience::Pharmacy,
        clinical: false,
    },
    Dataset {
        code: "purchases",
        from: "pharmacy.receipt_item ri JOIN pharmacy.receipt rc ON rc.id = ri.receipt_id
               JOIN core.facility f ON f.id = ri.facility_id
               JOIN pharmacy.drug dr ON dr.id = ri.drug_id
               JOIN pharmacy.store st ON st.id = rc.store_id
               LEFT JOIN pharmacy.supplier su ON su.id = rc.supplier_id
               LEFT JOIN pharmacy.price_setting px ON px.facility_id = ri.facility_id",
        facility: "ri.facility_id",
        day: "(rc.received_at AT TIME ZONE f.time_zone)::date",
        at: Some("rc.received_at"),
        only: "true",
        dimensions: &[DRUG_ITEM, &[
            coded(
                "checked",
                "CASE WHEN rc.verified_at IS NULL THEN 'no' ELSE 'yes' END",
                "report.yes_no",
                YES_NO,
            ),
            text("drug", "dr.name"),
            text("supplier", "su.name"),
            text("store", "st.name"),
            text("document", "rc.number"),
        ]],
        measures: &[
            measure("quantity", "sum(ri.quantity)", Unit::Quantity),
            measure("documents", "count(DISTINCT rc.id)", Unit::Count),
            cost("cost", "sum(ri.quantity * ri.unit_cost)"),
            cost(
                "vat",
                "sum(ri.quantity * ri.unit_cost * px.vat_percent / (100 + px.vat_percent))",
            ),
        ],
        audience: Audience::Pharmacy,
        clinical: false,
    },
    Dataset {
        code: "stock_documents",
        from: "pharmacy.stock_document_item i JOIN pharmacy.stock_document d ON d.id = i.document_id
               JOIN core.facility f ON f.id = i.facility_id
               JOIN pharmacy.drug dr ON dr.id = i.drug_id
               JOIN pharmacy.store st ON st.id = d.store_id
               LEFT JOIN core.unit u ON u.id = d.unit_id
               LEFT JOIN pharmacy.receipt rc ON rc.id = d.receipt_id
               LEFT JOIN pharmacy.supplier su ON su.id = rc.supplier_id",
        facility: "i.facility_id",
        day: "(d.created_at AT TIME ZONE f.time_zone)::date",
        at: Some("d.created_at"),
        only: "true",
        dimensions: &[DRUG_ITEM, &[
            coded(
                "document_kind",
                "d.kind",
                "stock_document",
                &["grant", "issue", "disposal", "supplier_return"],
            ),
            text("drug", "dr.name"),
            text("store", "st.name"),
            text("unit", "u.name"),
            text("supplier", "su.name"),
            text("giver", "d.party"),
            text("document", "d.number"),
            text("reason", "d.reason"),
            text(
                "recorded_by",
                "(SELECT a.display_name FROM iam.user_account a WHERE a.id = d.created_by)",
            ),
        ]],
        measures: &[
            measure("quantity", "sum(i.quantity)", Unit::Quantity),
            measure("documents", "count(DISTINCT d.id)", Unit::Count),
            cost("cost", "sum(i.quantity * i.unit_cost)"),
        ],
        audience: Audience::Pharmacy,
        clinical: false,
    },
    Dataset {
        code: "stock_requests",
        from: "pharmacy.stock_request_item i JOIN pharmacy.stock_request q ON q.id = i.request_id
               JOIN core.facility f ON f.id = i.facility_id
               JOIN pharmacy.drug dr ON dr.id = i.drug_id
               JOIN pharmacy.store st ON st.id = q.store_id
               LEFT JOIN pharmacy.store s2 ON s2.id = q.to_store_id
               LEFT JOIN core.unit u ON u.id = q.unit_id",
        facility: "i.facility_id",
        day: "(q.requested_at AT TIME ZONE f.time_zone)::date",
        at: Some("q.requested_at"),
        only: "true",
        dimensions: &[DRUG_ITEM, &[
            text("drug", "dr.name"),
            text("store", "st.name"),
            text("asked_for", "coalesce(u.name, s2.name)"),
            text("document", "q.number"),
            coded(
                "document_status",
                "q.status",
                "stock_request.status",
                &["submitted", "done", "rejected", "cancelled"],
            ),
            coded(
                "urgent",
                "CASE WHEN q.urgent THEN 'yes' ELSE 'no' END",
                "report.yes_no",
                YES_NO,
            ),
            text(
                "recorded_by",
                "(SELECT a.display_name FROM iam.user_account a WHERE a.id = q.requested_by)",
            ),
        ]],
        measures: &[
            measure("quantity", "sum(i.quantity)", Unit::Quantity),
            measure("quantity_approved", "coalesce(sum(i.granted), 0)", Unit::Quantity),
            measure("documents", "count(DISTINCT q.id)", Unit::Count),
        ],
        audience: Audience::Pharmacy,
        clinical: false,
    },
    Dataset {
        code: "income",
        from: of_visit!(
            "billing.invoice_line l JOIN billing.invoice inv ON inv.id = l.invoice_id
             JOIN visit.visit v ON v.id = inv.visit_id
             LEFT JOIN core.tariff ct ON ct.id = l.tariff_id"
        ),
        facility: "l.facility_id",
        day: "(coalesce(inv.paid_at, inv.created_at) AT TIME ZONE f.time_zone)::date",
        at: Some("coalesce(inv.paid_at, inv.created_at)"),
        only: "l.removed_at IS NULL AND inv.status <> 'void'",
        dimensions: &[
            &[
                coded(
                    "line",
                    "l.kind",
                    "line.kind",
                    LINES,
                ),
                text("item", "l.description"),
                text("kptl_code", "ct.kptl_code"),
                // As `TariffCategory::of_line` has it.
                coded(
                    "claim_category",
                    "coalesce(ct.claim_category, CASE
                         WHEN l.kind IN ('registration', 'consultation', 'doctor_visit')
                             THEN 'consultation'
                         WHEN l.kind = 'surgery' THEN 'surgical_procedure'
                         WHEN l.kind IN ('drug', 'laboratory', 'radiology', 'room') THEN l.kind
                         ELSE 'non_surgical_procedure' END)",
                    "claim.tariff",
                    &["non_surgical_procedure", "surgical_procedure", "consultation", "specialist", "nursing", "support", "radiology", "laboratory", "blood", "rehabilitation", "room", "intensive_care", "drug", "chronic_drug", "chemotherapy_drug", "medical_device", "consumable", "equipment_rental"],
                ),
                coded(
                    "invoice_status",
                    "inv.status",
                    "invoice.status",
                    &["open", "paid"],
                ),
                text("invoice", "inv.number"),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("amount", "sum(l.amount)", Unit::Money),
            measure("quantity", "sum(l.quantity)", Unit::Quantity),
            measure("invoices", "count(DISTINCT inv.id)", Unit::Count),
            PATIENTS,
        ],
        audience: Audience::Finance,
        clinical: false,
    },
    Dataset {
        code: "fees",
        from: of_visit!(
            "billing.fee x JOIN billing.invoice_line l ON l.id = x.line_id
             JOIN billing.invoice inv ON inv.id = x.invoice_id
             JOIN visit.visit v ON v.id = inv.visit_id
             JOIN core.tariff ft ON ft.id = l.tariff_id
             LEFT JOIN core.employee fe ON fe.id = x.employee_id"
        ),
        facility: "x.facility_id",
        day: "x.fee_date",
        at: None,
        only: "x.voided_at IS NULL",
        dimensions: &[
            &[
                coded(
                    "fee_part",
                    "x.part",
                    "fee.part",
                    &[
                        "facility",
                        "doctor",
                        "nurse",
                        "anaesthetist",
                        "referral",
                        "consumables",
                        "management",
                        "partner",
                    ],
                ),
                text("earned_by", "fe.full_name"),
                text("tariff", "ft.name"),
                coded("line", "l.kind", "line.kind", LINES),
                coded(
                    "fee_paid",
                    "CASE WHEN x.payment_id IS NULL THEN 'unpaid' ELSE 'paid' END",
                    "fee.status",
                    &["unpaid", "paid"],
                ),
                text("invoice", "inv.number"),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure("amount", "sum(x.amount)", Unit::Money),
            measure("services", "sum(sign(x.amount) * l.quantity)", Unit::Quantity),
            measure("invoices", "count(DISTINCT inv.id)", Unit::Count),
            PATIENTS,
        ],
        audience: Audience::Fees,
        clinical: false,
    },
    Dataset {
        code: "payments",
        from: of_visit!(
            "billing.payment py JOIN billing.invoice inv ON inv.id = py.invoice_id
             JOIN visit.visit v ON v.id = inv.visit_id"
        ),
        facility: "py.facility_id",
        day: "(py.received_at AT TIME ZONE f.time_zone)::date",
        at: Some("py.received_at"),
        only: "inv.status <> 'void'",
        dimensions: &[
            &[
                coded(
                    "method",
                    "py.method",
                    "payment.method",
                    METHODS,
                ),
                text(
                    "recorded_by",
                    "(SELECT a.display_name FROM iam.user_account a WHERE a.id = py.received_by)",
                ),
                text("invoice", "inv.number"),
            ],
            VISIT,
            PATIENT,
        ],
        measures: &[
            measure(
                "amount",
                "sum(py.amount - py.deposit_amount - py.receivable_amount)",
                Unit::Money,
            ),
            measure("from_deposit", "sum(py.deposit_amount)", Unit::Money),
            measure("owed", "sum(py.receivable_amount)", Unit::Money),
            measure("payments", "count(*)", Unit::Count),
            PATIENTS,
        ],
        audience: Audience::Finance,
        clinical: false,
    },
    Dataset {
        code: "cash",
        from: "billing.cash_event e JOIN core.facility f ON f.id = e.facility_id
               JOIN iam.user_account a ON a.id = e.user_id",
        facility: "e.facility_id",
        day: "(e.at AT TIME ZONE f.time_zone)::date",
        at: Some("e.at"),
        only: "e.method <> 'bpjs'",
        dimensions: &[&[
            coded(
                "cash_source",
                "e.source",
                "cash.source",
                &["invoice", "deposit", "receivable", "payable", "cash_book", "drug_sale", "shop_sale"],
            ),
            coded("method", "e.method", "payment.method", METHODS),
            text("recorded_by", "a.display_name"),
            text("document", "e.number"),
        ]],
        measures: &[
            measure("amount", "sum(e.amount)", Unit::Money),
            measure("payments", "count(*)", Unit::Count),
        ],
        audience: Audience::Finance,
        clinical: false,
    },
    Dataset {
        code: "receivables",
        from: "billing.receivable r JOIN core.facility f ON f.id = r.facility_id
               LEFT JOIN patient.patient p ON p.id = r.patient_id
               LEFT JOIN billing.guarantor g ON g.id = r.guarantor_id
               LEFT JOIN billing.invoice inv ON inv.id = r.invoice_id
               LEFT JOIN visit.visit v ON v.id = inv.visit_id
               LEFT JOIN core.unit u ON u.id = v.unit_id
               LEFT JOIN inpatient.admission ad ON ad.visit_id = v.id",
        facility: "r.facility_id",
        day: "r.issued_on",
        at: None,
        only: "r.status <> 'void'",
        dimensions: &[&[
            coded(
                "receivable_kind",
                "r.kind",
                "receivable.kind",
                &["invoice", "service", "loan", "drug_sale", "shop_sale"],
            ),
            coded(
                "debtor",
                "r.debtor",
                "receivable.debtor",
                &["patient", "guarantor", "bpjs", "person"],
            ),
            text("guarantor", "g.name"),
            Dimension {
                code: "debtor_name",
                sql: "CASE r.debtor WHEN 'bpjs' THEN 'BPJS Kesehatan' WHEN 'guarantor' THEN g.name
                      WHEN 'patient' THEN p.mrn || ' ' || p.full_name ELSE r.person_name END",
                labels: None,
                values: &[],
                personal: true,
            },
            coded(
                "receivable_status",
                "r.status",
                "receivable.status",
                &["open", "settled"],
            ),
            coded(
                "overdue",
                "CASE WHEN r.status <> 'open' THEN 'settled'
                      WHEN r.due_on >= current_date THEN 'not_due'
                      WHEN r.due_on >= current_date - 30 THEN 'd30'
                      WHEN r.due_on >= current_date - 90 THEN 'd90' ELSE 'older' END",
                "receivable.overdue",
                &["not_due", "d30", "d90", "older", "settled"],
            ),
            coded(
                "care",
                "CASE WHEN v.id IS NULL THEN NULL WHEN ad.visit_id IS NOT NULL THEN 'inpatient'
                      WHEN u.kind = 'emergency' THEN 'emergency' ELSE 'outpatient' END",
                "unit.kind",
                &["outpatient", "emergency", "inpatient"],
            ),
            text("unit", "u.name"),
            text("receivable_category", "r.category"),
            text("document", "r.number"),
            text("invoice", "inv.number"),
        ]],
        measures: &[
            measure("receivables", "count(*)", Unit::Count),
            measure("amount", "sum(r.amount)", Unit::Money),
            measure("settled", "sum(r.settled)", Unit::Money),
            measure("outstanding", "sum(r.amount - r.settled)", Unit::Money),
        ],
        audience: Audience::Receivables,
        clinical: false,
    },
    Dataset {
        code: "payables",
        from: "finance.payable y JOIN core.facility f ON f.id = y.facility_id
               LEFT JOIN pharmacy.supplier s ON s.id = y.supplier_id
               LEFT JOIN finance.creditor k ON k.id = y.creditor_id
               LEFT JOIN finance.lodging l ON l.id = y.lodging_id",
        facility: "y.facility_id",
        day: "y.issued_on",
        at: None,
        only: "y.status <> 'void'",
        dimensions: &[&[
            coded(
                "payable_kind",
                "y.kind",
                "payable.kind",
                &["purchase", "loan", "expense"],
            ),
            coded("logistics", "y.domain", "supply.domain", DOMAINS),
            text("owed_to", "coalesce(s.name, k.name)"),
            coded(
                "payable_status",
                "y.status",
                "receivable.status",
                &["open", "settled"],
            ),
            coded(
                "overdue",
                "CASE WHEN y.status <> 'open' THEN 'settled'
                      WHEN y.due_on >= current_date THEN 'not_due'
                      WHEN y.due_on >= current_date - 30 THEN 'd30'
                      WHEN y.due_on >= current_date - 90 THEN 'd90' ELSE 'older' END",
                "receivable.overdue",
                &["not_due", "d30", "d90", "older", "settled"],
            ),
            coded(
                "invoice_state",
                "coalesce(l.status, 'none')",
                "payable.invoice",
                &["none", "lodged", "validated"],
            ),
            text("supplier_invoice", "y.invoice_no"),
            text("document", "y.number"),
        ]],
        measures: &[
            measure("payables", "count(*)", Unit::Count),
            measure("amount", "sum(y.amount)", Unit::Money),
            measure("settled", "sum(y.settled)", Unit::Money),
            measure("outstanding", "sum(y.amount - y.settled)", Unit::Money),
        ],
        audience: Audience::Payables,
        clinical: false,
    },
    Dataset {
        code: "payable_payments",
        from: "finance.payable_payment m JOIN core.facility f ON f.id = m.facility_id
               JOIN finance.payable y ON y.id = m.payable_id
               JOIN iam.user_account a ON a.id = m.paid_by
               LEFT JOIN pharmacy.supplier s ON s.id = y.supplier_id
               LEFT JOIN finance.creditor k ON k.id = y.creditor_id
               LEFT JOIN finance.account c ON c.id = m.account_id",
        facility: "m.facility_id",
        day: "m.paid_on",
        at: None,
        only: "true",
        dimensions: &[&[
            coded(
                "payable_kind",
                "y.kind",
                "payable.kind",
                &["purchase", "loan", "expense"],
            ),
            coded("logistics", "y.domain", "supply.domain", DOMAINS),
            text("owed_to", "coalesce(s.name, k.name)"),
            coded("method", "m.method", "payment.method", &["cash", "transfer"]),
            text("account", "c.name"),
            text("recorded_by", "a.display_name"),
            text("supplier_invoice", "y.invoice_no"),
            text("document", "m.number"),
        ]],
        measures: &[
            measure("amount", "sum(m.amount)", Unit::Money),
            measure("deduction", "sum(m.deduction)", Unit::Money),
            measure("payments", "count(*)", Unit::Count),
        ],
        audience: Audience::Payables,
        clinical: false,
    },
    Dataset {
        code: "cash_book",
        from: "finance.cash_entry e JOIN core.facility f ON f.id = e.facility_id
               JOIN finance.cash_category k ON k.id = e.category_id
               JOIN iam.user_account a ON a.id = e.created_by
               LEFT JOIN finance.account c ON c.id = e.account_id",
        facility: "e.facility_id",
        day: "e.entry_date",
        at: None,
        only: "e.voided_at IS NULL",
        dimensions: &[&[
            coded("cash_kind", "e.kind", "cash.kind", &["income", "expense"]),
            text("cash_category", "k.name"),
            coded("method", "e.method", "payment.method", &["cash", "transfer"]),
            text("account", "c.name"),
            text("recorded_by", "a.display_name"),
            text("document", "e.number"),
        ]],
        measures: &[
            measure("amount", "sum(e.amount)", Unit::Money),
            measure("entries", "count(*)", Unit::Count),
        ],
        audience: Audience::Finance,
        clinical: false,
    },
    Dataset {
        code: "cost_requests",
        from: "finance.cost_request q JOIN core.facility f ON f.id = q.facility_id
               JOIN iam.user_account a ON a.id = q.created_by
               LEFT JOIN core.unit u ON u.id = q.unit_id",
        facility: "q.facility_id",
        day: "(q.created_at AT TIME ZONE f.time_zone)::date",
        at: Some("q.created_at"),
        only: "true",
        dimensions: &[&[
            coded(
                "request_status",
                "q.status",
                "cost_request.status",
                &["submitted", "approved", "rejected", "paid", "cancelled"],
            ),
            coded(
                "urgency",
                "q.urgency",
                "cost_request.urgency",
                &["normal", "urgent", "emergency"],
            ),
            text("unit", "u.name"),
            text("recorded_by", "a.display_name"),
            text("document", "q.number"),
        ]],
        measures: &[
            measure("requests", "count(*)", Unit::Count),
            measure("amount", "sum(q.amount)", Unit::Money),
            measure("approved", "sum(q.approved_amount)", Unit::Money),
        ],
        audience: Audience::Finance,
        clinical: false,
    },
    Dataset {
        code: "supplies",
        from: "supply.movement m JOIN supply.document d ON d.id = m.document_id
               JOIN core.facility f ON f.id = m.facility_id
               JOIN supply.item i ON i.id = m.item_id
               LEFT JOIN pharmacy.drug g ON false
               LEFT JOIN core.unit u ON u.id = d.unit_id
               LEFT JOIN pharmacy.supplier su ON su.id = d.supplier_id",
        facility: "m.facility_id",
        day: "(m.created_at AT TIME ZONE f.time_zone)::date",
        at: Some("m.created_at"),
        only: "true",
        dimensions: &[&[coded(
                "logistics",
                "d.domain",
                "supply.domain",
                &["general", "kitchen", "asset", "pharmacy", "shop"],
            ),
            coded("document_kind", "d.kind", "supply.kind", &[
                    "request",
                    "proposal",
                    "order",
                    "receipt",
                    "grant",
                    "issue",
                    "supplier_return",
                    "disposal",
                    "count",
                    "sale",
                    "sale_return",
                ]),
            text("item", "coalesce(i.name, g.name)"),
            text("item_kind", "i.kind"),
            text("unit", "u.name"),
            text("supplier", "su.name"),
            text("document", "d.number"),]],
        measures: &[
            measure(
                "quantity_in",
                "coalesce(sum(m.quantity) FILTER (WHERE m.quantity > 0), 0)",
                Unit::Quantity,
            ),
            measure(
                "quantity_out",
                "coalesce(-sum(m.quantity) FILTER (WHERE m.quantity < 0), 0)",
                Unit::Quantity,
            ),
            measure("quantity_net", "sum(m.quantity)", Unit::Quantity),
            measure("value", "sum(abs(m.quantity) * m.unit_cost)", Unit::Money),
            measure("documents", "count(DISTINCT d.id)", Unit::Count),
        ],
        audience: Audience::Supplies,
        clinical: false,
    },
    Dataset {
        code: "supply_documents",
        from: "supply.line l JOIN supply.document d ON d.id = l.document_id
               JOIN core.facility f ON f.id = l.facility_id
               LEFT JOIN supply.item i ON i.id = l.item_id
               LEFT JOIN pharmacy.drug g ON g.id = l.drug_id
               LEFT JOIN core.unit u ON u.id = d.unit_id
               LEFT JOIN pharmacy.supplier su ON su.id = d.supplier_id",
        facility: "l.facility_id",
        day: "d.document_date",
        at: Some("d.created_at"),
        only: "true",
        dimensions: &[&[coded(
                "logistics",
                "d.domain",
                "supply.domain",
                &["general", "kitchen", "asset", "pharmacy", "shop"],
            ),
            coded("document_kind", "d.kind", "supply.kind", &[
                    "request",
                    "proposal",
                    "order",
                    "receipt",
                    "grant",
                    "issue",
                    "supplier_return",
                    "disposal",
                    "count",
                    "sale",
                    "sale_return",
                ]),
            text("item", "coalesce(i.name, g.name)"),
            text("item_kind", "i.kind"),
            text("unit", "u.name"),
            text("supplier", "su.name"),
            text("document", "d.number"),
            coded(
                "document_status",
                "d.status",
                "supply.status",
                &["submitted", "approved", "open", "done", "rejected", "cancelled"],
            ),
            coded(
                "urgent",
                "CASE WHEN d.urgent THEN 'yes' ELSE 'no' END",
                "report.yes_no",
                YES_NO,
            ),
            text("recorded_by", "d.created_by_name"),
        ]],
        measures: &[
            measure("quantity", "sum(l.quantity)", Unit::Quantity),
            measure(
                "quantity_approved",
                "sum(coalesce(l.approved, l.quantity))",
                Unit::Quantity,
            ),
            measure(
                "value",
                "sum(coalesce(l.approved, l.quantity) * l.unit_cost)",
                Unit::Money,
            ),
            measure("documents", "count(DISTINCT d.id)", Unit::Count),
        ],
        audience: Audience::Supplies,
        clinical: false,
    },
    Dataset {
        code: "blood_donations",
        from: "blood.donation d JOIN blood.donor r ON r.id = d.donor_id",
        facility: "d.facility_id",
        day: "d.donated_on",
        at: None,
        only: "true",
        dimensions: &[&[
            coded("blood_group", "r.blood_group", "blood.group", &["a", "b", "ab", "o"]),
            coded("rhesus", "r.rhesus", "blood.rhesus", &["positive", "negative"]),
            coded("sex", "r.sex", "sex", &["male", "female"]),
            coded("donation_kind", "d.kind", "blood.donation", &["voluntary", "replacement", "autologous"]),
            coded("donation_status", "d.status", "blood.status", &["collected", "cleared", "separated", "rejected"]),
            coded("bag_kind", "d.bag_kind", "blood.bag_kind", &["single", "double", "triple", "quadruple"]),
            text("place", "d.place"),
        ]],
        measures: &[
            measure("donations", "count(*)", Unit::Count),
            measure("donors", "count(DISTINCT d.donor_id)", Unit::Count),
            measure("volume_ml", "sum(d.volume_ml)", Unit::Quantity),
        ],
        audience: Audience::Blood,
        clinical: false,
    },
    Dataset {
        code: "blood_bags",
        from: "blood.bag b JOIN blood.component c ON c.id = b.component_id",
        facility: "b.facility_id",
        day: "b.collected_on",
        at: None,
        only: "true",
        dimensions: &[&[
            text("blood_component", "c.name"),
            coded("blood_group", "b.blood_group", "blood.group", &["a", "b", "ab", "o"]),
            coded("rhesus", "b.rhesus", "blood.rhesus", &["positive", "negative"]),
            text("blood_source", "b.source"),
            coded("bag_status", "b.status", "blood.bag", &["available", "issued", "discarded"]),
            text("discard_reason", "b.discard_reason"),
        ]],
        measures: &[measure("bags", "count(*)", Unit::Count)],
        audience: Audience::Blood,
        clinical: false,
    },
    Dataset {
        code: "blood_issues",
        from: "blood.bag b JOIN blood.issue i ON i.id = b.issue_id
               JOIN blood.component c ON c.id = b.component_id
               JOIN core.facility f ON f.id = i.facility_id
               LEFT JOIN visit.visit v ON v.id = i.visit_id
               LEFT JOIN core.unit u ON u.id = v.unit_id",
        facility: "i.facility_id",
        day: "(i.issued_at AT TIME ZONE f.time_zone)::date",
        at: Some("i.issued_at"),
        only: "i.voided_at IS NULL",
        dimensions: &[&[
            text("blood_component", "c.name"),
            coded("blood_group", "b.blood_group", "blood.group", &["a", "b", "ab", "o"]),
            coded("rhesus", "b.rhesus", "blood.rhesus", &["positive", "negative"]),
            text("unit", "u.name"),
            text("destination", "i.destination"),
            text("blood_source", "b.source"),
        ]],
        measures: &[
            measure("bags", "count(*)", Unit::Count),
            measure("value", "sum(b.price)", Unit::Money),
        ],
        audience: Audience::Blood,
        clinical: false,
    },
    Dataset {
        code: "env_samples",
        from: "envlab.request r JOIN envlab.customer c ON c.id = r.customer_id
               JOIN envlab.sample_kind k ON k.id = r.sample_kind_id
               LEFT JOIN envlab.payment p ON p.request_id = r.id AND p.voided_at IS NULL",
        facility: "r.facility_id",
        day: "r.received_on",
        at: None,
        only: "true",
        dimensions: &[&[
            text("customer", "c.name"),
            text("sample_kind", "k.name"),coded("env_status", "r.status", "envlab.status", &["received", "testing", "verified", "released", "refused"]),
            coded("env_paid", "CASE WHEN p.id IS NULL THEN 'no' ELSE 'yes' END", "report.yes_no", YES_NO),
        ]],
        measures: &[measure("samples", "count(*)", Unit::Count), measure("value", "sum(r.total)", Unit::Money)],
        audience: Audience::EnvironmentLab,
        clinical: false,
    },
    Dataset {
        code: "env_tests",
        from: "envlab.test t JOIN envlab.request r ON r.id = t.request_id JOIN envlab.customer c ON c.id = r.customer_id
               JOIN envlab.sample_kind k ON k.id = r.sample_kind_id",
        facility: "t.facility_id",
        day: "r.received_on",
        at: None,
        only: "true",
        dimensions: &[&[
            text("customer", "c.name"),
            text("sample_kind", "k.name"),
            text("env_parameter", "t.name"),
            coded("env_category", "t.category", "envlab.category", &["physics", "chemistry", "microbiology"]),
            coded("env_status", "r.status", "envlab.status", &["received", "testing", "verified", "released", "refused"]),
            coded("meets_standard", "CASE WHEN t.meets THEN 'yes' WHEN NOT t.meets THEN 'no' END", "report.yes_no", YES_NO),
        ]],
        measures: &[measure("tests", "count(*)", Unit::Count), measure("samples", "count(DISTINCT t.request_id)", Unit::Count), measure("value", "sum(t.price)", Unit::Money)],
        audience: Audience::EnvironmentLab,
        clinical: false,
    },
    Dataset {
        code: "env_payments",
        from: "envlab.payment p JOIN envlab.request r ON r.id = p.request_id AND p.voided_at IS NULL JOIN envlab.customer c ON c.id = r.customer_id
               JOIN envlab.sample_kind k ON k.id = r.sample_kind_id",
        facility: "p.facility_id",
        day: "p.paid_on",
        at: None,
        only: "true",
        dimensions: &[&[
            text("customer", "c.name"),
            text("sample_kind", "k.name"),
            coded("pay_method", "p.method", "payment.method", &["cash", "transfer"]),
        ]],
        measures: &[measure("samples", "count(*)", Unit::Count), measure("value", "sum(p.amount)", Unit::Money)],
        audience: Audience::EnvironmentLab,
        clinical: false,
    },
    Dataset {
        code: "parking",
        from: "office.parking_stay s JOIN core.facility f ON f.id = s.facility_id
               JOIN office.parking_rate r ON r.id = s.rate_id
               JOIN iam.user_account u ON u.id = s.left_by",
        facility: "s.facility_id",
        day: "(s.left_at AT TIME ZONE f.time_zone)::date",
        at: Some("s.left_at"),
        only: "true",
        dimensions: &[&[
            text("parking_rate", "r.name"),
            text("officer", "u.display_name"),
        ]],
        measures: &[
            measure("vehicles", "count(*)", Unit::Count),
            measure("value", "sum(s.amount)", Unit::Money),
        ],
        audience: Audience::Parking,
        clinical: false,
    },
    Dataset {
        code: "library_loans",
        from: "library.loan l
               JOIN core.facility f ON f.id = l.facility_id
               JOIN library.copy k ON k.id = l.copy_id
               JOIN library.title t ON t.id = k.title_id
               JOIN library.member m ON m.id = l.member_id
               LEFT JOIN LATERAL (
                   SELECT sum(x.amount) AS fined,
                          sum(x.amount) FILTER (WHERE x.paid_at IS NOT NULL) AS paid
                   FROM library.fine x WHERE x.loan_id = l.id) n ON true",
        facility: "l.facility_id",
        day: "l.lent_on",
        at: None,
        only: "true",
        dimensions: &[&[
            text("library_title", "t.name"),
            text("library_category", "t.category"),
            coded(
                "library_kind",
                "t.kind",
                "library.kind",
                &["book", "journal", "disc", "video", "research", "ebook", "other"],
            ),
            coded(
                "library_member_kind",
                "m.kind",
                "library.member",
                &["employee", "patient", "public"],
            ),
            text("library_member", "m.name"),
        ]],
        measures: &[
            measure("loans", "count(*)", Unit::Count),
            measure(
                "not_returned",
                "count(*) FILTER (WHERE l.returned_on IS NULL)",
                Unit::Count,
            ),
            measure(
                "returned_late",
                "count(*) FILTER (WHERE coalesce(l.returned_on,
                     (now() AT TIME ZONE f.time_zone)::date) > l.due_on)",
                Unit::Count,
            ),
            measure("fined", "sum(n.fined)", Unit::Money),
            measure("fines_paid", "sum(n.paid)", Unit::Money),
        ],
        audience: Audience::Library,
        clinical: false,
    },
    Dataset {
        code: "assets",
        from: "asset.asset a JOIN core.facility f ON f.id = a.facility_id
               LEFT JOIN core.unit u ON u.id = a.unit_id
               LEFT JOIN pharmacy.supplier su ON su.id = a.supplier_id",
        facility: "a.facility_id",
        day: "coalesce(a.acquired_on, (a.created_at AT TIME ZONE f.time_zone)::date)",
        at: None,
        only: "true",
        dimensions: &[&[coded(
                "asset_kind",
                "a.kind",
                "asset.kind",
                &["medical", "instrument_set", "office", "computer", "furniture", "vehicle", "building", "other"],
            ),
            text("asset", "a.number || ' ' || a.name"),
            text("item_kind", "a.category"),
            text("brand", "a.brand"),
            text("maker", "a.maker"),
            text("unit", "u.name"),
            text("place", "a.place"),
            text("supplier", "su.name"),
            coded(
                "asset_source",
                "a.source",
                "asset.source",
                &["purchase", "grant", "other"],
            ),
            coded(
                "asset_status",
                "a.status",
                "asset.status",
                &["in_use", "stored", "lent", "retired"],
            ),
            coded(
                "asset_condition",
                "a.condition",
                "asset.condition",
                &["good", "minor_damage", "broken"],
            ),
        ]],
        measures: &[
            measure("pieces", "count(*)", Unit::Count),
            measure("value", "sum(a.price)", Unit::Money),
        ],
        audience: Audience::Assets,
        clinical: false,
    },
    Dataset {
        code: "asset_work",
        from: "asset.work w JOIN core.facility f ON f.id = w.facility_id
               LEFT JOIN asset.asset a ON a.id = w.asset_id
               LEFT JOIN core.unit u ON u.id = w.unit_id",
        facility: "w.facility_id",
        day: "(w.requested_at AT TIME ZONE f.time_zone)::date",
        at: Some("w.requested_at"),
        only: "true",
        dimensions: &[&[coded(
                "asset_kind",
                "a.kind",
                "asset.kind",
                &["medical", "instrument_set", "office", "computer", "furniture", "vehicle", "building", "other"],
            ),
            text("asset", "a.number || ' ' || a.name"),
            text("item_kind", "a.category"),
            text("brand", "a.brand"),
            text("maker", "a.maker"),
            text("unit", "u.name"),
            coded(
                "work_kind",
                "w.kind",
                "asset.work_kind",
                &["repair", "maintenance", "calibration", "sterilization"],
            ),
            text("subject", "coalesce(a.name, w.subject)"),
            coded(
                "work_status",
                "w.status",
                "asset.work_status",
                &["requested", "in_progress", "done", "not_possible", "cancelled"],
            ),
            coded(
                "outside",
                "CASE WHEN w.outside THEN 'yes' WHEN NOT w.outside THEN 'no' END",
                "report.yes_no",
                YES_NO,
            ),
            text("done_by", "w.done_by"),
            coded(
                "urgent",
                "CASE WHEN w.urgent THEN 'yes' ELSE 'no' END",
                "report.yes_no",
                YES_NO,
            ),
        ]],
        measures: &[
            measure("jobs", "count(*)", Unit::Count),
            measure("value", "sum(w.cost)", Unit::Money),
            JOB_WAIT[0],
            JOB_WAIT[1],
            JOB[0],
            JOB[1],
            JOB[2],
        ],
        audience: Audience::Assets,
        clinical: false,
    },
    Dataset {
        code: "meals",
        from: of_stay!(
            "nutrition.meal me JOIN visit.visit v ON v.id = me.visit_id
             LEFT JOIN nutrition.diet di ON di.id = me.diet_id"
        ),
        facility: "me.facility_id",
        day: "me.day",
        at: None,
        only: "true",
        dimensions: &[
            &[
                text("diet", "di.name"),
                coded(
                    "diet_kind",
                    "di.kind",
                    "diet.kind",
                    &["regular", "soft", "liquid", "therapeutic", "nil_by_mouth"],
                ),
                coded("meal", "me.meal", "meal", &["breakfast", "lunch", "dinner"]),
                coded(
                    "meal_status",
                    "me.status",
                    "meal.status",
                    &["served", "refused", "not_served"],
                ),
                coded(
                    "intake",
                    "me.intake",
                    "meal.intake",
                    &["none", "quarter", "half", "three_quarters", "all"],
                ),
            ],
            STAY,
            PATIENT,
        ],
        measures: &[measure("meals", "count(*)", Unit::Count), PATIENTS],
        audience: Audience::Statistics,
        clinical: true,
    },
];

pub fn dataset(code: &str) -> Option<&'static Dataset> {
    DATASETS.iter().find(|d| d.code == code)
}

impl Dataset {
    pub fn dimensions(&self) -> impl Iterator<Item = &'static Dimension> + use<> {
        self.dimensions.iter().flat_map(|d| d.iter())
    }

    pub fn dimension(&self, code: &str) -> Option<&'static Dimension> {
        self.dimensions().find(|d| d.code == code)
    }

    pub fn measure(&self, code: &str) -> Option<&'static Measure> {
        self.measures.iter().find(|m| m.code == code)
    }

    pub fn periods(&self) -> impl Iterator<Item = &'static str> + use<> {
        let timed = self.at.is_some();
        PERIODS
            .iter()
            .copied()
            .filter(move |p| timed || *p != "hour")
    }

    /// The SQL of a dimension or period, if the dataset has it.
    fn expression(&self, code: &str) -> Option<String> {
        if let Some(d) = self.dimension(code) {
            return Some(d.sql.to_owned());
        }
        let day = self.day;
        Some(match code {
            "day" => format!("to_char({day}, 'YYYY-MM-DD')"),
            "month" => format!("to_char({day}, 'YYYY-MM')"),
            "year" => format!("to_char({day}, 'YYYY')"),
            "weekday" => format!("extract(isodow FROM {day})::int::text"),
            "hour" => format!("to_char({} AT TIME ZONE f.time_zone, 'HH24')", self.at?),
            _ => return None,
        })
    }
}

/// How long the database may work on one report.
const TIMEOUT: &str = "SET LOCAL statement_timeout = '30s'";
/// `query_canceled`, which is what a timeout reports.
const CANCELED: &str = "57014";

/// What to count. Every name must be known to the dataset.
#[derive(Debug)]
pub struct Request<'a> {
    pub dataset: &'static Dataset,
    pub from: Date,
    pub to: Date,
    pub rows: &'a [String],
    pub column: Option<&'a str>,
    pub measures: &'a [&'static Measure],
    /// Only records with one of these values; `None` for not recorded.
    pub filters: &'a [(String, Vec<Option<String>>)],
    /// Most groups to read.
    pub limit: i64,
}

/// One group with its measures. A dimension it is a total over is `None`.
#[derive(Debug, Clone)]
pub struct Cell {
    /// The values of the rows, unless this is a total over all rows.
    pub row: Option<Vec<Option<String>>>,
    /// The value of the column, unless this is a total over all columns.
    pub column: Option<Option<String>>,
    pub values: Vec<Option<f64>>,
}

/// Counts, with the totals of rows, columns and everything worked out by
/// the database, so that averages and distinct patients are right there too.
/// `None` when it takes too long. Run it in a transaction of its own.
pub async fn count(
    c: &mut PgConnection,
    facility_id: Uuid,
    r: &Request<'_>,
) -> sqlx::Result<Option<Vec<Cell>>> {
    sqlx::query(TIMEOUT).execute(&mut *c).await?;
    let expression = |code: &str| {
        r.dataset
            .expression(code)
            .ok_or_else(|| sqlx::Error::ColumnNotFound(code.to_owned()))
    };
    let mut q = QueryBuilder::<Postgres>::new("SELECT ");
    // Groups are formed over the expressions themselves, because the
    // measures read the records behind them.
    let keys: Vec<String> = r
        .rows
        .iter()
        .map(|code| expression(code))
        .collect::<Result<_, _>>()?;
    let column = r.column.map(expression).transpose()?;
    for (n, k) in keys.iter().enumerate() {
        q.push(format!("({k})::text AS r{n}, "));
    }
    let first = keys.first();
    match first {
        Some(k) => q.push(format!("grouping({k}) AS all_rows, ")),
        None => q.push("0 AS all_rows, "),
    };
    match &column {
        Some(k) => q.push(format!("({k})::text AS col, grouping({k}) AS all_columns")),
        None => q.push("NULL::text AS col, 1 AS all_columns"),
    };
    for (n, m) in r.measures.iter().enumerate() {
        q.push(format!(", ({})::float8 AS m{n}", m.sql));
    }
    q.push(format!(
        " FROM {} WHERE {} = ",
        r.dataset.from, r.dataset.facility
    ));
    q.push_bind(facility_id);
    q.push(format!(
        " AND ({}) AND {} BETWEEN ",
        r.dataset.only, r.dataset.day
    ));
    q.push_bind(r.from);
    q.push(" AND ");
    q.push_bind(r.to);
    for (code, values) in r.filters {
        let e = expression(code)?;
        let given: Vec<String> = values.iter().flatten().cloned().collect();
        q.push(format!(" AND (({e})::text = ANY("));
        q.push_bind(given);
        q.push(")");
        if values.iter().any(Option::is_none) {
            q.push(format!(" OR ({e}) IS NULL"));
        }
        q.push(")");
    }
    let rows = keys.join(", ");
    q.push(match (&column, keys.is_empty()) {
        (Some(col), false) => {
            format!(" GROUP BY GROUPING SETS (({rows}, {col}), ({rows}), ({col}), ())")
        }
        (Some(col), true) => format!(" GROUP BY GROUPING SETS (({col}), ())"),
        (None, false) => format!(" GROUP BY GROUPING SETS (({rows}), ())"),
        (None, true) => String::new(),
    });
    q.push(" LIMIT ");
    q.push_bind(r.limit);
    let found = match q.build().fetch_all(c).await {
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some(CANCELED) => return Ok(None),
        other => other?,
    };
    found
        .iter()
        .map(|row| {
            let all_rows: i32 = row.try_get("all_rows")?;
            let all_columns: i32 = row.try_get("all_columns")?;
            Ok(Cell {
                row: if all_rows == 1 {
                    None
                } else {
                    Some(
                        (0..r.rows.len())
                            .map(|n| row.try_get(format!("r{n}").as_str()))
                            .collect::<Result<_, _>>()?,
                    )
                },
                column: if all_columns == 1 {
                    None
                } else {
                    Some(row.try_get("col")?)
                },
                values: (0..r.measures.len())
                    .map(|n| row.try_get(format!("m{n}").as_str()))
                    .collect::<Result<_, _>>()?,
            })
        })
        .collect::<sqlx::Result<_>>()
        .map(Some)
}
