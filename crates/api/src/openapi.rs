// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenAPI 3.1 document generated from the handlers. `roselactl openapi`
//! writes it to `openapi/openapi.json`, which is committed; CI fails when
//! the committed file and the code disagree.

use crate::error::{ErrorBody, ErrorDetail};
use crate::routes;
use rosela_domain::facility::{FacilityKind, PractitionerKind, UnitKind};
use utoipa::OpenApi;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rosela-SIMRS API",
        description = "API internal Rosela-SIMRS. Field names and codes are English; user-facing text comes from @rosela/i18n.",
        license(name = "AGPL-3.0-or-later", identifier = "AGPL-3.0-or-later")
    ),
    paths(
        routes::health::health,
        routes::setup::status,
        routes::setup::initialize,
        routes::setup::telemetry_preview,
        routes::auth::login,
        routes::auth::verify_mfa,
        routes::auth::logout,
        routes::auth::me,
        routes::auth::totp_setup,
        routes::auth::totp_confirm,
        routes::auth::refresh,
        routes::auth::list_passkeys,
        routes::auth::passkey_register_start,
        routes::auth::passkey_register_finish,
        routes::auth::delete_passkey,
        routes::auth::passkey_sign_in_start,
        routes::auth::passkey_sign_in_finish,
        routes::auth::list_sessions,
        routes::auth::revoke_session,
        routes::auth::revoke_other_sessions,
        routes::auth::list_notifications,
        routes::auth::mark_notification_read,
        routes::auth::mark_all_notifications_read,
        routes::facilities::list,
        routes::facilities::create,
        routes::facilities::set_time_zone,
        routes::facilities::list_units,
        routes::facilities::create_unit,
        routes::facilities::list_employees,
        routes::facilities::create_employee,
        routes::facilities::list_tariffs,
        routes::facilities::create_tariff,
        routes::facilities::update_employee,
        routes::facilities::list_schedules,
        routes::facilities::create_schedule,
        routes::facilities::set_schedule_active,
        routes::patients::search,
        routes::patients::create,
        routes::patients::get,
        routes::patients::update,
        routes::patients::visits,
        routes::visits::list,
        routes::visits::create,
        routes::visits::get,
        routes::visits::cancel,
        routes::queue::list,
        routes::queue::events,
        routes::queue::call_next,
        routes::queue::call,
        routes::queue::skip,
        routes::queue::start,
        routes::queue::finish,
        routes::queue::list_vitals,
        routes::queue::record_vitals,
        routes::queue::board,
        routes::queue::display_events,
        routes::queue::kiosk_services,
        routes::queue::kiosk_identify,
        routes::queue::kiosk_register,
        routes::audit::list,
        routes::telemetry::get_settings,
        routes::telemetry::update_settings,
        routes::telemetry::preview,
        routes::telemetry::release,
        routes::terminology::search_icd10,
        routes::terminology::search_icd9cm,
        routes::clinical::record,
        routes::clinical::save_note,
        routes::clinical::sign_note,
        routes::clinical::correct_note,
        routes::clinical::add_diagnosis,
        routes::clinical::remove_diagnosis,
        routes::clinical::add_procedure,
        routes::clinical::remove_procedure,
        routes::clinical::save_prescription,
        routes::clinical::list_allergies,
        routes::clinical::add_allergy,
        routes::clinical::remove_allergy,
        routes::clinical::list_drugs,
        routes::clinical::create_drug,
        routes::clinical::update_drug,
        routes::pharmacy::list,
        routes::pharmacy::get_one,
        routes::pharmacy::review,
        routes::pharmacy::dispense,
        routes::pharmacy::events,
        routes::lab::list_tests,
        routes::lab::create_test,
        routes::lab::update_test,
        routes::lab::order,
        routes::lab::of_visit,
        routes::lab::list,
        routes::lab::get_one,
        routes::lab::collect,
        routes::lab::results,
        routes::lab::validate,
        routes::lab::cancel,
        routes::stock::list_stores,
        routes::stock::create_store,
        routes::stock::update_store,
        routes::stock::list_suppliers,
        routes::stock::create_supplier,
        routes::stock::update_supplier,
        routes::stock::list_stock,
        routes::stock::lots,
        routes::stock::ledger,
        routes::stock::documents,
        routes::stock::document,
        routes::stock::receive,
        routes::stock::transfer,
        routes::stock::count,
        routes::billing::unit_tariffs,
        routes::billing::set_unit_tariff,
        routes::billing::day,
        routes::billing::events,
        routes::billing::prepare,
        routes::billing::get_one,
        routes::billing::pay,
        routes::billing::void,
        routes::satusehat::settings,
        routes::satusehat::save_settings,
        routes::satusehat::set_location,
        routes::satusehat::check,
        routes::satusehat::submissions,
        routes::satusehat::resend,
        routes::events::stream,
        routes::users::list,
        routes::users::create,
        routes::users::update,
        routes::users::activate,
        routes::users::deactivate,
        routes::users::reset_password,
        routes::users::list_roles,
        routes::users::create_role,
        routes::users::update_role,
        routes::users::delete_role,
        routes::users::permissions,
        routes::users::change_password,
        routes::sso::status,
        routes::sso::start,
        routes::sso::link,
        routes::sso::callback,
        routes::sso::mfa_methods,
        routes::sso::identities,
        routes::sso::unlink,
        routes::devices::list,
        routes::devices::create,
        routes::devices::renew,
        routes::devices::revoke,
        routes::devices::pair,
        routes::devices::me,
    ),
    components(schemas(ErrorBody, ErrorDetail, FacilityKind, UnitKind, PractitionerKind)),
    modifiers(&SecurityAddon),
    security(("session_cookie" = []), ("bearer" = []))
)]
pub struct ApiDoc;

struct SecurityAddon;

impl utoipa::Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session_cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                "__Host-rosela_session",
                "Browser session. Requests that change data also need the X-CSRF-Token header.",
            ))),
        );
        components.add_security_scheme(
            "device",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                "Authorization",
                "Paired kiosk or queue display: `Authorization: Device <token>`.",
            ))),
        );
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
        );
    }
}

/// The document as pretty JSON with a trailing newline.
pub fn json() -> String {
    let mut s = ApiDoc::openapi().to_pretty_json().unwrap_or_default();
    s.push('\n');
    s
}
