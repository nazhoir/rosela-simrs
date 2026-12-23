// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rules for the electronic medical record (rekam medis elektronik).

use crate::DomainError;

/// Plausible ranges for vital signs. Values outside are typing mistakes,
/// not clinical findings, so they are refused.
pub struct VitalRange {
    pub field: &'static str,
    pub min: f64,
    pub max: f64,
}

pub const VITAL_RANGES: &[VitalRange] = &[
    VitalRange {
        field: "systolic",
        min: 30.0,
        max: 300.0,
    },
    VitalRange {
        field: "diastolic",
        min: 10.0,
        max: 200.0,
    },
    VitalRange {
        field: "pulse",
        min: 10.0,
        max: 300.0,
    },
    VitalRange {
        field: "respiratory_rate",
        min: 3.0,
        max: 80.0,
    },
    VitalRange {
        field: "temperature",
        min: 25.0,
        max: 45.0,
    },
    VitalRange {
        field: "oxygen_saturation",
        min: 30.0,
        max: 100.0,
    },
    VitalRange {
        field: "weight",
        min: 0.3,
        max: 400.0,
    },
    VitalRange {
        field: "height",
        min: 20.0,
        max: 260.0,
    },
    VitalRange {
        field: "pain_score",
        min: 0.0,
        max: 10.0,
    },
];

/// Checks one vital sign against its range.
pub fn check_vital(field: &'static str, value: Option<f64>) -> Result<(), DomainError> {
    let Some(v) = value else { return Ok(()) };
    let range = VITAL_RANGES.iter().find(|r| r.field == field);
    match range {
        Some(r) if v >= r.min && v <= r.max => Ok(()),
        _ => Err(DomainError::InvalidValue {
            field,
            code: "emr.vital_out_of_range",
        }),
    }
}

/// Body mass index from kilograms and centimetres, one decimal.
pub fn body_mass_index(weight_kg: f64, height_cm: f64) -> Option<f64> {
    if weight_kg <= 0.0 || height_cm <= 0.0 {
        return None;
    }
    let m = height_cm / 100.0;
    Some((weight_kg / (m * m) * 10.0).round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vital_ranges() {
        assert!(check_vital("systolic", Some(130.0)).is_ok());
        assert!(check_vital("systolic", Some(1300.0)).is_err());
        assert!(check_vital("temperature", None).is_ok());
        assert!(check_vital("unknown", Some(1.0)).is_err());
    }

    #[test]
    fn bmi() {
        assert_eq!(body_mass_index(70.0, 170.0), Some(24.2));
        assert_eq!(body_mass_index(70.0, 0.0), None);
    }
}
