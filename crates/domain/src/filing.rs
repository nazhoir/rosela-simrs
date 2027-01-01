// SPDX-License-Identifier: AGPL-3.0-or-later
//! Paper medical record folders.

use crate::code_enum;
use time::Date;

code_enum! {
    pub enum FolderStatus {
        /// On the shelves in daily use.
        Active => "active",
        /// Taken off them, still kept.
        Inactive => "inactive",
        Destroyed => "destroyed",
    }
}

code_enum! {
    /// Where the folder went for a visit.
    pub enum FolderMove {
        /// Left the record room.
        Sent => "sent",
        /// Arrived where the patient is seen.
        Received => "received",
        /// Went along to the ward.
        ToWard => "to_ward",
        /// Back in the record room.
        Returned => "returned",
        /// Looked for and not found.
        Missing => "missing",
    }
}

code_enum! {
    /// Where the folder of a visit stands, for lists.
    pub enum FolderState {
        /// Nothing recorded for the visit yet.
        Waiting => "waiting",
        Out => "out",
        Returned => "returned",
        Missing => "missing",
    }
}

impl FolderMove {
    /// Is the folder away from its shelf?
    pub fn is_out(self) -> bool {
        matches!(self, Self::Sent | Self::Received | Self::ToWard)
    }

    /// May this follow `last`, the latest move for the same visit?
    pub fn may_follow(self, last: Option<Self>) -> bool {
        match last {
            // On its shelf, or lost: it is sent off, or not found.
            None | Some(Self::Returned) => matches!(self, Self::Sent | Self::Missing),
            // Found again: sent off after all, or put back.
            Some(Self::Missing) => matches!(self, Self::Sent | Self::Returned),
            Some(Self::Sent) => !matches!(self, Self::Sent),
            Some(Self::Received) => !matches!(self, Self::Sent | Self::Received),
            Some(Self::ToWard) => !matches!(self, Self::Sent | Self::ToWard),
        }
    }
}

code_enum! {
    /// Which folders the retention list shows.
    pub enum RetentionGroup {
        /// Long enough without a visit to leave the active shelves.
        ToInactive => "to_inactive",
        /// Long enough without a visit to be destroyed.
        ToDestroy => "to_destroy",
        /// May not be destroyed.
        Held => "held",
        Destroyed => "destroyed",
    }
}

/// The years for which electronic medical record data must be kept after the
/// last visit, under article 39 of Minister of Health Regulation 24 of 2022.
/// It says nothing about paper, so this is the default and the point below
/// which the page warns, not a limit.
pub const ELECTRONIC_KEEP_YEARS: i16 = 25;

/// A folder whose last visit was on or before this day has been still for
/// `years`. The 29th of February counts from the 28th.
pub fn still_since(today: Date, years: i16) -> Date {
    let year = today.year() - i32::from(years);
    today
        .replace_year(year)
        .or_else(|_| today.replace_day(28).and_then(|d| d.replace_year(year)))
        .unwrap_or(Date::MIN)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn a_folder_goes_out_and_comes_back() {
        use FolderMove::*;
        let way = [Sent, Received, ToWard, Received, Returned, Sent, Missing];
        let mut last = None;
        for m in way {
            assert!(m.may_follow(last), "{m:?} after {last:?}");
            last = Some(m);
        }
        for (m, last) in [
            (Received, None),
            (Returned, None),
            (ToWard, Some(Returned)),
            (Sent, Some(Sent)),
            (Received, Some(Missing)),
        ] {
            assert!(!m.may_follow(last), "{m:?} after {last:?}");
        }
    }

    #[test]
    fn years_are_calendar_years() {
        assert_eq!(
            still_since(date!(2027 - 01 - 01), 25),
            date!(2002 - 01 - 01)
        );
        assert_eq!(still_since(date!(2028 - 02 - 29), 5), date!(2023 - 02 - 28));
        assert_eq!(still_since(date!(2028 - 02 - 29), 4), date!(2024 - 02 - 29));
    }
}
