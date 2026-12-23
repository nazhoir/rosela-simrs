// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strongly typed identifiers. All primary keys are UUIDv7 so they can be
//! created by the API or the worker and still sort by creation time.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Creates a new time-ordered identifier.
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(FacilityId);
id_type!(UnitId);
id_type!(EmployeeId);
id_type!(TariffId);
id_type!(UserId);
id_type!(RoleId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_uuid_v7_and_ordered() {
        let a = FacilityId::new();
        let b = FacilityId::new();
        assert_eq!(a.0.get_version_num(), 7);
        assert!(a <= b);
    }
}
