// SPDX-License-Identifier: AGPL-3.0-or-later
//! The forms that ship with Rosela, read from `forms/` at compile time.

use crate::model::Definition;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

macro_rules! forms {
    ($($path:literal),+ $(,)?) => {
        /// Path and text of every form.
        const FILES: &[(&str, &str)] =
            &[$(($path, include_str!(concat!("../forms/", $path, ".json")))),+];
    };
}

forms![
    "screening/outpatient-entry",
    "screening/nutrition-mst",
    "screening/nutrition-must",
    "screening/nutrition-strongkids",
    "screening/nutrition-mna-sf",
    "screening/nutrition-pregnancy",
    "screening/tuberculosis",
    "screening/puma",
    "screening/lung-cancer",
    "screening/breast-cancer",
    "screening/cervical-cancer",
    "screening/colorectal-cancer",
    "screening/hypertension",
    "screening/diabetes",
    "screening/obesity",
    "screening/anaemia",
    "screening/thalassaemia",
    "screening/vision",
    "screening/hearing",
    "screening/dental-toddler",
    "screening/dental-child",
    "screening/dental-adult",
    "screening/dental-older",
    "screening/smoking-youth",
    "screening/nicotine-dependence",
    "screening/srq20",
    "screening/sdq",
    "screening/acrs",
    "screening/kmpe",
    "screening/esat",
    "screening/amt",
    "screening/frail",
    "screening/curb65",
    "screening/psi",
    "screening/partner-violence",
];

static CATALOGUE: LazyLock<Vec<Definition>> = LazyLock::new(|| {
    FILES
        .iter()
        .map(|(path, text)| match serde_json::from_str(text) {
            Ok(d) => d,
            // The files are part of the binary and every one is parsed by
            // the tests, so this cannot happen in a released build.
            Err(e) => unreachable!("clinical form {path}: {e}"),
        })
        .collect()
});

/// Every form, in the order they are listed.
pub fn all() -> &'static [Definition] {
    &CATALOGUE
}

pub fn find(code: &str) -> Option<&'static Definition> {
    CATALOGUE.iter().find(|d| d.code == code)
}

/// Identifies the exact content of a definition, so a record can point to
/// the one it was filled with.
pub fn digest(d: &Definition) -> String {
    let text = serde_json::to_vec(d).unwrap_or_default();
    hex::encode(Sha256::digest(text))
}
