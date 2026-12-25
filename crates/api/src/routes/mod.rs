// SPDX-License-Identifier: AGPL-3.0-or-later
pub mod aplicares;
pub mod audit;
pub mod auth;
pub mod billing;
pub mod bpjs;
pub mod claim;
pub mod clinical;
pub mod devices;
pub mod emergency;
pub mod events;
pub mod facilities;
pub mod fhir_api;
pub mod finance;
pub mod health;
pub mod hr;
pub mod inpatient;
pub mod jkn;
pub mod lab;
pub mod nutrition;
pub mod patients;
pub mod payments;
pub mod pharmacy;
pub mod portal;
pub mod queue;
pub mod radiology;
pub mod report;
pub mod rounds;
pub mod satusehat;
pub mod setup;
pub mod sso;
pub mod sso_provider;
pub mod statistics;
pub mod stock;
pub mod surgery;
pub mod telemetry;
pub mod terminology;
pub mod tickets;
pub mod users;
pub mod visits;

use axum::Router;
use axum::routing::{delete, get, post, put};
use rosela_app::App;

pub fn v1() -> Router<App> {
    Router::new()
        .route("/health", get(health::health))
        .route("/setup/status", get(setup::status))
        .route("/setup", post(setup::initialize))
        .route("/setup/telemetry-preview", post(setup::telemetry_preview))
        .route("/auth/login", post(auth::login))
        .route(
            "/sso/.well-known/openid-configuration",
            get(sso_provider::discovery),
        )
        .route("/sso/jwks", get(sso_provider::jwks))
        .route("/sso/authorize", get(sso_provider::authorize))
        .route("/sso/token", post(sso_provider::token))
        .route(
            "/sso/consent",
            get(sso_provider::consent_info).post(sso_provider::decide_consent),
        )
        .route(
            "/sso/userinfo",
            get(sso_provider::userinfo).post(sso_provider::userinfo),
        )
        .route(
            "/sso/clients",
            get(sso_provider::clients).post(sso_provider::create_client),
        )
        .route("/sso/clients/{client_id}", put(sso_provider::update_client))
        .route(
            "/sso/clients/{client_id}/secret",
            post(sso_provider::rotate_secret),
        )
        .route(
            "/facilities/{facility_id}/fhir/clients",
            get(fhir_api::clients).post(fhir_api::create_client),
        )
        .route(
            "/facilities/{facility_id}/fhir/clients/{client_id}",
            put(fhir_api::update_client),
        )
        .route(
            "/facilities/{facility_id}/fhir/clients/{client_id}/secret",
            post(fhir_api::rotate_secret),
        )
        .route("/portal/facilities", get(portal::facilities))
        .route("/portal/activate", post(portal::activate))
        .route("/portal/login", post(portal::login))
        .route("/portal/logout", post(portal::logout))
        .route("/portal/me", get(portal::me))
        .route("/portal/visits", get(portal::visits))
        .route("/portal/lab-results", get(portal::lab_results))
        .route("/portal/radiology-reports", get(portal::radiology_reports))
        .route("/portal/invoices", get(portal::invoices))
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal",
            get(portal::access),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal/invite",
            post(portal::invite),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/portal/revoke",
            post(portal::revoke),
        )
        .route("/auth/mfa/verify", post(auth::verify_mfa))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/mfa/totp/setup", post(auth::totp_setup))
        .route("/auth/mfa/totp/confirm", post(auth::totp_confirm))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/passkeys", get(auth::list_passkeys))
        .route(
            "/auth/passkeys/register/start",
            post(auth::passkey_register_start),
        )
        .route(
            "/auth/passkeys/register/finish",
            post(auth::passkey_register_finish),
        )
        .route("/auth/passkeys/{passkey_id}", delete(auth::delete_passkey))
        .route("/auth/mfa/passkey/start", post(auth::passkey_sign_in_start))
        .route(
            "/auth/mfa/passkey/finish",
            post(auth::passkey_sign_in_finish),
        )
        .route("/auth/sessions", get(auth::list_sessions))
        .route(
            "/auth/sessions/revoke-others",
            post(auth::revoke_other_sessions),
        )
        .route("/auth/sessions/{session_id}", delete(auth::revoke_session))
        .route("/auth/notifications", get(auth::list_notifications))
        .route(
            "/auth/notifications/read-all",
            post(auth::mark_all_notifications_read),
        )
        .route(
            "/auth/notifications/{notification_id}/read",
            post(auth::mark_notification_read),
        )
        .route(
            "/facilities",
            get(facilities::list).post(facilities::create),
        )
        .route(
            "/facilities/{facility_id}/time-zone",
            put(facilities::set_time_zone),
        )
        .route(
            "/facilities/{facility_id}/units",
            get(facilities::list_units).post(facilities::create_unit),
        )
        .route(
            "/facilities/{facility_id}/units/{unit_id}/call-voice",
            put(facilities::set_unit_call_voice),
        )
        .route(
            "/facilities/{facility_id}/employees",
            get(facilities::list_employees).post(facilities::create_employee),
        )
        .route(
            "/facilities/{facility_id}/employees/{employee_id}",
            put(facilities::update_employee),
        )
        .route(
            "/facilities/{facility_id}/schedules",
            get(facilities::list_schedules).post(facilities::create_schedule),
        )
        .route(
            "/facilities/{facility_id}/schedules/{schedule_id}/active",
            put(facilities::set_schedule_active),
        )
        .route(
            "/facilities/{facility_id}/patients",
            get(patients::search).post(patients::create),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}",
            get(patients::get).put(patients::update),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/visits",
            get(patients::visits),
        )
        .route(
            "/facilities/{facility_id}/visits",
            get(visits::list).post(visits::create),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}",
            get(visits::get),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/cancel",
            post(visits::cancel),
        )
        .route("/facilities/{facility_id}/queue", get(queue::list))
        .route("/facilities/{facility_id}/queue/events", get(queue::events))
        .route(
            "/facilities/{facility_id}/queue/call-next",
            post(queue::call_next),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/call",
            post(queue::call),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/skip",
            post(queue::skip),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/start",
            post(queue::start),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/finish",
            post(queue::finish),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/vitals",
            get(queue::list_vitals).post(queue::record_vitals),
        )
        .route("/devices/display/board", get(queue::board))
        .route("/devices/display/beds", get(aplicares::display))
        .route("/devices/display/events", get(queue::display_events))
        .route("/devices/kiosk/services", get(queue::kiosk_services))
        .route("/devices/kiosk/identify", post(queue::kiosk_identify))
        .route("/devices/kiosk/visits", post(queue::kiosk_register))
        .route("/devices/kiosk/menu", get(tickets::kiosk_menu))
        .route("/devices/kiosk/service-tickets", post(tickets::kiosk_issue))
        .route(
            "/facilities/{facility_id}/service-tickets",
            get(tickets::list).post(tickets::create),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/call-next",
            post(tickets::call_next),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/call",
            post(tickets::call),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/skip",
            post(tickets::skip),
        )
        .route(
            "/facilities/{facility_id}/service-tickets/{ticket_id}/serve",
            post(tickets::serve),
        )
        .route(
            "/facilities/{facility_id}/tariffs",
            get(facilities::list_tariffs).post(facilities::create_tariff),
        )
        .route("/facilities/{facility_id}/audit-events", get(audit::list))
        .route(
            "/facilities/{facility_id}/telemetry",
            get(telemetry::get_settings).put(telemetry::update_settings),
        )
        .route(
            "/facilities/{facility_id}/telemetry/preview",
            get(telemetry::preview),
        )
        .route("/terminology/icd10", get(terminology::search_icd10))
        .route("/terminology/icd9cm", get(terminology::search_icd9cm))
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/record",
            get(clinical::record),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/note",
            put(clinical::save_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/note/sign",
            post(clinical::sign_note),
        )
        .route(
            "/facilities/{facility_id}/notes/{note_id}/correct",
            post(clinical::correct_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/diagnoses",
            post(clinical::add_diagnosis),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove",
            post(clinical::remove_diagnosis),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/procedures",
            post(clinical::add_procedure),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove",
            post(clinical::remove_procedure),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/prescription",
            put(clinical::save_prescription),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/prescription/submit",
            post(clinical::submit_prescription),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/allergies",
            get(clinical::list_allergies).post(clinical::add_allergy),
        )
        .route(
            "/facilities/{facility_id}/patients/{patient_id}/allergies/{allergy_id}/remove",
            post(clinical::remove_allergy),
        )
        .route(
            "/facilities/{facility_id}/lab/tests",
            get(lab::list_tests).post(lab::create_test),
        )
        .route(
            "/facilities/{facility_id}/lab/tests/{test_id}",
            put(lab::update_test),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/lab-orders",
            get(lab::of_visit).post(lab::order),
        )
        .route("/facilities/{facility_id}/lab/orders", get(lab::list))
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}",
            get(lab::get_one),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/collect",
            post(lab::collect),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/results",
            put(lab::results),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/validate",
            post(lab::validate),
        )
        .route(
            "/facilities/{facility_id}/lab/orders/{order_id}/cancel",
            post(lab::cancel),
        )
        .route(
            "/facilities/{facility_id}/radiology/exams",
            get(radiology::list_exams).post(radiology::create_exam),
        )
        .route(
            "/facilities/{facility_id}/radiology/exams/{exam_id}",
            put(radiology::update_exam),
        )
        .route(
            "/facilities/{facility_id}/radiology/settings",
            get(radiology::settings).put(radiology::save_settings),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/radiology-orders",
            get(radiology::of_visit).post(radiology::order),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders",
            get(radiology::list),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}",
            get(radiology::get_one),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/perform",
            post(radiology::perform),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/report",
            post(radiology::report),
        )
        .route(
            "/facilities/{facility_id}/radiology/orders/{order_id}/cancel",
            post(radiology::cancel),
        )
        .route(
            "/facilities/{facility_id}/bpjs/settings",
            get(bpjs::settings).put(bpjs::save_settings),
        )
        .route(
            "/facilities/{facility_id}/bpjs/mappings",
            get(bpjs::mappings),
        )
        .route(
            "/facilities/{facility_id}/bpjs/units/{unit_id}",
            put(bpjs::set_unit),
        )
        .route(
            "/facilities/{facility_id}/bpjs/doctors/{employee_id}",
            put(bpjs::set_doctor),
        )
        .route(
            "/facilities/{facility_id}/bpjs/participant",
            get(bpjs::participant),
        )
        .route(
            "/facilities/{facility_id}/bpjs/referrals",
            get(bpjs::referrals),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/bpjs",
            get(bpjs::of_visit),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/sep",
            post(bpjs::create_sep),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/sep/delete",
            post(bpjs::delete_sep),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/control-letters",
            post(bpjs::create_control),
        )
        .route(
            "/facilities/{facility_id}/bpjs/antrean",
            get(jkn::settings).put(jkn::save_settings),
        )
        .route("/jkn/{facility_id}/token", get(jkn::token))
        .route("/jkn/{facility_id}/antrean/status", post(jkn::status))
        .route("/jkn/{facility_id}/antrean", post(jkn::book))
        .route("/jkn/{facility_id}/antrean/sisa", post(jkn::remaining))
        .route("/jkn/{facility_id}/antrean/batal", post(jkn::cancel))
        .route("/jkn/{facility_id}/antrean/checkin", post(jkn::checkin))
        .route("/facilities/{facility_id}/rounds", get(rounds::list))
        .route("/facilities/{facility_id}/statistics", get(statistics::get))
        .route(
            "/facilities/{facility_id}/inpatient/rooms",
            get(inpatient::list_rooms).post(inpatient::create_room),
        )
        .route(
            "/facilities/{facility_id}/inpatient/rooms/{room_id}",
            put(inpatient::update_room),
        )
        .route(
            "/facilities/{facility_id}/inpatient/rooms/{room_id}/beds",
            post(inpatient::add_bed),
        )
        .route(
            "/facilities/{facility_id}/inpatient/beds/{bed_id}",
            put(inpatient::update_bed),
        )
        .route(
            "/facilities/{facility_id}/inpatient/class-tariffs",
            get(inpatient::class_tariffs),
        )
        .route(
            "/facilities/{facility_id}/inpatient/class-tariffs/{care_class}",
            put(inpatient::set_class_tariff),
        )
        .route(
            "/facilities/{facility_id}/inpatient/availability",
            get(aplicares::availability),
        )
        .route(
            "/facilities/{facility_id}/bpjs/aplicares",
            get(aplicares::settings).put(aplicares::save_settings),
        )
        .route(
            "/facilities/{facility_id}/bpjs/aplicares/rooms",
            get(aplicares::rooms),
        )
        .route(
            "/facilities/{facility_id}/bpjs/aplicares/send",
            post(aplicares::send_all),
        )
        .route(
            "/facilities/{facility_id}/inpatient/board",
            get(inpatient::board),
        )
        .route(
            "/facilities/{facility_id}/inpatient/pending",
            get(inpatient::pending),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions",
            get(inpatient::list_admissions).post(inpatient::admit),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}",
            get(inpatient::get_admission),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer",
            post(inpatient::transfer),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending",
            put(inpatient::set_attending),
        )
        .route(
            "/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge",
            post(inpatient::discharge),
        )
        .route(
            "/facilities/{facility_id}/finance/accounts",
            get(finance::list_accounts).post(finance::create_account),
        )
        .route(
            "/facilities/{facility_id}/finance/accounts/basic",
            post(finance::basic_chart),
        )
        .route(
            "/facilities/{facility_id}/finance/accounts/{account_id}",
            put(finance::update_account),
        )
        .route(
            "/facilities/{facility_id}/finance/posting-rules",
            get(finance::rules).put(finance::save_rules),
        )
        .route(
            "/facilities/{facility_id}/finance/journals",
            get(finance::journals).post(finance::create_journal),
        )
        .route(
            "/facilities/{facility_id}/finance/journals/{journal_id}",
            get(finance::journal),
        )
        .route(
            "/facilities/{facility_id}/finance/journals/{journal_id}/reverse",
            post(finance::reverse),
        )
        .route(
            "/facilities/{facility_id}/finance/status",
            get(finance::status),
        )
        .route(
            "/facilities/{facility_id}/finance/catch-up",
            post(finance::catch_up),
        )
        .route(
            "/facilities/{facility_id}/finance/close",
            post(finance::close),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/trial-balance",
            get(finance::trial_balance),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/income-statement",
            get(finance::income_statement),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/balance-sheet",
            get(finance::balance_sheet),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/ledger",
            get(finance::ledger),
        )
        .route(
            "/facilities/{facility_id}/hr/settings",
            get(hr::settings).put(hr::save_settings),
        )
        .route(
            "/facilities/{facility_id}/hr/shifts",
            get(hr::shifts).post(hr::create_shift),
        )
        .route(
            "/facilities/{facility_id}/hr/shifts/{shift_id}",
            put(hr::update_shift),
        )
        .route(
            "/facilities/{facility_id}/hr/roster",
            get(hr::roster).put(hr::set_roster),
        )
        .route("/facilities/{facility_id}/hr/me", get(hr::me))
        .route(
            "/facilities/{facility_id}/hr/me/clock-in",
            post(hr::clock_in),
        )
        .route(
            "/facilities/{facility_id}/hr/me/clock-out",
            post(hr::clock_out),
        )
        .route(
            "/facilities/{facility_id}/hr/me/leave",
            post(hr::request_leave),
        )
        .route(
            "/facilities/{facility_id}/hr/me/leave/{leave_id}/cancel",
            post(hr::cancel_leave),
        )
        .route(
            "/facilities/{facility_id}/hr/attendance",
            get(hr::attendance),
        )
        .route(
            "/facilities/{facility_id}/hr/attendance/{attendance_id}",
            put(hr::correct),
        )
        .route("/facilities/{facility_id}/hr/leave", get(hr::leaves))
        .route(
            "/facilities/{facility_id}/hr/leave/{leave_id}/decide",
            post(hr::decide_leave),
        )
        .route("/facilities/{facility_id}/hr/recap", get(hr::recap))
        .route(
            "/facilities/{facility_id}/reports/inpatient",
            get(report::inpatient),
        )
        .route(
            "/facilities/{facility_id}/reports/morbidity",
            get(report::morbidity),
        )
        .route(
            "/facilities/{facility_id}/reports/outpatient",
            get(report::outpatient),
        )
        .route(
            "/facilities/{facility_id}/claims",
            get(claim::overview).post(claim::prepare),
        )
        .route(
            "/facilities/{facility_id}/claims/eklaim",
            get(claim::settings).put(claim::save_settings),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}",
            get(claim::get),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/group",
            post(claim::group),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/final",
            post(claim::finalise),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/reopen",
            post(claim::reopen),
        )
        .route(
            "/facilities/{facility_id}/claims/{claim_id}/send",
            post(claim::send),
        )
        .route(
            "/facilities/{facility_id}/payments/gateway",
            get(payments::settings).put(payments::save_settings),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/bank-payments",
            post(payments::issue),
        )
        .route(
            "/facilities/{facility_id}/bank-payments",
            get(payments::list),
        )
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}",
            get(payments::get_one),
        )
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}/check",
            post(payments::check),
        )
        .route(
            "/facilities/{facility_id}/bank-payments/{payment_id}/cancel",
            post(payments::cancel),
        )
        .route(
            "/payments/snap/{facility_id}/notify",
            post(payments::notify),
        )
        .route(
            "/facilities/{facility_id}/payments/reconciliation",
            get(payments::reconciliation),
        )
        .route(
            "/facilities/{facility_id}/payments/statement",
            post(payments::fetch_statement),
        )
        .route(
            "/facilities/{facility_id}/payments/statement/{line_id}/match",
            put(payments::match_line),
        )
        .route(
            "/facilities/{facility_id}/nutrition/diets",
            get(nutrition::list_diets).post(nutrition::create_diet),
        )
        .route(
            "/facilities/{facility_id}/nutrition/diets/{diet_id}",
            put(nutrition::update_diet),
        )
        .route(
            "/facilities/{facility_id}/nutrition/meal-list",
            get(nutrition::meal_list),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition",
            get(nutrition::record),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/diet-orders",
            post(nutrition::order),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/screenings",
            post(nutrition::screen),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes",
            post(nutrition::care_note),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/meals",
            post(nutrition::serve),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/nutrition/intake",
            post(nutrition::intake),
        )
        .route(
            "/facilities/{facility_id}/surgery/theatres",
            get(surgery::list_theatres).post(surgery::create_theatre),
        )
        .route(
            "/facilities/{facility_id}/surgery/theatres/{theatre_id}",
            put(surgery::update_theatre),
        )
        .route("/surgery/checklist", get(surgery::checklist_items))
        .route(
            "/facilities/{facility_id}/surgery/bookings",
            get(surgery::list).post(surgery::book),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}",
            get(surgery::get_one),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule",
            put(surgery::reschedule),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist",
            post(surgery::checklist),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/start",
            post(surgery::start),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/report",
            post(surgery::report),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/complete",
            post(surgery::complete),
        )
        .route(
            "/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel",
            post(surgery::cancel),
        )
        .route(
            "/facilities/{facility_id}/emergency/arrivals",
            post(emergency::arrive),
        )
        .route(
            "/facilities/{facility_id}/emergency/board",
            get(emergency::board),
        )
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}",
            get(emergency::get_one),
        )
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}/triage",
            post(emergency::triage),
        )
        .route(
            "/facilities/{facility_id}/emergency/visits/{visit_id}/disposition",
            post(emergency::dispose),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stores",
            get(stock::list_stores).post(stock::create_store),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stores/{store_id}",
            put(stock::update_store),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/suppliers",
            get(stock::list_suppliers).post(stock::create_supplier),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}",
            put(stock::update_supplier),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock",
            get(stock::list_stock),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots",
            get(stock::lots),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock/{drug_id}/ledger",
            get(stock::ledger),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-documents",
            get(stock::documents),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-documents/{document_id}",
            get(stock::document),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/receipts",
            post(stock::receive),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/transfers",
            post(stock::transfer),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/stock-counts",
            post(stock::count),
        )
        .route(
            "/facilities/{facility_id}/drugs",
            get(clinical::list_drugs).post(clinical::create_drug),
        )
        .route(
            "/facilities/{facility_id}/drugs/{drug_id}",
            put(clinical::update_drug),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions",
            get(pharmacy::list),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}",
            get(pharmacy::get_one),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/review",
            post(pharmacy::review),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/dispense",
            post(pharmacy::dispense),
        )
        .route(
            "/facilities/{facility_id}/pharmacy/events",
            get(pharmacy::events),
        )
        .route(
            "/facilities/{facility_id}/billing/unit-tariffs",
            get(billing::unit_tariffs),
        )
        .route(
            "/facilities/{facility_id}/billing/unit-tariffs/{unit_id}",
            put(billing::set_unit_tariff),
        )
        .route("/facilities/{facility_id}/billing/day", get(billing::day))
        .route(
            "/facilities/{facility_id}/billing/events",
            get(billing::events),
        )
        .route(
            "/facilities/{facility_id}/visits/{visit_id}/invoice",
            post(billing::prepare),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}",
            get(billing::get_one),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/pay",
            post(billing::pay),
        )
        .route(
            "/facilities/{facility_id}/invoices/{invoice_id}/void",
            post(billing::void),
        )
        .route(
            "/facilities/{facility_id}/satusehat/settings",
            get(satusehat::settings).put(satusehat::save_settings),
        )
        .route(
            "/facilities/{facility_id}/satusehat/locations/{unit_id}",
            put(satusehat::set_location),
        )
        .route(
            "/facilities/{facility_id}/satusehat/check",
            post(satusehat::check),
        )
        .route(
            "/facilities/{facility_id}/satusehat/submissions",
            get(satusehat::submissions),
        )
        .route(
            "/facilities/{facility_id}/satusehat/submissions/{visit_id}/resend",
            post(satusehat::resend),
        )
        .route("/telemetry/release", get(telemetry::release))
        .route("/events", get(events::stream))
        .route("/permissions", get(users::permissions))
        .route("/auth/oidc", get(sso::status))
        .route("/auth/oidc/start", get(sso::start))
        .route("/auth/oidc/callback", get(sso::callback))
        .route("/auth/oidc/link", post(sso::link))
        .route(
            "/auth/oidc/identities",
            get(sso::identities).delete(sso::unlink),
        )
        .route("/auth/mfa/methods", get(sso::mfa_methods))
        .route(
            "/facilities/{facility_id}/devices",
            get(devices::list).post(devices::create),
        )
        .route(
            "/facilities/{facility_id}/devices/{device_id}",
            delete(devices::revoke),
        )
        .route(
            "/facilities/{facility_id}/devices/{device_id}/pairing-code",
            post(devices::renew),
        )
        .route(
            "/facilities/{facility_id}/devices/{device_id}/placement",
            put(devices::place),
        )
        .route("/devices/pair", post(devices::pair))
        .route("/devices/me", get(devices::me))
        .route("/auth/password", post(users::change_password))
        .route(
            "/facilities/{facility_id}/users",
            get(users::list).post(users::create),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}",
            put(users::update),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}/activate",
            post(users::activate),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}/deactivate",
            post(users::deactivate),
        )
        .route(
            "/facilities/{facility_id}/users/{user_id}/reset-password",
            post(users::reset_password),
        )
        .route(
            "/facilities/{facility_id}/roles",
            get(users::list_roles).post(users::create_role),
        )
        .route(
            "/facilities/{facility_id}/roles/{role_id}",
            put(users::update_role).delete(users::delete_role),
        )
}
