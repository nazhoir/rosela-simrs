// SPDX-License-Identifier: AGPL-3.0-or-later
//! INA-CBG claims of BPJS visits: their life cycle, how the hospital's
//! charges fall into the tariff categories of E-Klaim, and the codes
//! E-Klaim uses for care class, discharge and sex.

use crate::billing::LineKind;
use crate::code_enum;
use crate::inpatient::{DischargeKind, EntitledClass};

code_enum! {
    pub enum ClaimStatus {
        /// Data prepared from the record, or changed since grouping.
        Draft => "draft",
        /// E-Klaim gave a CBG and its tariff.
        Grouped => "grouped",
        /// The coder confirmed the claim in E-Klaim.
        Final => "final",
        /// E-Klaim sent the claim to BPJS Kesehatan.
        Sent => "sent",
    }
}

code_enum! {
    pub enum CareKind {
        Inpatient => "inpatient",
        Outpatient => "outpatient",
    }
}

impl CareKind {
    /// `jenis_rawat` of E-Klaim: 1 inpatient, 2 outpatient.
    pub fn eklaim_code(self) -> u8 {
        match self {
            CareKind::Inpatient => 1,
            CareKind::Outpatient => 2,
        }
    }
}

code_enum! {
    /// The tariff categories (`tarif_rs`) of E-Klaim.
    pub enum TariffCategory {
        NonSurgicalProcedure => "non_surgical_procedure",
        SurgicalProcedure => "surgical_procedure",
        Consultation => "consultation",
        Specialist => "specialist",
        Nursing => "nursing",
        Support => "support",
        Radiology => "radiology",
        Laboratory => "laboratory",
        Blood => "blood",
        Rehabilitation => "rehabilitation",
        Room => "room",
        IntensiveCare => "intensive_care",
        Drug => "drug",
        ChronicDrug => "chronic_drug",
        ChemotherapyDrug => "chemotherapy_drug",
        MedicalDevice => "medical_device",
        Consumable => "consumable",
        EquipmentRental => "equipment_rental",
    }
}

impl TariffCategory {
    /// The key of the category in E-Klaim's `tarif_rs`.
    pub fn eklaim_key(self) -> &'static str {
        match self {
            TariffCategory::NonSurgicalProcedure => "prosedur_non_bedah",
            TariffCategory::SurgicalProcedure => "prosedur_bedah",
            TariffCategory::Consultation => "konsultasi",
            TariffCategory::Specialist => "tenaga_ahli",
            TariffCategory::Nursing => "keperawatan",
            TariffCategory::Support => "penunjang",
            TariffCategory::Radiology => "radiologi",
            TariffCategory::Laboratory => "laboratorium",
            TariffCategory::Blood => "pelayanan_darah",
            TariffCategory::Rehabilitation => "rehabilitasi",
            TariffCategory::Room => "kamar",
            TariffCategory::IntensiveCare => "rawat_intensif",
            TariffCategory::Drug => "obat",
            TariffCategory::ChronicDrug => "obat_kronis",
            TariffCategory::ChemotherapyDrug => "obat_kemoterapi",
            TariffCategory::MedicalDevice => "alkes",
            TariffCategory::Consumable => "bmhp",
            TariffCategory::EquipmentRental => "sewa_alat",
        }
    }

    /// Where a charge of the cashier goes.
    pub fn of_line(kind: LineKind) -> Self {
        match kind {
            LineKind::Registration | LineKind::Consultation | LineKind::DoctorVisit => {
                TariffCategory::Consultation
            }
            LineKind::Procedure | LineKind::Extra | LineKind::Discount => {
                TariffCategory::NonSurgicalProcedure
            }
            LineKind::Surgery => TariffCategory::SurgicalProcedure,
            LineKind::Drug => TariffCategory::Drug,
            LineKind::Laboratory => TariffCategory::Laboratory,
            LineKind::Radiology => TariffCategory::Radiology,
            LineKind::Room => TariffCategory::Room,
        }
    }
}

/// `kelas_rawat` of E-Klaim. Outpatient claims are always class 3.
pub fn care_class(kind: CareKind, entitled: Option<EntitledClass>) -> u8 {
    match (kind, entitled) {
        (CareKind::Inpatient, Some(EntitledClass::Class1)) => 1,
        (CareKind::Inpatient, Some(EntitledClass::Class2)) => 2,
        _ => 3,
    }
}

/// `discharge_status` of E-Klaim: 1 on the doctor's advice, 2 referred,
/// 3 at the patient's own request, 4 died, 5 other.
pub fn discharge_status(kind: Option<DischargeKind>) -> u8 {
    match kind {
        None | Some(DischargeKind::OnAdvice) => 1,
        Some(DischargeKind::Referred) => 2,
        Some(DischargeKind::AgainstAdvice) => 3,
        Some(DischargeKind::Died) => 4,
        Some(DischargeKind::Absconded) => 5,
    }
}

/// `gender` of E-Klaim: 1 male, 2 female.
pub fn gender(sex: &str) -> Option<u8> {
    match sex {
        "male" => Some(1),
        "female" => Some(2),
        _ => None,
    }
}

/// Codes as E-Klaim takes them, joined with `#`; `#` alone for none.
pub fn join_codes<'a>(codes: impl IntoIterator<Item = &'a str>) -> String {
    let joined = codes.into_iter().collect::<Vec<_>>().join("#");
    if joined.is_empty() {
        "#".into()
    } else {
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_cover_every_line_kind() {
        for kind in LineKind::ALL {
            let c = TariffCategory::of_line(*kind);
            assert!(TariffCategory::ALL.contains(&c));
        }
        let keys: std::collections::BTreeSet<_> =
            TariffCategory::ALL.iter().map(|c| c.eklaim_key()).collect();
        assert_eq!(keys.len(), TariffCategory::ALL.len());
    }

    #[test]
    fn codes() {
        assert_eq!(join_codes(["A09.0", "E11.9"]), "A09.0#E11.9");
        assert_eq!(join_codes(Vec::<&str>::new()), "#");
        assert_eq!(
            care_class(CareKind::Outpatient, Some(EntitledClass::Class1)),
            3
        );
        assert_eq!(
            care_class(CareKind::Inpatient, Some(EntitledClass::Class2)),
            2
        );
        assert_eq!(discharge_status(Some(DischargeKind::Died)), 4);
        assert_eq!(gender("female"), Some(2));
        assert_eq!(CareKind::Inpatient.eklaim_code(), 1);
    }
}
