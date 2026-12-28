// SPDX-License-Identifier: AGPL-3.0-or-later
//! A SATUSEHAT server that knows every patient and practitioner and accepts
//! every bundle.

use super::serve;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Its URL and the bundles it received.
pub async fn mock_satusehat() -> (String, Arc<Mutex<Vec<Value>>>) {
    let bundles = Arc::new(Mutex::new(Vec::new()));
    let b = bundles.clone();
    let app = Router::new()
        .route(
            "/oauth2/v1/accesstoken",
            post(|| async { Json(json!({ "access_token": "tok", "expires_in": "3599" })) }),
        )
        .route(
            "/fhir-r4/v1/Patient",
            get(|| async { Json(json!({ "entry": [{ "resource": { "id": "P02478375538" } }] })) }),
        )
        .route(
            "/fhir-r4/v1/Practitioner",
            get(|| async { Json(json!({ "entry": [{ "resource": { "id": "N10000001" } }] })) }),
        )
        .route(
            "/fhir-r4/v1",
            post(move |Json(bundle): Json<Value>| {
                let b = b.clone();
                async move {
                    let entry: Vec<Value> = bundle["entry"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(i, e)| {
                            json!({ "response": { "status": "201 Created",
                                "resourceType": e["resource"]["resourceType"],
                                "resourceID": format!("id-{i}") } })
                        })
                        .collect();
                    b.lock().unwrap().push(bundle);
                    Json(json!({ "resourceType": "Bundle", "type": "transaction-response", "entry": entry }))
                        .into_response()
                }
            }),
        );
    (serve(app).await, bundles)
}
