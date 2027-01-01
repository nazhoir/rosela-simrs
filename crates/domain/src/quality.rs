// SPDX-License-Identifier: AGPL-3.0-or-later
//! Building work in the facility.

use crate::code_enum;

code_enum! {
    pub enum ProjectStatus {
        Planned => "planned",
        Running => "running",
        /// Halted, for example until a finding is put right.
        Stopped => "stopped",
        Finished => "finished",
    }
}
