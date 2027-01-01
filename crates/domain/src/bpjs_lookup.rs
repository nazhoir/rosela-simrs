// SPDX-License-Identifier: AGPL-3.0-or-later
//! What can be looked up at BPJS: references, referrals, claims and the
//! queue. One table says where each question goes and what it needs, so a
//! new one is a line here and a name in the messages.

use crate::code_enum;

code_enum! {
    /// Which gateway answers.
    pub enum LookupGateway {
        Vclaim => "vclaim",
        Antrean => "antrean",
        Pcare => "pcare",
        /// The online queue of primary care facilities.
        PrimaryQueue => "primary_queue",
        /// Apotek Online.
        Pharmacy => "pharmacy",
    }
}

code_enum! {
    pub enum LookupGroup {
        Claims => "claims",
        Referrals => "referrals",
        /// Program rujuk balik.
        Prb => "prb",
        References => "references",
        Queue => "queue",
        Primary => "primary",
        PrimaryReferences => "primary_references",
        Pharmacy => "pharmacy",
    }
}

code_enum! {
    /// What a question needs to be told.
    pub enum LookupParam {
        Keyword => "keyword",
        Number => "number",
        Card => "card",
        Date => "date",
        From => "from",
        To => "to",
        Month => "month",
        Year => "year",
        Service => "service",
        ClaimStatus => "claim_status",
        Level => "level",
        Polyclinic => "polyclinic",
        Area => "area",
        Care => "care",
        Inpatient => "inpatient",
        Allergy => "allergy",
        Specialty => "specialty",
        Subspecialty => "subspecialty",
        FacilityType => "facility_type",
        Special => "special",
        Club => "club",
        DrugKind => "drug_kind",
        DrugClaimStatus => "drug_claim_status",
    }
}

code_enum! {
    pub enum BpjsLookup {
        Sep => "sep",
        SepInternal => "sep_internal",
        ServiceHistory => "service_history",
        Visits => "visits",
        Claims => "claims",
        AccidentClaims => "accident_claims",
        AccidentSupplement => "accident_supplement",
        Accidents => "accidents",
        Fingerprints => "fingerprints",
        Fingerprint => "fingerprint",
        PrimaryReferral => "primary_referral",
        HospitalReferral => "hospital_referral",
        PrimaryReferralsOfCard => "primary_referrals_of_card",
        HospitalReferralsOfCard => "hospital_referrals_of_card",
        PrimaryReferralsOfDay => "primary_referrals_of_day",
        HospitalReferralsOfDay => "hospital_referrals_of_day",
        OutgoingReferrals => "outgoing_referrals",
        SpecialReferrals => "special_referrals",
        ControlLetter => "control_letter",
        ControlLetters => "control_letters",
        BackReferrals => "back_referrals",
        BackReferralCandidates => "back_referral_candidates",
        BackReferralDiagnoses => "back_referral_diagnoses",
        BackReferralDrugs => "back_referral_drugs",
        Diagnoses => "diagnoses",
        Procedures => "procedures",
        Polyclinics => "polyclinics",
        Facilities => "facilities",
        Doctors => "doctors",
        Dpjp => "dpjp",
        Specialties => "specialties",
        CareClasses => "care_classes",
        Wards => "wards",
        DischargeWays => "discharge_ways",
        AfterDischarge => "after_discharge",
        Provinces => "provinces",
        Regencies => "regencies",
        Districts => "districts",
        QueuePolyclinics => "queue_polyclinics",
        QueueDoctors => "queue_doctors",
        QueueSchedules => "queue_schedules",
        Bookings => "bookings",
        PcareParticipant => "pcare_participant",
        PcareReferral => "pcare_referral",
        PcareVisitsOfCard => "pcare_visits_of_card",
        PcareRegistrations => "pcare_registrations",
        PcareVisitDrugs => "pcare_visit_drugs",
        PcareVisitProcedures => "pcare_visit_procedures",
        PcareActivities => "pcare_activities",
        PcareActivityParticipants => "pcare_activity_participants",
        PcareDiagnoses => "pcare_diagnoses",
        PcareDrugs => "pcare_drugs",
        PcareProcedures => "pcare_procedures",
        PcareDoctors => "pcare_doctors",
        PcarePolyclinics => "pcare_polyclinics",
        PcareConsciousness => "pcare_consciousness",
        PcareDischarges => "pcare_discharges",
        PcarePrognoses => "pcare_prognoses",
        PcareAllergies => "pcare_allergies",
        PcareProviders => "pcare_providers",
        PcareSpecialists => "pcare_specialists",
        PcareSubspecialists => "pcare_subspecialists",
        PcareFacilityTypes => "pcare_facility_types",
        PcareSpecialCases => "pcare_special_cases",
        PcareReferralFacilities => "pcare_referral_facilities",
        PcareSpecialFacilities => "pcare_special_facilities",
        PcareBloodFacilities => "pcare_blood_facilities",
        PcareClubs => "pcare_clubs",
        PrimaryQueuePolyclinics => "primary_queue_polyclinics",
        PrimaryQueueDoctors => "primary_queue_doctors",
        PharmacyDpho => "pharmacy_dpho",
        PharmacyDrugs => "pharmacy_drugs",
        PharmacyPolyclinics => "pharmacy_polyclinics",
        PharmacyFacilities => "pharmacy_facilities",
        PharmacySpecialties => "pharmacy_specialties",
        PharmacySettings => "pharmacy_settings",
        PharmacySep => "pharmacy_sep",
        PharmacyClaims => "pharmacy_claims",
        PharmacyServices => "pharmacy_services",
        PharmacyHistory => "pharmacy_history",
        PharmacyBackReferrals => "pharmacy_back_referrals",
        PharmacyPrescriptions => "pharmacy_prescriptions",
    }
}

/// Where a question goes.
#[derive(Debug)]
pub struct Route {
    pub gateway: LookupGateway,
    pub group: LookupGroup,
    pub params: &'static [LookupParam],
    /// The path, with each parameter's code in braces.
    pub path: &'static str,
    /// The answer names patients.
    pub patients: bool,
}

impl BpjsLookup {
    #[rustfmt::skip]
    pub fn route(self) -> Route {
        use {LookupGateway as W, LookupGroup as G, LookupParam as P};
        let (gateway, group, params, path, patients): (W, G, &'static [P], &'static str, bool) = match self {
            BpjsLookup::Sep => (W::Vclaim, G::Claims, &[P::Number], "SEP/{number}", true),
            BpjsLookup::SepInternal => (W::Vclaim, G::Claims, &[P::Number], "SEP/Internal/{number}", true),
            BpjsLookup::ServiceHistory => (W::Vclaim, G::Claims, &[P::Card, P::From, P::To], "monitoring/HistoriPelayanan/NoKartu/{card}/tglMulai/{from}/tglAkhir/{to}", true),
            BpjsLookup::Visits => (W::Vclaim, G::Claims, &[P::Date, P::Service], "Monitoring/Kunjungan/Tanggal/{date}/JnsPelayanan/{service}", true),
            BpjsLookup::Claims => (W::Vclaim, G::Claims, &[P::Date, P::Service, P::ClaimStatus], "Monitoring/Klaim/Tanggal/{date}/JnsPelayanan/{service}/Status/{claim_status}", true),
            BpjsLookup::AccidentClaims => (W::Vclaim, G::Claims, &[P::Service, P::From, P::To], "monitoring/JasaRaharja/JnsPelayanan/{service}/tglMulai/{from}/tglAkhir/{to}", true),
            BpjsLookup::AccidentSupplement => (W::Vclaim, G::Claims, &[P::Card, P::Date], "sep/JasaRaharja/Suplesi/{card}/tglPelayanan/{date}", true),
            BpjsLookup::Accidents => (W::Vclaim, G::Claims, &[P::Card], "sep/KllInduk/List/{card}", true),
            BpjsLookup::Fingerprints => (W::Vclaim, G::Claims, &[P::Date], "SEP/FingerPrint/List/Peserta/TglPelayanan/{date}", true),
            BpjsLookup::Fingerprint => (W::Vclaim, G::Claims, &[P::Card, P::Date], "SEP/FingerPrint/Peserta/{card}/TglPelayanan/{date}", true),
            BpjsLookup::PrimaryReferral => (W::Vclaim, G::Referrals, &[P::Number], "Rujukan/{number}", true),
            BpjsLookup::HospitalReferral => (W::Vclaim, G::Referrals, &[P::Number], "Rujukan/RS/{number}", true),
            BpjsLookup::PrimaryReferralsOfCard => (W::Vclaim, G::Referrals, &[P::Card], "Rujukan/List/Peserta/{card}", true),
            BpjsLookup::HospitalReferralsOfCard => (W::Vclaim, G::Referrals, &[P::Card], "Rujukan/RS/List/Peserta/{card}", true),
            BpjsLookup::PrimaryReferralsOfDay => (W::Vclaim, G::Referrals, &[P::Date], "Rujukan/List/TglRujukan/{date}", true),
            BpjsLookup::HospitalReferralsOfDay => (W::Vclaim, G::Referrals, &[P::Date], "Rujukan/RS/List/TglRujukan/{date}", true),
            BpjsLookup::OutgoingReferrals => (W::Vclaim, G::Referrals, &[P::From, P::To], "Rujukan/Keluar/List/tglMulai/{from}/tglAkhir/{to}", true),
            BpjsLookup::SpecialReferrals => (W::Vclaim, G::Referrals, &[P::Month, P::Year], "Rujukan/Khusus/List/Bulan/{month}/Tahun/{year}", true),
            BpjsLookup::ControlLetter => (W::Vclaim, G::Referrals, &[P::Number], "RencanaKontrol/noSuratKontrol/{number}", true),
            BpjsLookup::ControlLetters => (W::Vclaim, G::Referrals, &[P::From, P::To], "RencanaKontrol/ListRencanaKontrol/tglAwal/{from}/tglAkhir/{to}/filter/2", true),
            BpjsLookup::BackReferrals => (W::Vclaim, G::Prb, &[P::From, P::To], "prb/tglMulai/{from}/tglAkhir/{to}", true),
            BpjsLookup::BackReferralCandidates => (W::Vclaim, G::Prb, &[P::Year, P::Month], "prbpotensi/tahun/{year}/bulan/{month}", true),
            BpjsLookup::BackReferralDiagnoses => (W::Vclaim, G::Prb, &[], "referensi/diagnosaprb", false),
            BpjsLookup::BackReferralDrugs => (W::Vclaim, G::Prb, &[P::Keyword], "referensi/obatprb/{keyword}", false),
            BpjsLookup::Diagnoses => (W::Vclaim, G::References, &[P::Keyword], "referensi/diagnosa/{keyword}", false),
            BpjsLookup::Procedures => (W::Vclaim, G::References, &[P::Keyword], "referensi/procedure/{keyword}", false),
            BpjsLookup::Polyclinics => (W::Vclaim, G::References, &[P::Keyword], "referensi/poli/{keyword}", false),
            BpjsLookup::Facilities => (W::Vclaim, G::References, &[P::Keyword, P::Level], "referensi/faskes/{keyword}/{level}", false),
            BpjsLookup::Doctors => (W::Vclaim, G::References, &[P::Keyword], "referensi/dokter/{keyword}", false),
            BpjsLookup::Dpjp => (W::Vclaim, G::References, &[P::Service, P::Date, P::Polyclinic], "referensi/dokter/pelayanan/{service}/tglPelayanan/{date}/Spesialis/{polyclinic}", false),
            BpjsLookup::Specialties => (W::Vclaim, G::References, &[], "referensi/spesialistik", false),
            BpjsLookup::CareClasses => (W::Vclaim, G::References, &[], "referensi/kelasrawat", false),
            BpjsLookup::Wards => (W::Vclaim, G::References, &[], "referensi/ruangrawat", false),
            BpjsLookup::DischargeWays => (W::Vclaim, G::References, &[], "referensi/carakeluar", false),
            BpjsLookup::AfterDischarge => (W::Vclaim, G::References, &[], "referensi/pascapulang", false),
            BpjsLookup::Provinces => (W::Vclaim, G::References, &[], "referensi/propinsi", false),
            BpjsLookup::Regencies => (W::Vclaim, G::References, &[P::Area], "referensi/kabupaten/propinsi/{area}", false),
            BpjsLookup::Districts => (W::Vclaim, G::References, &[P::Area], "referensi/kecamatan/kabupaten/{area}", false),
            BpjsLookup::QueuePolyclinics => (W::Antrean, G::Queue, &[], "ref/poli", false),
            BpjsLookup::QueueDoctors => (W::Antrean, G::Queue, &[], "ref/dokter", false),
            BpjsLookup::QueueSchedules => (W::Antrean, G::Queue, &[P::Polyclinic, P::Date], "jadwaldokter/kodepoli/{polyclinic}/tanggal/{date}", false),
            BpjsLookup::Bookings => (W::Antrean, G::Queue, &[P::Date], "antrean/pendaftaran/tanggal/{date}", true),
            BpjsLookup::PcareParticipant => (W::Pcare, G::Primary, &[P::Card], "peserta/{card}", true),
            BpjsLookup::PcareReferral => (W::Pcare, G::Primary, &[P::Number], "kunjungan/rujukan/{number}", true),
            BpjsLookup::PcareVisitsOfCard => (W::Pcare, G::Primary, &[P::Card], "kunjungan/peserta/{card}", true),
            BpjsLookup::PcareRegistrations => (W::Pcare, G::Primary, &[P::Date], "pendaftaran/tglDaftar/{date}/0/500", true),
            BpjsLookup::PcareVisitDrugs => (W::Pcare, G::Primary, &[P::Number], "obat/kunjungan/{number}", true),
            BpjsLookup::PcareVisitProcedures => (W::Pcare, G::Primary, &[P::Number], "tindakan/kunjungan/{number}", true),
            BpjsLookup::PcareActivities => (W::Pcare, G::Primary, &[P::Date], "kelompok/kegiatan/{date}", false),
            BpjsLookup::PcareActivityParticipants => (W::Pcare, G::Primary, &[P::Number], "kelompok/peserta/{number}", true),
            BpjsLookup::PcareDiagnoses => (W::Pcare, G::PrimaryReferences, &[P::Keyword], "diagnosa/{keyword}/0/500", false),
            BpjsLookup::PcareDrugs => (W::Pcare, G::PrimaryReferences, &[P::Keyword], "obat/dpho/{keyword}/0/500", false),
            BpjsLookup::PcareProcedures => (W::Pcare, G::PrimaryReferences, &[P::Care], "tindakan/kdTkp/{care}/0/500", false),
            BpjsLookup::PcareDoctors => (W::Pcare, G::PrimaryReferences, &[], "dokter/0/500", false),
            BpjsLookup::PcarePolyclinics => (W::Pcare, G::PrimaryReferences, &[], "poli/fktp/0/500", false),
            BpjsLookup::PcareConsciousness => (W::Pcare, G::PrimaryReferences, &[], "kesadaran", false),
            BpjsLookup::PcareDischarges => (W::Pcare, G::PrimaryReferences, &[P::Inpatient], "statuspulang/rawatInap/{inpatient}", false),
            BpjsLookup::PcarePrognoses => (W::Pcare, G::PrimaryReferences, &[], "prognosa", false),
            BpjsLookup::PcareAllergies => (W::Pcare, G::PrimaryReferences, &[P::Allergy], "alergi/jenis/{allergy}", false),
            BpjsLookup::PcareProviders => (W::Pcare, G::PrimaryReferences, &[], "provider/0/500", false),
            BpjsLookup::PcareSpecialists => (W::Pcare, G::PrimaryReferences, &[], "spesialis", false),
            BpjsLookup::PcareSubspecialists => (W::Pcare, G::PrimaryReferences, &[P::Specialty], "spesialis/{specialty}/subspesialis", false),
            BpjsLookup::PcareFacilityTypes => (W::Pcare, G::PrimaryReferences, &[], "spesialis/sarana", false),
            BpjsLookup::PcareSpecialCases => (W::Pcare, G::PrimaryReferences, &[], "spesialis/khusus", false),
            BpjsLookup::PcareReferralFacilities => (W::Pcare, G::PrimaryReferences, &[P::Subspecialty, P::FacilityType, P::Date], "spesialis/rujuk/subspesialis/{subspecialty}/sarana/{facility_type}/tglEstRujuk/{date}", false),
            BpjsLookup::PcareSpecialFacilities => (W::Pcare, G::PrimaryReferences, &[P::Special, P::Card, P::Date], "spesialis/rujuk/khusus/{special}/noKartu/{card}/tglEstRujuk/{date}", true),
            BpjsLookup::PcareBloodFacilities => (W::Pcare, G::PrimaryReferences, &[P::Special, P::Subspecialty, P::Card, P::Date], "spesialis/rujuk/khusus/{special}/subspesialis/{subspecialty}/noKartu/{card}/tglEstRujuk/{date}", true),
            BpjsLookup::PcareClubs => (W::Pcare, G::PrimaryReferences, &[P::Club], "kelompok/club/{club}", false),
            BpjsLookup::PrimaryQueuePolyclinics => (W::PrimaryQueue, G::Queue, &[P::Date], "ref/poli/tanggal/{date}", false),
            BpjsLookup::PrimaryQueueDoctors => (W::PrimaryQueue, G::Queue, &[P::Polyclinic, P::Date], "ref/dokter/kodepoli/{polyclinic}/tanggal/{date}", false),
            BpjsLookup::PharmacyDpho => (W::Pharmacy, G::Pharmacy, &[], "referensi/dpho", false),
            BpjsLookup::PharmacyDrugs => (W::Pharmacy, G::Pharmacy, &[P::DrugKind, P::Date, P::Keyword], "referensi/obat/{drug_kind}/{date}/{keyword}", false),
            BpjsLookup::PharmacyPolyclinics => (W::Pharmacy, G::Pharmacy, &[P::Keyword], "referensi/poli/{keyword}", false),
            BpjsLookup::PharmacyFacilities => (W::Pharmacy, G::Pharmacy, &[P::Level, P::Keyword], "referensi/ppk/{level}/{keyword}", false),
            BpjsLookup::PharmacySpecialties => (W::Pharmacy, G::Pharmacy, &[], "referensi/spesialistik", false),
            BpjsLookup::PharmacySettings => (W::Pharmacy, G::Pharmacy, &[P::Number], "referensi/settingppk/read/{number}", false),
            BpjsLookup::PharmacySep => (W::Pharmacy, G::Pharmacy, &[P::Number], "sep/{number}", true),
            BpjsLookup::PharmacyClaims => (W::Pharmacy, G::Pharmacy, &[P::Month, P::Year, P::DrugKind, P::DrugClaimStatus], "monitoring/klaim/{month}/{year}/{drug_kind}/{drug_claim_status}", true),
            BpjsLookup::PharmacyServices => (W::Pharmacy, G::Pharmacy, &[P::Number], "pelayanan/obat/daftar/{number}", true),
            BpjsLookup::PharmacyHistory => (W::Pharmacy, G::Pharmacy, &[P::From, P::To, P::Card], "riwayatobat/{from}/{to}/{card}", true),
            BpjsLookup::PharmacyBackReferrals => (W::Pharmacy, G::Pharmacy, &[P::Year, P::Month], "Prb/rekappeserta/tahun/{year}/bulan/{month}", true),
            BpjsLookup::PharmacyPrescriptions => (W::Pharmacy, G::Pharmacy, &[P::DrugKind, P::From, P::To], "daftarresep", true),
        };
        Route { gateway, group, params, path, patients }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_path_uses_its_parameters() {
        for lookup in BpjsLookup::ALL {
            let r = lookup.route();
            if *lookup == BpjsLookup::PharmacyPrescriptions {
                // Asked with a body.
                continue;
            }
            assert_eq!(
                r.path.matches('{').count(),
                r.params.len(),
                "{}",
                lookup.as_str()
            );
            for p in r.params {
                assert!(
                    r.path.contains(&format!("{{{}}}", p.as_str())),
                    "{}",
                    r.path
                );
            }
        }
    }
}
