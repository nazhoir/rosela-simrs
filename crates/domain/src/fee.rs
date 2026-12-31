// SPDX-License-Identifier: AGPL-3.0-or-later
//! Medical service fees: how the amount of a tariff is shared.

use crate::DomainError;
use crate::code_enum;
use rust_decimal::{Decimal, RoundingStrategy};

code_enum! {
    /// Who or what a share of a tariff is for.
    pub enum FeePart {
        /// What is left for the facility (jasa sarana).
        Facility => "facility",
        /// The doctor who did or led the service.
        Doctor => "doctor",
        /// The nurse, midwife or technician.
        Nurse => "nurse",
        Anaesthetist => "anaesthetist",
        /// The doctor who asked for an examination or sent the patient in.
        Referral => "referral",
        /// Medical supplies used (BMHP).
        Consumables => "consumables",
        Management => "management",
        /// A partner who owns the equipment (KSO).
        Partner => "partner",
    }
}

impl FeePart {
    /// Whether the share belongs to one person.
    pub fn personal(self) -> bool {
        matches!(
            self,
            FeePart::Doctor | FeePart::Nurse | FeePart::Anaesthetist | FeePart::Referral
        )
    }
}

/// Checks the shares of a tariff: each part once, above zero, in whole sen,
/// never the facility's, and together no more than the amount.
pub fn check_shares(amount: Decimal, shares: &[(FeePart, Decimal)]) -> Result<(), DomainError> {
    let invalid = |code| DomainError::InvalidValue {
        field: "shares",
        code,
    };
    let mut total = Decimal::ZERO;
    for (n, &(part, share)) in shares.iter().enumerate() {
        if part == FeePart::Facility || shares[..n].iter().any(|(p, _)| *p == part) {
            return Err(invalid("billing.share_part_invalid"));
        }
        if share <= Decimal::ZERO || share.round_dp(2) != share {
            return Err(invalid("billing.amount_invalid"));
        }
        total += share;
    }
    if total > amount {
        return Err(invalid("billing.shares_above_tariff"));
    }
    Ok(())
}

/// Shares out what was charged. `charged` is the amount of a line and
/// `base` what its quantity costs at the tariff's own amount: with another
/// price the shares change in proportion. The facility gets the rest.
pub fn share_out(
    charged: Decimal,
    base: Decimal,
    quantity: Decimal,
    shares: &[(FeePart, Decimal)],
) -> Vec<(FeePart, Decimal)> {
    let mut left = charged;
    let mut out = Vec::new();
    for &(part, share) in shares {
        let full = share * quantity;
        let part_amount = if base == charged || base.is_zero() {
            full
        } else {
            full * charged / base
        }
        .round_dp_with_strategy(2, RoundingStrategy::ToZero)
        .min(left);
        if part_amount > Decimal::ZERO {
            left -= part_amount;
            out.push((part, part_amount));
        }
    }
    if left > Decimal::ZERO {
        out.push((FeePart::Facility, left));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use FeePart::{Consumables, Doctor, Facility, Nurse};

    fn d(v: &str) -> Decimal {
        v.parse().unwrap_or_default()
    }

    #[test]
    fn shares_fit_the_tariff() {
        assert!(check_shares(d("100"), &[(Doctor, d("60")), (Nurse, d("40"))]).is_ok());
        assert!(check_shares(d("100"), &[(Doctor, d("60")), (Nurse, d("41"))]).is_err());
        assert!(check_shares(d("100"), &[(Doctor, d("10")), (Doctor, d("10"))]).is_err());
        assert!(check_shares(d("100"), &[(Facility, d("10"))]).is_err());
        assert!(check_shares(d("100"), &[(Doctor, d("0.001"))]).is_err());
    }

    #[test]
    fn the_rest_is_the_facility_s() {
        let shares = [(Doctor, d("60")), (Consumables, d("10"))];
        assert_eq!(
            share_out(d("200"), d("200"), d("2"), &shares),
            [
                (Doctor, d("120")),
                (Consumables, d("20")),
                (Facility, d("60"))
            ]
        );
        // Half the price: half the shares.
        assert_eq!(
            share_out(d("50"), d("100"), d("1"), &shares),
            [
                (Doctor, d("30")),
                (Consumables, d("5")),
                (Facility, d("15"))
            ]
        );
        // Rounded down, so the parts always add up to what was charged.
        let thirds = [(Doctor, d("1")), (Nurse, d("1")), (Consumables, d("1"))];
        let out = share_out(d("100"), d("3"), d("1"), &thirds);
        assert_eq!(out.iter().map(|(_, a)| *a).sum::<Decimal>(), d("100"));
        assert_eq!(out[0].1, d("33.33"));
        assert!(share_out(d("0"), d("100"), d("1"), &shares).is_empty());
    }
}
