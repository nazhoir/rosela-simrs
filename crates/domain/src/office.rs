// SPDX-License-Identifier: AGPL-3.0-or-later
//! The office: letters that came in and went out, and the car park.

use crate::code_enum;
use rust_decimal::Decimal;
use time::Duration;

code_enum! {
    pub enum LetterDirection {
        Incoming => "incoming",
        Outgoing => "outgoing",
    }
}

code_enum! {
    pub enum LetterSecrecy {
        Ordinary => "ordinary",
        Restricted => "restricted",
        /// Seen only by who runs the archive.
        Confidential => "confidential",
    }
}

code_enum! {
    pub enum LetterUrgency {
        Normal => "normal",
        Soon => "soon",
        Immediate => "immediate",
    }
}

code_enum! {
    pub enum LetterStatus {
        New => "new",
        /// Someone is dealing with it.
        InProgress => "in_progress",
        Done => "done",
    }
}

code_enum! {
    pub enum ParkingUnit {
        Hour => "hour",
        Day => "day",
    }
}

/// How many hours or days a stay counts for: each one that began, and at
/// least one.
pub fn parking_units(stay: Duration, unit: ParkingUnit) -> i64 {
    let one = match unit {
        ParkingUnit::Hour => 3600,
        ParkingUnit::Day => 86_400,
    };
    let seconds = stay.whole_seconds().max(0);
    (seconds / one + i64::from(seconds % one > 0)).max(1)
}

pub fn parking_fee(stay: Duration, unit: ParkingUnit, price: Decimal) -> Decimal {
    price * Decimal::from(parking_units(stay, unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hour_or_day_that_began_counts() {
        let hours = |m| parking_units(Duration::minutes(m), ParkingUnit::Hour);
        assert_eq!(
            [hours(0), hours(1), hours(60), hours(61), hours(180)],
            [1, 1, 1, 2, 3]
        );
        let days = |h| parking_units(Duration::hours(h), ParkingUnit::Day);
        assert_eq!([days(-1), days(3), days(24), days(25)], [1, 1, 1, 2]);
        let fee = parking_fee(
            Duration::minutes(90),
            ParkingUnit::Hour,
            Decimal::from(2000),
        );
        assert_eq!(fee, Decimal::from(4000));
    }
}
