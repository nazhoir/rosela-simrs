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
