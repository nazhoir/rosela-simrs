// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authentication and authorization building blocks. No I/O happens here:
//! session storage lives in `rosela-app`, persistence in `rosela-db`.

pub mod authz;
pub mod crypto;
pub mod jws;
pub mod passkey;
pub mod password;
pub mod token;
pub mod totp;
