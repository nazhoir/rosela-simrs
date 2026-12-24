// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nutrition for inpatients: diets, meals and malnutrition screening with
//! the Malnutrition Screening Tool (MST).

use crate::code_enum;

code_enum! {
    pub enum DietKind {
        Regular => "regular",
        Soft => "soft",
        Liquid => "liquid",
        /// A diet for a condition, such as a diabetic or low-salt diet.
        Therapeutic => "therapeutic",
        /// Nothing by mouth (puasa); no tray is served.
        NilByMouth => "nil_by_mouth",
    }
}

code_enum! {
    pub enum Meal {
        Breakfast => "breakfast",
        Lunch => "lunch",
        Dinner => "dinner",
    }
}

impl Meal {
    /// The order of the meal in the day, from 0.
    pub fn ordinal(self) -> u8 {
        match self {
            Meal::Breakfast => 0,
            Meal::Lunch => 1,
            Meal::Dinner => 2,
        }
    }
}

code_enum! {
    pub enum MealStatus {
        Served => "served",
        /// The patient refused the tray.
        Refused => "refused",
        /// No tray was served, for example the patient was in theatre.
        NotServed => "not_served",
    }
}

code_enum! {
    /// How much of a served tray was eaten.
    pub enum Intake {
        None => "none",
        Quarter => "quarter",
        Half => "half",
        ThreeQuarters => "three_quarters",
        All => "all",
    }
}

code_enum! {
    /// MST question 1: has the patient lost weight recently without trying,
    /// and how much.
    pub enum WeightLoss {
        No => "no",
        Unsure => "unsure",
        #[serde(rename = "kg_1_5")]
        Kg1To5 => "kg_1_5",
        #[serde(rename = "kg_6_10")]
        Kg6To10 => "kg_6_10",
        #[serde(rename = "kg_11_15")]
        Kg11To15 => "kg_11_15",
        #[serde(rename = "kg_over_15")]
        KgOver15 => "kg_over_15",
        /// Lost weight, but the amount is not known.
        AmountUnsure => "amount_unsure",
    }
}

impl WeightLoss {
    pub fn score(self) -> i16 {
        match self {
            WeightLoss::No => 0,
            WeightLoss::Kg1To5 => 1,
            WeightLoss::Unsure | WeightLoss::Kg6To10 | WeightLoss::AmountUnsure => 2,
            WeightLoss::Kg11To15 => 3,
            WeightLoss::KgOver15 => 4,
        }
    }
}

/// The MST score: weight loss plus one point for a poor appetite. A score
/// of 2 or more means the patient is at risk of malnutrition.
pub fn mst_score(weight_loss: WeightLoss, poor_appetite: bool) -> (i16, bool) {
    let score = weight_loss.score() + i16::from(poor_appetite);
    (score, score >= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mst() {
        assert_eq!(mst_score(WeightLoss::No, false), (0, false));
        assert_eq!(mst_score(WeightLoss::No, true), (1, false));
        assert_eq!(mst_score(WeightLoss::Kg1To5, true), (2, true));
        assert_eq!(mst_score(WeightLoss::Unsure, false), (2, true));
        assert_eq!(mst_score(WeightLoss::KgOver15, true), (5, true));
    }

    #[test]
    fn codes_match_json() {
        fn check<T: serde::Serialize>(all: &[T], code: impl Fn(&T) -> &'static str) {
            for v in all {
                assert_eq!(
                    serde_json::to_string(v).unwrap(),
                    format!("\"{}\"", code(v))
                );
            }
        }
        check(WeightLoss::ALL, |v| v.as_str());
        check(Intake::ALL, |v| v.as_str());
        check(DietKind::ALL, |v| v.as_str());
        check(MealStatus::ALL, |v| v.as_str());
    }

    #[test]
    fn meal_order() {
        assert!(Meal::Breakfast.ordinal() < Meal::Dinner.ordinal());
    }
}
