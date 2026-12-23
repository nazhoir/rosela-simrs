// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authorization: role-based permissions scoped per facility.
//!
//! A user holds roles per facility; each role grants permission codes. A
//! check always names the facility, so data from another facility can never
//! be reached with a role granted elsewhere.

use rosela_domain::ids::{FacilityId, UserId};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone)]
pub struct Principal {
    pub user_id: UserId,
    pub username: String,
    grants: HashMap<FacilityId, BTreeSet<String>>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("permission {permission} is required")]
pub struct Forbidden {
    pub permission: String,
}

impl Principal {
    pub fn new(user_id: UserId, username: String) -> Self {
        Self {
            user_id,
            username,
            grants: HashMap::new(),
        }
    }

    pub fn grant(&mut self, facility: FacilityId, permission: impl Into<String>) {
        self.grants
            .entry(facility)
            .or_default()
            .insert(permission.into());
    }

    pub fn facilities(&self) -> impl Iterator<Item = &FacilityId> {
        self.grants.keys()
    }

    pub fn permissions_in(&self, facility: FacilityId) -> Vec<String> {
        self.grants
            .get(&facility)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn can(&self, facility: FacilityId, permission: &str) -> bool {
        self.grants
            .get(&facility)
            .is_some_and(|s| s.contains(permission))
    }

    /// Requires `permission` in `facility`.
    pub fn require(&self, facility: FacilityId, permission: &str) -> Result<(), Forbidden> {
        if self.can(facility, permission) {
            Ok(())
        } else {
            Err(Forbidden {
                permission: permission.to_owned(),
            })
        }
    }

    /// Requires `permission` in at least one facility. Used only for actions
    /// that are not tied to one facility yet, such as creating a facility.
    pub fn require_anywhere(&self, permission: &str) -> Result<(), Forbidden> {
        if self.grants.values().any(|s| s.contains(permission)) {
            Ok(())
        } else {
            Err(Forbidden {
                permission: permission.to_owned(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosela_domain::permission::codes;

    #[test]
    fn grants_are_scoped_per_facility() {
        let a = FacilityId::new();
        let b = FacilityId::new();
        let mut p = Principal::new(UserId::new(), "dokter".into());
        p.grant(a, codes::UNIT_READ);
        assert!(p.require(a, codes::UNIT_READ).is_ok());
        assert!(p.require(b, codes::UNIT_READ).is_err());
        assert!(p.require(a, codes::UNIT_MANAGE).is_err());
        assert!(p.require_anywhere(codes::UNIT_READ).is_ok());
    }
}
