// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rosela as an OpenID Connect provider: discovery, registering
//! applications, the authorization code flow for a confidential and a
//! public (PKCE) client, ID token signatures, user info and turning an
//! application off. Every account and application here is made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::body::Body;
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use common::*;
use http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tower::ServiceExt;

const ISSUER: &str = "https://simrs.rs.example";

/// Posts a form to the token endpoint, as an application's server does.
async fn token(
    c: &Client,
    form: &[(&str, &str)],
    basic: Option<(&str, &str)>,
) -> (StatusCode, Value) {
    let body: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    let mut req = Request::post("/api/v1/sso/token")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some((id, secret)) = basic {
        req = req.header(
            header::AUTHORIZATION,
            format!("Basic {}", STANDARD.encode(format!("{id}:{secret}"))),
        );
    }
    let res = c
        .router
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn userinfo(c: &mut Client, access: &str) -> Res {
    let bearer = format!("Bearer {access}");
    c.send_with(
        "GET",
        "/api/v1/sso/userinfo",
        None,
        false,
        &[("authorization", &bearer)],
    )
    .await
}

fn location(res: &Res) -> String {
    res.headers[header::LOCATION].to_str().unwrap().to_owned()
}

fn query(url: &str, key: &str) -> Option<String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn applications_sign_staff_in_with_rosela(pool: PgPool) {
    let (_app, router) = app_with(pool.clone(), |c| {
        c.sso_provider.issuer = Some(format!("{ISSUER}/"));
    })
    .await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let mut nurse = user_with_role(&mut admin, &f, "perawat", "nurse").await;

    // Discovery and keys.
    let res = admin.get("/.well-known/openid-configuration").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["issuer"], ISSUER);
    assert_eq!(
        res.body["token_endpoint"],
        format!("{ISSUER}/api/v1/sso/token")
    );
    assert_eq!(
        res.body["code_challenge_methods_supported"],
        json!(["S256"])
    );
    let res = admin.get("/api/v1/sso/jwks").await;
    let key = res.body["keys"][0].clone();
    assert_eq!(key["alg"], "ES256", "{}", res.body);
    let mut public = vec![4u8];
    public.extend(URL_SAFE_NO_PAD.decode(key["x"].as_str().unwrap()).unwrap());
    public.extend(URL_SAFE_NO_PAD.decode(key["y"].as_str().unwrap()).unwrap());

    // Registering applications.
    let res = nurse.get("/api/v1/sso/clients").await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = admin
        .post(
            "/api/v1/sso/clients",
            json!({ "client_id": "lab-app", "name": "LIS Laboratorium",
                    "redirect_uris": ["http://lab.example/callback"], "confidential": true }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "sso.redirect_uri_invalid");
    let res = admin
        .post(
            "/api/v1/sso/clients",
            json!({ "client_id": "lab-app", "name": "LIS Laboratorium",
                    "redirect_uris": ["https://lab.rs.example/callback"], "confidential": true }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    let lab = res.body["client"]["id"].as_str().unwrap().to_owned();
    let secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let res = admin
        .post(
            "/api/v1/sso/clients",
            json!({ "client_id": "lab-app", "name": "Lagi",
                    "redirect_uris": ["https://lab.rs.example/callback"], "confidential": true }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "sso.client_id_taken");
    let res = admin
        .post(
            "/api/v1/sso/clients",
            json!({ "client_id": "mobile-app", "name": "Aplikasi perawat",
                    "redirect_uris": ["http://127.0.0.1:7777/cb"], "confidential": false }),
        )
        .await;
    assert!(res.body["client_secret"].is_null(), "{}", res.body);
    let res = admin.get("/api/v1/sso/clients").await;
    assert!(!res.body.to_string().contains(&secret));

    let authorize = |client: &str, redirect: &str, extra: &str| {
        let redirect: String = url::form_urlencoded::byte_serialize(redirect.as_bytes()).collect();
        format!(
            "/api/v1/sso/authorize?response_type=code&client_id={client}&redirect_uri={redirect}{extra}"
        )
    };
    let lab_cb = "https://lab.rs.example/callback";

    // Wrong client or redirect: nothing is sent back.
    let mut anonymous = Client::new(router.clone());
    let res = anonymous
        .get(&authorize("nope", lab_cb, "&scope=openid"))
        .await;
    assert_eq!(res.body["error"]["code"], "sso.client_invalid");
    let res = anonymous
        .get(&authorize(
            "lab-app",
            "https://evil.example/cb",
            "&scope=openid",
        ))
        .await;
    assert_eq!(res.body["error"]["code"], "sso.redirect_uri_invalid");
    // Other errors go back to the application.
    let res = anonymous
        .get(&authorize("lab-app", lab_cb, "&scope=profile&state=s1"))
        .await;
    assert_eq!(res.status, StatusCode::SEE_OTHER);
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("invalid_scope")
    );
    assert_eq!(query(&location(&res), "state").as_deref(), Some("s1"));
    let res = anonymous
        .get(&authorize(
            "mobile-app",
            "http://127.0.0.1:7777/cb",
            "&scope=openid",
        ))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("invalid_request")
    );
    let res = anonymous
        .get(&authorize("lab-app", lab_cb, "&scope=openid&prompt=none"))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("login_required")
    );
    // Nobody signed in: the sign-in page, then back here.
    let res = anonymous
        .get(&authorize("lab-app", lab_cb, "&scope=openid"))
        .await;
    let to = location(&res);
    assert!(
        to.starts_with("/login?next=%2Fapi%2Fv1%2Fsso%2Fauthorize%3F"),
        "{to}"
    );

    // Until a temporary password is replaced, no code goes to an application.
    let set_temporary = |on: bool| {
        sqlx::query(
            "UPDATE iam.user_account SET must_change_password = $1 WHERE username = 'perawat'",
        )
        .bind(on)
        .execute(&pool)
    };
    set_temporary(true).await.unwrap();
    let res = nurse
        .get(&authorize("lab-app", lab_cb, "&scope=openid"))
        .await;
    assert!(
        location(&res).starts_with("/login?next="),
        "{}",
        location(&res)
    );
    let res = nurse
        .get(&authorize("lab-app", lab_cb, "&scope=openid&prompt=none"))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("login_required")
    );
    set_temporary(false).await.unwrap();

    // The nurse is signed in: a code comes back with the state.
    let res = nurse
        .get(&authorize(
            "lab-app",
            lab_cb,
            "&scope=openid%20profile&state=xyz&nonce=n-123",
        ))
        .await;
    assert_eq!(res.status, StatusCode::SEE_OTHER, "{}", res.body);
    let back = location(&res);
    assert!(back.starts_with(lab_cb), "{back}");
    assert_eq!(query(&back, "state").as_deref(), Some("xyz"));
    let code = query(&back, "code").unwrap();

    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", lab_cb),
    ];
    let (status, body) = token(&admin, &form, Some(("lab-app", "salah"))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "invalid_client");
    let (status, body) = token(&admin, &form, Some(("lab-app", &secret))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["token_type"], "Bearer");
    let claims = rosela_auth::jws::verify(body["id_token"].as_str().unwrap(), &public).unwrap();
    assert_eq!(claims["iss"], ISSUER);
    assert_eq!(claims["aud"], "lab-app");
    assert_eq!(claims["nonce"], "n-123");
    assert_eq!(claims["preferred_username"], "perawat");
    let access = body["access_token"].as_str().unwrap().to_owned();
    let mut app_server = Client::new(router.clone());
    let res = userinfo(&mut app_server, &access).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["sub"], claims["sub"]);
    assert_eq!(res.body["preferred_username"], "perawat");
    let res = userinfo(&mut app_server, "bukan-token").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    // A code works once, and presenting it again ends the token it gave.
    let (status, body) = token(&admin, &form, Some(("lab-app", &secret))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "invalid_grant");
    let res = userinfo(&mut app_server, &access).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let replays: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit.event WHERE action = 'sso.code_replayed'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(replays, 1);

    // prompt=login and max_age ask for a fresh sign-in.
    let res = nurse
        .get(&authorize("lab-app", lab_cb, "&scope=openid&prompt=login"))
        .await;
    let to = location(&res);
    assert!(to.starts_with("/login?next="), "{to}");
    let next = url::form_urlencoded::parse(to.split_once('?').unwrap().1.as_bytes())
        .find(|(k, _)| k == "next")
        .unwrap()
        .1
        .into_owned();
    assert!(!next.contains("prompt"), "{next}");
    assert!(next.contains("max_age=600"), "{next}");
    // Signed in less than ten minutes ago: the request comes back with a code.
    let res = nurse.get(&next).await;
    assert!(
        query(&location(&res), "code").is_some(),
        "{}",
        location(&res)
    );
    let res = nurse
        .get(&authorize(
            "lab-app",
            lab_cb,
            "&scope=openid&prompt=login%20none",
        ))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("invalid_request")
    );
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let res = nurse
        .get(&authorize(
            "lab-app",
            lab_cb,
            "&scope=openid&max_age=0&prompt=none",
        ))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("login_required")
    );

    // An application that is not the hospital's own asks first.
    let res = admin
        .post(
            "/api/v1/sso/clients",
            json!({ "client_id": "vendor-lab", "name": "Lab Rekanan",
                    "redirect_uris": ["https://vendor.example/cb"], "confidential": true,
                    "first_party": false }),
        )
        .await;
    assert_eq!(res.body["client"]["first_party"], false, "{}", res.body);
    let vendor_secret = res.body["client_secret"].as_str().unwrap().to_owned();
    let vendor_cb = "https://vendor.example/cb";
    let start = authorize("vendor-lab", vendor_cb, "&scope=openid%20profile&state=v1");
    let res = nurse
        .get(&authorize(
            "vendor-lab",
            vendor_cb,
            "&scope=openid&prompt=none",
        ))
        .await;
    assert_eq!(
        query(&location(&res), "error").as_deref(),
        Some("consent_required")
    );
    let res = nurse.get(&start).await;
    let page = location(&res);
    assert!(page.starts_with("/sso/consent?"), "{page}");
    let res = nurse
        .get("/api/v1/sso/consent?client_id=vendor-lab&scope=openid%20profile")
        .await;
    assert_eq!(res.body["name"], "Lab Rekanan", "{}", res.body);
    assert_eq!(res.body["scopes"], json!(["openid", "profile"]));
    let request: serde_json::Map<String, Value> =
        url::form_urlencoded::parse(page.split_once('?').unwrap().1.as_bytes())
            .map(|(k, v)| (k.into_owned(), json!(v)))
            .collect();
    let res = nurse
        .post(
            "/api/v1/sso/consent",
            json!({ "request": request, "approve": false }),
        )
        .await;
    let denied = res.body["redirect"].as_str().unwrap().to_owned();
    assert!(denied.starts_with(vendor_cb), "{}", res.body);
    assert_eq!(query(&denied, "error").as_deref(), Some("access_denied"));
    assert_eq!(query(&denied, "state").as_deref(), Some("v1"));
    let res = nurse
        .post(
            "/api/v1/sso/consent",
            json!({ "request": request, "approve": true }),
        )
        .await;
    let back = res.body["redirect"].as_str().unwrap().to_owned();
    assert!(back.starts_with("/api/v1/sso/authorize?"), "{}", res.body);
    let res = nurse.get(&back).await;
    let code = query(&location(&res), "code").unwrap();
    let (status, _) = token(
        &admin,
        &[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", vendor_cb),
        ],
        Some(("vendor-lab", &vendor_secret)),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // Once allowed, it is not asked again, unless the request says so.
    let res = nurse.get(&start).await;
    assert!(
        query(&location(&res), "code").is_some(),
        "{}",
        location(&res)
    );
    let res = nurse
        .get(&authorize(
            "vendor-lab",
            vendor_cb,
            "&scope=openid&prompt=consent",
        ))
        .await;
    assert!(location(&res).starts_with("/sso/consent?"));
    assert!(!location(&res).contains("prompt"));

    // A public client proves itself with PKCE.
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk-rosela";
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mobile_cb = "http://127.0.0.1:7777/cb";
    let start = authorize(
        "mobile-app",
        mobile_cb,
        &format!("&scope=openid&code_challenge={challenge}&code_challenge_method=S256"),
    );
    let res = nurse.get(&start).await;
    let code = query(&location(&res), "code").unwrap();
    let (status, body) = token(
        &admin,
        &[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", mobile_cb),
            ("client_id", "mobile-app"),
            (
                "code_verifier",
                "salah-verifier-yang-cukup-panjang-untuk-diuji-123",
            ),
        ],
        None,
    )
    .await;
    assert_eq!(body["error"], "invalid_grant", "{body}");
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let res = nurse.get(&start).await;
    let code = query(&location(&res), "code").unwrap();
    let (status, body) = token(
        &admin,
        &[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", mobile_cb),
            ("client_id", "mobile-app"),
            ("code_verifier", verifier),
        ],
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let claims = rosela_auth::jws::verify(body["id_token"].as_str().unwrap(), &public).unwrap();
    // Without the profile scope there are no names.
    assert!(claims.get("preferred_username").is_none());

    // Turning the lab application off ends its tokens.
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/sso/clients/{lab}"),
            Some(
                json!({ "name": "LIS Laboratorium", "redirect_uris": [lab_cb],
                         "is_active": false }),
            ),
            true,
        )
        .await;
    assert_eq!(res.body["is_active"], false, "{}", res.body);
    let res = userinfo(&mut app_server, &access).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = admin
        .post(&format!("/api/v1/sso/clients/{lab}/secret"), json!({}))
        .await;
    assert!(res.body["client_secret"].is_string(), "{}", res.body);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn the_provider_is_off_without_an_issuer(pool: PgPool) {
    let (_app, router) = app(pool).await;
    let mut c = Client::new(router);
    let res = c.get("/.well-known/openid-configuration").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    let res = c.get("/api/v1/sso/authorize?client_id=x").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
}
