// SPDX-License-Identifier: AGPL-3.0-or-later
//! Drugs on their way to the patient: what a prescription is for, doses
//! given, and what a drug costs per kind of care, payer and class.

use crate::code_enum;
use rust_decimal::Decimal;

code_enum! {
    pub enum PrescriptionPurpose {
        Treatment => "treatment",
        /// Stock kept on the ward for one patient.
        WardStock => "ward_stock",
        /// Drugs to take home (resep pulang).
        Discharge => "discharge",
    }
}

code_enum! {
    /// What became of one dose.
    pub enum DoseStatus {
        Given => "given",
        /// Held back by the staff, such as before an operation.
        Held => "held",
        Refused => "refused",
        Missed => "missed",
    }
}

code_enum! {
    /// The kind of care a price rule is for.
    pub enum PriceCare {
        Outpatient => "outpatient",
        Emergency => "emergency",
        Inpatient => "inpatient",
        /// Sold without a visit.
        Sale => "sale",
    }
}

code_enum! {
    pub enum PriceBasis {
        /// The price in the drug list.
        List => "list",
        /// The last price paid to a supplier.
        Cost => "cost",
    }
}

/// A price rule. Whatever is left out fits everything.
#[derive(Debug, Clone)]
pub struct PriceRule<'a> {
    pub care: Option<&'a str>,
    pub payer: Option<&'a str>,
    pub care_class: Option<&'a str>,
    pub drug_kind: Option<&'a str>,
    pub basis: PriceBasis,
    pub percent: Decimal,
}

/// Who and where a drug is priced for.
#[derive(Debug, Clone, Copy)]
pub struct PricedFor<'a> {
    pub care: PriceCare,
    pub payer: &'a str,
    /// The class of the bed; none without one.
    pub care_class: Option<&'a str>,
}

/// The price of one unit: the list price, or what the most precise rule
/// makes of it, brought up to a multiple of `round_to`. A rule on the price
/// paid leaves a drug that was never bought at its list price.
pub fn selling_price(
    list: Decimal,
    cost: Decimal,
    drug_kind: &str,
    of: PricedFor<'_>,
    rules: &[PriceRule<'_>],
    round_to: Decimal,
) -> Decimal {
    let fits = |want: Option<&str>, have: Option<&str>| want.is_none() || want == have;
    let rule = rules
        .iter()
        .filter(|r| {
            fits(r.care, Some(of.care.as_str()))
                && fits(r.payer, Some(of.payer))
                && fits(r.care_class, of.care_class)
                && fits(r.drug_kind, Some(drug_kind))
        })
        .max_by_key(|r| {
            (
                r.payer.is_some(),
                r.care_class.is_some(),
                r.care.is_some(),
                r.drug_kind.is_some(),
            )
        });
    let price = match rule {
        Some(r) if r.basis == PriceBasis::Cost && cost > Decimal::ZERO => cost * factor(r.percent),
        Some(r) if r.basis == PriceBasis::List => list * factor(r.percent),
        _ => list,
    };
    if round_to > Decimal::ZERO {
        (price / round_to).ceil() * round_to
    } else {
        price.round_dp(2)
    }
}

fn factor(percent: Decimal) -> Decimal {
    Decimal::ONE + percent / Decimal::ONE_HUNDRED
}

code_enum! {
    /// How drugs are sold without a visit.
    pub enum SaleKind {
        /// Over the counter.
        Otc => "otc",
        /// On a prescription written elsewhere.
        OutsidePrescription => "outside_prescription",
    }
}

/// What must be known before a drug of this class is sold without a
/// prescription.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtcRule {
    Free,
    /// Prescription-only: the pharmacist says why.
    NeedsReason,
    Never,
}

pub fn otc_rule(drug_class: Option<&str>) -> OtcRule {
    match drug_class {
        Some("narcotic" | "psychotropic") => OtcRule::Never,
        Some("prescription" | "precursor") => OtcRule::NeedsReason,
        _ => OtcRule::Free,
    }
}

/// What goods given back are worth: their price less their part of the
/// discount, never more than what is left of the sale.
pub fn return_value(
    price: Decimal,
    items_total: Decimal,
    discount: Decimal,
    given_back: Decimal,
) -> Decimal {
    let paid = items_total - discount;
    if items_total <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    (price * paid / items_total)
        .round_dp(2)
        .min(paid - given_back)
        .max(Decimal::ZERO)
}

/// `RO-2026-000001`: drugs given back from the ward.
pub fn return_number(year: i32, n: i32) -> String {
    format!("RO-{year}-{n:06}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap_or_default()
    }

    #[test]
    fn strong_drugs_are_not_sold_over_the_counter() {
        assert_eq!(otc_rule(None), OtcRule::Free);
        assert_eq!(otc_rule(Some("otc")), OtcRule::Free);
        assert_eq!(otc_rule(Some("prescription")), OtcRule::NeedsReason);
        assert_eq!(otc_rule(Some("narcotic")), OtcRule::Never);
    }

    #[test]
    fn a_return_carries_its_part_of_the_discount() {
        assert_eq!(
            return_value(d("5000"), d("10000"), d("1000"), d("0")),
            d("4500")
        );
        // Rounding never gives back more than was paid.
        assert_eq!(
            return_value(d("3333.34"), d("10000"), d("0"), d("6666.67")),
            d("3333.33")
        );
        assert_eq!(return_value(d("0"), d("0"), d("0"), d("0")), d("0"));
    }

    fn rule(
        payer: Option<&'static str>,
        care: Option<&'static str>,
        percent: &str,
    ) -> PriceRule<'static> {
        PriceRule {
            care,
            payer,
            care_class: None,
            drug_kind: None,
            basis: PriceBasis::Cost,
            percent: d(percent),
        }
    }

    #[test]
    fn the_most_precise_rule_counts() {
        let of = PricedFor {
            care: PriceCare::Inpatient,
            payer: "bpjs",
            care_class: Some("class_3"),
        };
        let price = |rules: &[PriceRule<'_>], cost: &str, round: &str| {
            selling_price(d("500"), d(cost), "drug", of, rules, d(round))
        };
        assert_eq!(price(&[], "400", "0"), d("500"));
        let all = rule(None, None, "10");
        let ward = rule(None, Some("inpatient"), "20");
        let clinic = rule(None, Some("outpatient"), "90");
        let bpjs = rule(Some("bpjs"), None, "5");
        assert_eq!(
            price(&[all.clone(), ward.clone(), clinic], "400", "0"),
            d("480")
        );
        assert_eq!(price(&[all, ward, bpjs], "400", "0"), d("420"));
    }

    #[test]
    fn prices_round_up_and_need_a_cost() {
        let of = PricedFor {
            care: PriceCare::Outpatient,
            payer: "self_pay",
            care_class: None,
        };
        let rules = [rule(None, None, "25")];
        let price = |cost: &str, round: &str| {
            selling_price(d("500"), d(cost), "drug", of, &rules, d(round))
        };
        assert_eq!(price("333", "0"), d("416.25"));
        assert_eq!(price("333", "100"), d("500"));
        // Never bought: the list price.
        assert_eq!(price("0", "0"), d("500"));
    }
}
