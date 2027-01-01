// SPDX-License-Identifier: AGPL-3.0-or-later
pub mod aplicares;
pub mod asset;
pub mod audit;
pub mod auth;
pub mod bank_transfer;
pub mod billing;
pub mod blood;
pub mod bpjs;
pub mod bpjs_record;
pub mod cashbook;
pub mod cashier;
pub mod checkup;
pub mod claim;
pub mod clinical;
pub mod clock;
pub mod consultation;
pub mod devices;
pub mod drug_claim;
pub mod emergency;
pub mod envlab;
pub mod events;
pub mod facilities;
pub mod fee;
pub mod fhir_api;
pub mod filing;
pub mod finance;
pub mod forms;
pub mod health;
pub mod hr;
pub mod inhealth;
pub mod inpatient;
pub mod jkn;
pub mod kemkes;
pub mod lab;
pub mod lab_study;
pub mod library;
pub mod life_event;
pub mod medication;
pub mod nutrition;
pub mod office;
pub mod patients;
pub mod payable;
pub mod payments;
pub mod pcare;
pub mod personnel;
pub mod pharmacy;
pub mod planning;
pub mod portal;
pub mod portal_message;
pub mod project;
pub mod quality;
pub mod queue;
pub mod radiology;
pub mod report;
pub mod rounds;
pub mod sale;
pub mod satusehat;
pub mod setup;
pub mod shop;
pub mod sso;
pub mod sso_provider;
pub mod statistics;
pub mod stock;
pub mod store_work;
pub mod supply;
pub mod surgery;
pub mod system_update;
pub mod telemetry;
pub mod terminology;
pub mod tickets;
pub mod users;
pub mod visits;

use axum::Router;
use rosela_app::App;

/// Every module declares its own paths next to their handlers.
pub fn v1() -> Router<App> {
    [
        aplicares::routes(),
        audit::routes(),
        auth::routes(),
        bank_transfer::routes(),
        billing::routes(),
        bpjs_record::routes(),
        checkup::routes(),
        inhealth::routes(),
        kemkes::routes(),
        office::routes(),
        envlab::routes(),
        blood::routes(),
        project::routes(),
        consultation::routes(),
        pcare::routes(),
        personnel::routes(),
        portal_message::routes(),
        library::routes(),
        life_event::routes(),
        planning::routes(),
        sale::routes(),
        medication::routes(),
        store_work::routes(),
        fee::routes(),
        cashbook::routes(),
        payable::routes(),
        cashier::routes(),
        bpjs::routes(),
        claim::routes(),
        clinical::routes(),
        devices::routes(),
        drug_claim::routes(),
        emergency::routes(),
        events::routes(),
        facilities::routes(),
        fhir_api::routes(),
        filing::routes(),
        finance::routes(),
        forms::routes(),
        health::routes(),
        hr::routes(),
        clock::routes(),
        inpatient::routes(),
        jkn::routes(),
        lab::routes(),
        lab_study::routes(),
        nutrition::routes(),
        patients::routes(),
        payments::routes(),
        pharmacy::routes(),
        portal::routes(),
        queue::routes(),
        quality::routes(),
        radiology::routes(),
        report::routes(),
        rounds::routes(),
        satusehat::routes(),
        setup::routes(),
        shop::routes(),
        sso::routes(),
        sso_provider::routes(),
        statistics::routes(),
        stock::routes(),
        asset::routes(),
        supply::routes(),
        surgery::routes(),
        system_update::routes(),
        telemetry::routes(),
        terminology::routes(),
        tickets::routes(),
        users::routes(),
        visits::routes(),
    ]
    .into_iter()
    .fold(Router::new(), Router::merge)
}
