// SPDX-License-Identifier: AGPL-3.0-or-later
//! Clinical code systems. The code data itself is not part of this
//! repository: each terminology has its publisher's own terms of use, so
//! installations import it from the official source with `roselactl`
//! (see `docs/terminology-data.md`).

pub mod icd10;
pub mod icd9cm;
mod import;

pub use import::ImportError;
