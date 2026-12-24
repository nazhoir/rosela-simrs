// SPDX-License-Identifier: AGPL-3.0-or-later
//! User and role management, temporary passwords and the user's own
//! password.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

const TEMP: &str = "sementara-kopi-hangat-77";
const NEW: &str = "baru-teh-manis-hangat-99";

async fn roles(c: &mut Client, facility: &str) -> Vec<Value> {
    let res = c.get(&format!("/api/v1/facilities/{facility}/roles")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    res.body["items"].as_array().unwrap().clone()
}

fn role_id(roles: &[Value], code: &str) -> String {
    roles.iter().find(|r| r["code"] == code).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn an_admin_creates_a_user_who_must_change_the_temporary_password(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut admin = Client::new(router.clone());
    let facility = setup_and_login(&mut admin).await;
    let all = roles(&mut admin, &facility).await;
    let staff = role_id(&all, "staff");
    let users = format!("/api/v1/facilities/{facility}/users");

    let res = admin
        .post(
            &users,
            json!({ "username": "Sari.P", "display_name": "Sari Perawat",
                    "temporary_password": TEMP, "role_ids": [staff] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["username"], "sari.p");
    assert_eq!(res.body["must_change_password"], true);
    let sari_id = res.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        admin.get(&users).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // A weak temporary password and an empty role list are refused.
    let res = admin
        .post(
            &users,
            json!({ "username": "budi", "display_name": "Budi", "temporary_password": "pendek", "role_ids": [staff] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.body["error"]["params"]["field"], "temporary_password");
    let res = admin
        .post(
            &users,
            json!({ "username": "budi", "display_name": "Budi", "temporary_password": TEMP, "role_ids": [] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "iam.roles_required");

    // Until the password is changed the account can do nothing else.
    let mut sari = Client::new(router.clone());
    assert_eq!(sari.login("sari.p", TEMP).await.status, StatusCode::OK);
    let me = sari.get("/api/v1/auth/me").await;
    assert_eq!(me.body["must_change_password"], true);
    assert_eq!(me.body["facilities"][0]["permissions"], json!([]));
    let units = format!("/api/v1/facilities/{facility}/units");
    assert_eq!(sari.get(&units).await.status, StatusCode::FORBIDDEN);
    // Nor can it add a sign-in method of its own yet.
    for path in [
        "/api/v1/auth/mfa/totp/setup",
        "/api/v1/auth/passkeys/register/start",
    ] {
        let res = sari.post(path, json!({})).await;
        assert_eq!(
            res.body["error"]["code"], "auth.password_change_required",
            "{path}"
        );
    }

    let res = sari
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": "salah-salah-salah", "new_password": NEW }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "auth.current_password_invalid");
    let res = sari
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": TEMP, "new_password": TEMP }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "auth.password_unchanged");
    let res = sari
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": TEMP, "new_password": NEW }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    assert_eq!(sari.get(&units).await.status, StatusCode::OK);
    let me = sari.get("/api/v1/auth/me").await;
    assert_eq!(me.body["must_change_password"], false);

    // The admin resets the password: Sari is signed out and must change it again.
    let res = admin
        .post(
            &format!("{users}/{sari_id}/reset-password"),
            json!({ "temporary_password": TEMP }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.body);
    assert_eq!(
        sari.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    let mut again = Client::new(router.clone());
    assert_eq!(
        again.login("sari.p", NEW).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(again.login("sari.p", TEMP).await.status, StatusCode::OK);
    let notices = again.get("/api/v1/auth/notifications").await;
    let kinds: Vec<&str> = notices.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["kind"].as_str().unwrap())
        .collect();
    assert!(kinds.contains(&"password_reset"), "{kinds:?}");
    assert!(kinds.contains(&"password_changed"), "{kinds:?}");

    // Deactivated: signed out and unable to sign in.
    let res = admin
        .send("POST", &format!("{users}/{sari_id}/deactivate"), None, true)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["is_active"], false);
    assert_eq!(
        again.get("/api/v1/auth/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        Client::new(router.clone())
            .login("sari.p", TEMP)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let res = admin
        .send("POST", &format!("{users}/{sari_id}/activate"), None, true)
        .await;
    assert_eq!(res.body["is_active"], true);

    // Admins cannot lock themselves out.
    let admin_id = admin.get("/api/v1/auth/me").await.body["user_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let res = admin
        .send(
            "POST",
            &format!("{users}/{admin_id}/deactivate"),
            None,
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "iam.cannot_change_self");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn nobody_grants_a_permission_they_do_not_hold(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut admin = Client::new(router.clone());
    let facility = setup_and_login(&mut admin).await;
    let roles_url = format!("/api/v1/facilities/{facility}/roles");
    let users = format!("/api/v1/facilities/{facility}/users");

    // A facility role that may manage users and units, but not tariffs.
    let res = admin
        .post(
            &roles_url,
            json!({ "name": "Kepala ruang", "permissions": [
                "iam.user.read", "iam.user.manage", "core.unit.read", "core.unit.manage", "core.facility.read"
            ] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    assert_eq!(res.body["is_system"], false);
    let head = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            &roles_url,
            json!({ "name": "Rusak", "permissions": ["nowhere.thing.do"] }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "iam.permission_unknown");

    let all = roles(&mut admin, &facility).await;
    let res = admin
        .post(
            &users,
            json!({ "username": "kepala", "display_name": "Kepala Ruang",
                    "temporary_password": TEMP, "role_ids": [head] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let mut kepala = Client::new(router.clone());
    kepala.login("kepala", TEMP).await;
    kepala
        .post(
            "/api/v1/auth/password",
            json!({ "current_password": TEMP, "new_password": NEW }),
        )
        .await;

    // Granting staff is fine; granting the facility admin role is not.
    let staff = role_id(&all, "staff");
    let admin_role = role_id(&all, "facility_admin");
    let res = kepala
        .post(
            &users,
            json!({ "username": "petugas", "display_name": "Petugas",
                    "temporary_password": TEMP, "role_ids": [staff] }),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::FORBIDDEN,
        "staff can read tariffs: {}",
        res.body
    );
    let res = kepala
        .post(
            &users,
            json!({ "username": "petugas", "display_name": "Petugas",
                    "temporary_password": TEMP, "role_ids": [admin_role] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = kepala
        .post(
            &users,
            json!({ "username": "petugas", "display_name": "Petugas",
                    "temporary_password": TEMP, "role_ids": [head] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);

    // Roles are not managed without iam.role.manage, system roles never.
    let res = kepala
        .post(
            &roles_url,
            json!({ "name": "X", "permissions": ["core.unit.read"] }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .send(
            "PUT",
            &format!("{roles_url}/{staff}"),
            Some(json!({ "name": "Staf", "permissions": ["core.unit.read"] })),
            true,
        )
        .await;
    assert_eq!(res.body["error"]["code"], "iam.role_is_system");

    // A role in use cannot be deleted; an unused one can.
    let res = admin
        .send("DELETE", &format!("{roles_url}/{head}"), None, true)
        .await;
    assert_eq!(res.body["error"]["code"], "iam.role_in_use");
    let res = admin
        .post(
            &roles_url,
            json!({ "name": "Kasir", "permissions": ["core.tariff.read"] }),
        )
        .await;
    let kasir = res.body["id"].as_str().unwrap().to_owned();
    let res = admin
        .send(
            "PUT",
            &format!("{roles_url}/{kasir}"),
            Some(json!({ "name": "Kasir rawat jalan", "permissions": ["core.tariff.read", "core.tariff.manage"] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(
        res.body["permissions"],
        json!(["core.tariff.manage", "core.tariff.read"])
    );
    let res = admin
        .send("DELETE", &format!("{roles_url}/{kasir}"), None, true)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    // Changing a user's roles: removing every role takes them out of the facility.
    let list = admin.get(&users).await.body["items"]
        .as_array()
        .unwrap()
        .clone();
    let petugas = list.iter().find(|u| u["username"] == "petugas").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let res = admin
        .send(
            "PUT",
            &format!("{users}/{petugas}"),
            Some(json!({ "display_name": "Petugas Loket", "role_ids": [staff] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["display_name"], "Petugas Loket");
    assert_eq!(res.body["role_ids"], json!([staff]));
    let res = admin
        .send(
            "PUT",
            &format!("{users}/{petugas}"),
            Some(json!({ "display_name": "Petugas Loket", "role_ids": [] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(
        admin.get(&users).await.body["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
