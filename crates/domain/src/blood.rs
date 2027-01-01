// SPDX-License-Identifier: AGPL-3.0-or-later
//! The blood bank: who may give blood, and which blood a patient may get.
//!
//! The limits for donors follow Permenkes 91/2015 on the standard of blood
//! transfusion services.

use crate::code_enum;
use rust_decimal::Decimal;
use time::Date;

code_enum! {
    pub enum BloodGroup {
        A => "a",
        B => "b",
        Ab => "ab",
        O => "o",
    }
}

code_enum! {
    pub enum Rhesus {
        Positive => "positive",
        Negative => "negative",
    }
}

code_enum! {
    pub enum ComponentKind {
        Whole => "whole",
        RedCells => "red_cells",
        Plasma => "plasma",
        Platelets => "platelets",
    }
}

code_enum! {
    pub enum DonationKind {
        Voluntary => "voluntary",
        /// Given by family or friends of a patient.
        Replacement => "replacement",
        /// Kept for the donor's own use.
        Autologous => "autologous",
    }
}

code_enum! {
    pub enum BagKind {
        Single => "single",
        Double => "double",
        Triple => "triple",
        Quadruple => "quadruple",
    }
}

impl BagKind {
    /// How many bags one donation can be separated into.
    pub fn parts(self) -> usize {
        match self {
            BagKind::Single => 1,
            BagKind::Double => 2,
            BagKind::Triple => 3,
            BagKind::Quadruple => 4,
        }
    }
}

code_enum! {
    /// The result of a test for an infection that blood can carry.
    pub enum BloodTest {
        Pending => "pending",
        Negative => "negative",
        Reactive => "reactive",
    }
}

code_enum! {
    pub enum DonationStatus {
        /// Collected; the tests are not complete.
        Collected => "collected",
        /// Every required test is negative.
        Cleared => "cleared",
        /// Made into bags in stock.
        Separated => "separated",
        Rejected => "rejected",
    }
}

code_enum! {
    pub enum BagStatus {
        Available => "available",
        Issued => "issued",
        Discarded => "discarded",
    }
}

/// The fewest days between two donations of whole blood.
pub const DONATION_INTERVAL_DAYS: i64 = 60;

/// What is measured before someone gives blood.
#[derive(Debug, Clone, Copy)]
pub struct DonorCheck {
    pub birth_date: Date,
    pub day: Date,
    pub last_donation: Option<Date>,
    pub volume_ml: i16,
    pub weight_kg: Decimal,
    pub haemoglobin: Decimal,
    pub systolic: i16,
    pub diastolic: i16,
}

/// The criteria a donor does not meet: the field and the error code. A
/// doctor may let someone give all the same, and then says why.
pub fn donor_findings(c: &DonorCheck) -> Vec<(&'static str, &'static str)> {
    let mut found = Vec::new();
    let age = c.day.year()
        - c.birth_date.year()
        - i32::from(
            (c.day.month() as u8, c.day.day()) < (c.birth_date.month() as u8, c.birth_date.day()),
        );
    if age < 17 {
        found.push(("donor_id", "blood.donor_too_young"));
    }
    if c.last_donation
        .is_some_and(|d| (c.day - d).whole_days() < DONATION_INTERVAL_DAYS)
    {
        found.push(("donated_on", "blood.donated_recently"));
    }
    let least = if c.volume_ml > 350 { 55 } else { 45 };
    if c.weight_kg < Decimal::from(least) {
        found.push(("weight_kg", "blood.weight_too_low"));
    }
    if c.haemoglobin < Decimal::new(125, 1) || c.haemoglobin > Decimal::from(17) {
        found.push(("haemoglobin", "blood.haemoglobin_out_of_range"));
    }
    if !(90..=160).contains(&c.systolic) || !(60..=100).contains(&c.diastolic) {
        found.push(("systolic", "blood.pressure_out_of_range"));
    }
    found
}

/// Whether a recipient may get this blood without a special order. Red
/// cells must not carry what the recipient makes antibodies to, plasma must
/// not carry antibodies to the recipient's cells, and whole blood does both.
/// Platelets of any group may be given.
pub fn compatible(
    kind: ComponentKind,
    blood: (BloodGroup, Rhesus),
    recipient: (BloodGroup, Rhesus),
) -> bool {
    use BloodGroup::{Ab, O};
    let rhesus = blood.1 == Rhesus::Negative || recipient.1 == Rhesus::Positive;
    match kind {
        ComponentKind::Whole => blood.0 == recipient.0 && rhesus,
        ComponentKind::RedCells => {
            (blood.0 == O || recipient.0 == Ab || blood.0 == recipient.0) && rhesus
        }
        ComponentKind::Plasma => blood.0 == Ab || recipient.0 == O || blood.0 == recipient.0,
        ComponentKind::Platelets => true,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use BloodGroup::{A, Ab, B, O};
    use Rhesus::{Negative, Positive};
    use time::macros::date;

    #[test]
    fn red_cells_and_plasma_go_opposite_ways() {
        let groups = [O, A, B, Ab];
        let red = |b, r| compatible(ComponentKind::RedCells, (b, Positive), (r, Positive));
        let plasma = |b, r| compatible(ComponentKind::Plasma, (b, Positive), (r, Positive));
        for g in groups {
            assert!(red(O, g) && red(g, Ab) && red(g, g));
            assert!(plasma(Ab, g) && plasma(g, O) && plasma(g, g));
        }
        assert!(!red(A, O) && !red(A, B) && !red(Ab, A));
        assert!(!plasma(O, A) && !plasma(A, B) && !plasma(B, Ab));
        for b in groups {
            for r in groups {
                let whole = compatible(ComponentKind::Whole, (b, Positive), (r, Positive));
                assert_eq!(whole, red(b, r) && plasma(b, r), "{b:?} {r:?}");
            }
        }
    }

    #[test]
    fn rhesus_negative_gets_negative_cells() {
        for kind in [ComponentKind::RedCells, ComponentKind::Whole] {
            assert!(!compatible(kind, (O, Positive), (O, Negative)));
            assert!(compatible(kind, (O, Negative), (O, Negative)));
            assert!(compatible(kind, (O, Negative), (O, Positive)));
        }
        assert!(compatible(
            ComponentKind::Plasma,
            (O, Positive),
            (O, Negative)
        ));
    }

    #[test]
    fn a_donor_meets_every_limit() {
        let fit = DonorCheck {
            birth_date: date!(2009 - 05 - 10),
            day: date!(2026 - 05 - 10),
            last_donation: Some(date!(2026 - 03 - 11)),
            volume_ml: 350,
            weight_kg: Decimal::from(45),
            haemoglobin: Decimal::new(125, 1),
            systolic: 160,
            diastolic: 60,
        };
        assert!(donor_findings(&fit).is_empty());
        let codes = |c: DonorCheck| donor_findings(&c).iter().map(|f| f.1).collect::<Vec<_>>();
        let day = date!(2026 - 05 - 09);
        assert_eq!(
            codes(DonorCheck { day, ..fit }),
            ["blood.donor_too_young", "blood.donated_recently"]
        );
        assert_eq!(
            codes(DonorCheck {
                volume_ml: 450,
                ..fit
            }),
            ["blood.weight_too_low"]
        );
        assert_eq!(
            codes(DonorCheck {
                haemoglobin: Decimal::new(171, 1),
                diastolic: 101,
                ..fit
            }),
            [
                "blood.haemoglobin_out_of_range",
                "blood.pressure_out_of_range"
            ]
        );
    }
}
