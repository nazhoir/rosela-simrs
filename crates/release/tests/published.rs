// SPDX-License-Identifier: AGPL-3.0-or-later
//! Run by the release workflow after signing: the manifest it is about to
//! upload can be read with the public key that the builds carry. Skipped
//! elsewhere (`assets/latest.json` exists only there).
#![allow(clippy::unwrap_used)]

use rosela_release::{Manifest, PUBLIC_KEY};
use std::path::Path;

#[test]
fn the_new_manifest_matches_the_public_key_of_the_builds() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let Ok(bytes) = std::fs::read(assets.join("latest.json")) else {
        return;
    };
    let signature = std::fs::read_to_string(assets.join("latest.json.sig")).unwrap();
    let key = PUBLIC_KEY.expect("ROSELA_UPDATE_PUBLIC_KEY is not set");
    let manifest = Manifest::verify(&bytes, &signature, key)
        .expect("TAURI_SIGNING_PRIVATE_KEY and ROSELA_UPDATE_PUBLIC_KEY are not one key pair");
    assert!(manifest.server.is_some());
}
