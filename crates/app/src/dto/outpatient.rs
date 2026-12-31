// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shapes for patients, practice schedules and outpatient visits.

use rosela_domain::patient::{
    Disability, Education, Force, ForceStatus, MaritalStatus, NikAbsentReason, Religion, Sex,
};
use rosela_domain::visit::{Payer, VisitSource, VisitStatus};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, Time};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Calendar dates as `YYYY-MM-DD`.
pub mod iso_date {
    use serde::{Deserialize, Deserializer, Serializer};
    use time::Date;
    use time::macros::format_description;

    const FORMAT: &[time::format_description::FormatItem<'static>] =
        format_description!("[year]-[month]-[day]");

    pub fn serialize<S: Serializer>(d: &Date, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&d.format(FORMAT).map_err(serde::ser::Error::custom)?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        let text = String::deserialize(d)?;
        Date::parse(&text, FORMAT).map_err(serde::de::Error::custom)
    }

    pub fn parse(text: &str) -> Option<Date> {
        Date::parse(text, FORMAT).ok()
    }

    pub mod option {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::Date;

        pub fn serialize<S: Serializer>(d: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
            match d {
                Some(d) => super::serialize(d, s),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Date>, D::Error> {
            match Option::<String>::deserialize(d)? {
                None => Ok(None),
                Some(t) if t.is_empty() => Ok(None),
                Some(t) => super::parse(&t)
                    .map(Some)
                    .ok_or_else(|| serde::de::Error::custom("expected YYYY-MM-DD")),
            }
        }
    }
}

/// Clock times as `HH:MM`.
pub mod hh_mm {
    use serde::{Deserialize, Deserializer, Serializer};
    use time::Time;
    use time::macros::format_description;

    const FORMAT: &[time::format_description::FormatItem<'static>] =
        format_description!("[hour]:[minute]");

    pub fn serialize<S: Serializer>(t: &Time, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&t.format(FORMAT).map_err(serde::ser::Error::custom)?)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Time, D::Error> {
        let text = String::deserialize(d)?;
        Time::parse(&text, FORMAT).map_err(serde::de::Error::custom)
    }
}

// ----- practice schedules ----------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct Schedule {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    /// ISO weekday: 1 is Monday, 7 is Sunday.
    pub weekday: i16,
    #[schema(value_type = String, example = "08:00")]
    #[serde(with = "hh_mm")]
    pub starts_at: Time,
    #[schema(value_type = String, example = "12:00")]
    #[serde(with = "hh_mm")]
    pub ends_at: Time,
    /// Patients per session; absent means no limit.
    pub quota: Option<i32>,
    pub is_active: bool,
    /// False when the practitioner was deactivated: the schedule is not bookable.
    pub employee_active: bool,
    /// Visits already registered on this schedule for the day asked about
    /// (today by default).
    pub booked: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewSchedule {
    pub unit_id: Uuid,
    pub employee_id: Uuid,
    pub weekday: i16,
    #[schema(value_type = String, example = "08:00")]
    #[serde(with = "hh_mm")]
    pub starts_at: Time,
    #[schema(value_type = String, example = "12:00")]
    #[serde(with = "hh_mm")]
    pub ends_at: Time,
    #[serde(default)]
    pub quota: Option<i32>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ScheduleActive {
    pub is_active: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ScheduleQuery {
    /// Only schedules of today's weekday, counting today's visits.
    #[serde(default)]
    pub today: bool,
    /// The same for another day.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub day: Option<Date>,
}

// ----- patients --------------------------------------------------------------

/// What registration staff fill in. Identity follows Permenkes 24/2022
/// article 14: a NIK, or the reason there is none.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PatientInput {
    pub nik: Option<String>,
    pub nik_absent_reason: Option<NikAbsentReason>,
    /// Passport number of a foreign national.
    #[serde(default)]
    pub other_identifier: Option<String>,
    pub full_name: String,
    #[serde(default)]
    pub birth_place: Option<String>,
    #[schema(value_type = String, format = Date, example = "1972-03-14")]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub sex: Sex,
    #[serde(default)]
    pub religion: Option<Religion>,
    #[serde(default)]
    pub occupation: Option<String>,
    #[serde(default)]
    pub education: Option<Education>,
    #[serde(default)]
    pub marital_status: Option<MaritalStatus>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub village: Option<String>,
    #[serde(default)]
    pub district: Option<String>,
    #[serde(default)]
    pub regency: Option<String>,
    #[serde(default)]
    pub province: Option<String>,
    #[serde(default)]
    pub mother_name: Option<String>,
    #[serde(default)]
    pub emergency_name: Option<String>,
    #[serde(default)]
    pub emergency_phone: Option<String>,
}

/// What a facility may record about a patient beyond the identity.
#[derive(Debug, Default, Clone, Serialize, Deserialize, ToSchema)]
pub struct PatientDetails {
    #[serde(default)]
    pub ethnicity: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub disabilities: Vec<Disability>,
    /// The company or institution the patient belongs to.
    #[serde(default)]
    pub employer: Option<String>,
    #[serde(default)]
    pub force: Option<Force>,
    /// Needed with a force, and only then.
    #[serde(default)]
    pub force_status: Option<ForceStatus>,
    #[serde(default)]
    pub force_grade: Option<String>,
    #[serde(default)]
    pub force_rank: Option<String>,
    #[serde(default)]
    pub force_unit: Option<String>,
    #[serde(default)]
    pub force_position: Option<String>,
    /// Shown to whoever registers or treats the patient.
    #[serde(default)]
    pub note: Option<String>,
}

/// What was typed before, to pick from and so spell the same.
#[derive(Debug, Default, Serialize, ToSchema)]
pub struct PatientDetailValues {
    pub ethnicity: Vec<String>,
    pub language: Vec<String>,
    pub employer: Vec<String>,
    pub force_grade: Vec<String>,
    pub force_rank: Vec<String>,
    pub force_unit: Vec<String>,
    pub force_position: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Patient {
    pub id: Uuid,
    pub mrn: String,
    pub nik: Option<String>,
    pub nik_absent_reason: Option<NikAbsentReason>,
    pub other_identifier: Option<String>,
    pub full_name: String,
    pub birth_place: Option<String>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub sex: Sex,
    pub religion: Option<Religion>,
    pub occupation: Option<String>,
    pub education: Option<Education>,
    pub marital_status: Option<MaritalStatus>,
    pub phone: Option<String>,
    pub address: Option<String>,
    pub village: Option<String>,
    pub district: Option<String>,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub mother_name: Option<String>,
    pub emergency_name: Option<String>,
    pub emergency_phone: Option<String>,
    /// SATUSEHAT patient ID, once found.
    pub ihs_number: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// A search result. The NIK is masked to its last four digits; open the
/// patient for the full record (that view is recorded in the audit log).
#[derive(Debug, Serialize, ToSchema)]
pub struct PatientSummary {
    pub id: Uuid,
    pub mrn: String,
    #[schema(example = "************0001")]
    pub nik_masked: Option<String>,
    pub full_name: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub sex: Sex,
    pub address: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PatientQuery {
    /// Medical record number, NIK or at least three letters of the name.
    pub q: String,
    /// Narrows a name search to one birth date (`YYYY-MM-DD`).
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub birth_date: Option<Date>,
}

// ----- visits ----------------------------------------------------------------

#[derive(Debug, Deserialize, ToSchema)]
pub struct NewVisit {
    pub patient_id: Uuid,
    /// An outpatient unit (polyclinic).
    pub unit_id: Uuid,
    /// The practice schedule chosen; sets the practitioner and counts
    /// against its quota.
    #[serde(default)]
    pub schedule_id: Option<Uuid>,
    /// A practitioner without a schedule (walk-in clinics).
    #[serde(default)]
    pub practitioner_id: Option<Uuid>,
    #[serde(default = "default_payer")]
    pub payer: Payer,
}

fn default_payer() -> Payer {
    Payer::SelfPay
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Visit {
    pub id: Uuid,
    pub patient_id: Uuid,
    pub mrn: String,
    pub patient_name: String,
    pub sex: Sex,
    /// Age in whole years on the visit date.
    pub age_years: i32,
    pub unit_id: Uuid,
    pub unit_name: String,
    pub practitioner_id: Option<Uuid>,
    pub practitioner_name: Option<String>,
    pub schedule_id: Option<Uuid>,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub visit_date: Date,
    pub payer: Payer,
    pub queue_number: i32,
    /// For example PD-015.
    pub queue_code: String,
    pub status: VisitStatus,
    pub source: VisitSource,
    #[serde(with = "time::serde::rfc3339")]
    pub registered_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub called_at: Option<OffsetDateTime>,
    pub call_count: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    pub exam_started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub finished_at: Option<OffsetDateTime>,
    pub cancelled_reason: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct VisitQuery {
    /// Day to list (`YYYY-MM-DD`); today in the facility's time zone by default.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub date: Option<Date>,
    pub unit_id: Option<Uuid>,
    pub practitioner_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VisitCancel {
    pub reason: String,
}

// ----- queue and triage ------------------------------------------------------

/// Vital signs taken at triage. Every field is optional; send what was measured.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct VitalSignsInput {
    /// mmHg
    pub systolic: Option<i16>,
    /// mmHg
    pub diastolic: Option<i16>,
    /// Beats per minute.
    pub pulse: Option<i16>,
    /// Breaths per minute.
    pub respiratory_rate: Option<i16>,
    /// Degrees Celsius, one decimal, as a string such as "36.8".
    #[schema(value_type = Option<String>, example = "36.8")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub temperature: Option<rust_decimal::Decimal>,
    /// Percent.
    pub oxygen_saturation: Option<i16>,
    /// Kilograms, one decimal.
    #[schema(value_type = Option<String>, example = "62.5")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub weight: Option<rust_decimal::Decimal>,
    /// Centimetres, one decimal.
    #[schema(value_type = Option<String>, example = "158")]
    #[serde(default, with = "rust_decimal::serde::str_option")]
    pub height: Option<rust_decimal::Decimal>,
    /// 0 to 10.
    pub pain_score: Option<i16>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VitalSigns {
    pub id: Uuid,
    pub visit_id: Uuid,
    pub systolic: Option<i16>,
    pub diastolic: Option<i16>,
    pub pulse: Option<i16>,
    pub respiratory_rate: Option<i16>,
    #[schema(value_type = Option<String>)]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub temperature: Option<rust_decimal::Decimal>,
    pub oxygen_saturation: Option<i16>,
    #[schema(value_type = Option<String>)]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub weight: Option<rust_decimal::Decimal>,
    #[schema(value_type = Option<String>)]
    #[serde(with = "rust_decimal::serde::str_option")]
    pub height: Option<rust_decimal::Decimal>,
    /// Body mass index from weight and height, when both are known.
    pub bmi: Option<f64>,
    pub pain_score: Option<i16>,
    pub note: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub recorded_at: OffsetDateTime,
    pub recorded_by_name: String,
    /// False when a later entry corrected this one.
    pub is_current: bool,
}

/// A visit in the polyclinic queue, with its current vital signs.
#[derive(Debug, Serialize, ToSchema)]
pub struct QueueEntry {
    pub visit: Visit,
    pub vitals: Option<VitalSigns>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct QueueQuery {
    pub unit_id: Uuid,
    pub practitioner_id: Option<Uuid>,
}

// ----- queue display and kiosk (devices) -------------------------------------

/// One polyclinic on the queue display: numbers and initials only.
#[derive(Debug, Serialize, ToSchema)]
pub struct BoardUnit {
    pub unit_id: Uuid,
    pub unit_name: String,
    /// The number called last, if any.
    pub calling: Option<BoardTicket>,
    /// The next numbers, at most five.
    pub next: Vec<BoardTicket>,
    pub waiting: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BoardTicket {
    pub queue_code: String,
    /// "S. A." for Siti Aminah.
    pub initials: String,
}

/// A polyclinic open today, as the kiosk offers it.
#[derive(Debug, Serialize, ToSchema)]
pub struct KioskService {
    pub unit_id: Uuid,
    pub unit_name: String,
    pub schedules: Vec<KioskSchedule>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KioskSchedule {
    pub schedule_id: Uuid,
    pub practitioner_name: String,
    #[schema(value_type = String, example = "08:00")]
    #[serde(with = "hh_mm")]
    pub starts_at: Time,
    #[schema(value_type = String, example = "12:00")]
    #[serde(with = "hh_mm")]
    pub ends_at: Time,
    /// Places left; absent when the schedule has no quota.
    pub remaining: Option<i64>,
}

/// A returning patient identifies with their record number or NIK and
/// their birth date; both must match.
#[derive(Debug, Deserialize, ToSchema)]
pub struct KioskIdentify {
    /// Medical record number or NIK.
    pub identifier: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct KioskPatient {
    /// Initials and masked name only; the kiosk screen is public.
    pub initials: String,
    pub mrn: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct KioskVisitRequest {
    pub identifier: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub birth_date: Date,
    pub unit_id: Uuid,
    pub schedule_id: Option<Uuid>,
}

/// What the kiosk prints.
#[derive(Debug, Serialize, ToSchema)]
pub struct KioskTicket {
    pub queue_code: String,
    pub unit_name: String,
    pub practitioner_name: Option<String>,
    pub initials: String,
    pub mrn: String,
    #[schema(value_type = String, format = Date)]
    #[serde(with = "iso_date")]
    pub visit_date: Date,
    /// Patients ahead in the queue at the time of printing.
    pub ahead: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CallNext {
    pub unit_id: Uuid,
    #[serde(default)]
    pub practitioner_id: Option<Uuid>,
}
