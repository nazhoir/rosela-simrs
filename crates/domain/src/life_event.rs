// SPDX-License-Identifier: AGPL-3.0-or-later
//! Births, deaths and immunisations.

use crate::code_enum;

code_enum! {
    pub enum BirthOutcome {
        Live => "live",
        Stillborn => "stillborn",
    }
}

code_enum! {
    pub enum Delivery {
        Spontaneous => "spontaneous",
        AssistedBreech => "assisted_breech",
        Vacuum => "vacuum",
        Forceps => "forceps",
        Caesarean => "caesarean",
    }
}

code_enum! {
    pub enum DeathPlace {
        Here => "here",
        /// Dead when they reached the facility.
        BeforeArrival => "before_arrival",
        Home => "home",
        OtherFacility => "other_facility",
        Other => "other",
    }
}

/// Vaccines offered to pick from; any other name can be typed.
pub const VACCINES: [&str; 25] = [
    "HB-0",
    "BCG",
    "OPV",
    "IPV",
    "DPT-HB-Hib",
    "PCV",
    "Rotavirus",
    "Campak-Rubella (MR)",
    "MMR",
    "Japanese Encephalitis",
    "DT",
    "Td",
    "Tdap",
    "HPV",
    "Influenza",
    "Varisela",
    "Hepatitis A",
    "Hepatitis B",
    "Tifoid",
    "Dengue",
    "Meningitis meningokokus",
    "Rabies",
    "Tetanus toksoid",
    "Yellow fever",
    "COVID-19",
];

/// What a child born here is called until the parents register the name.
pub fn newborn_name(mother: &str, birth_order: i16, several: bool) -> String {
    if several {
        format!("Bayi {birth_order} Ny. {mother}")
    } else {
        format!("Bayi Ny. {mother}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newborn_is_named_after_the_mother() {
        assert_eq!(
            newborn_name("Tuti Contoh", 1, false),
            "Bayi Ny. Tuti Contoh"
        );
        assert_eq!(
            newborn_name("Tuti Contoh", 2, true),
            "Bayi 2 Ny. Tuti Contoh"
        );
    }
}
