// SPDX-License-Identifier: AGPL-3.0-or-later
//! Attendance by card and by attendance machine. All staff here are made up.
#![allow(clippy::unwrap_used)]

mod common;

use axum::Router;
use axum::body::Body;
use common::*;
use http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

fn error(res: &Res) -> &Value {
    &res.body["error"]["code"]
}

fn items(res: &Res) -> &Vec<Value> {
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{}", res.body))
}

async fn employee(admin: &mut Client, f: &str, number: &str, name: &str) -> String {
    let url = format!("/api/v1/facilities/{f}/employees");
    let body = json!({ "employee_number": number, "full_name": name, "profession": "Perawat" });
    let e = post_ok(admin, &url, body).await;
    e["id"].as_str().unwrap().to_owned()
}

/// A day counted from today in the facility's time zone.
async fn day(pool: &PgPool, from_today: i32) -> String {
    sqlx::query_scalar(
        "SELECT ((now() AT TIME ZONE time_zone)::date + $1)::text FROM core.facility LIMIT 1",
    )
    .bind(from_today)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// A request as an attendance machine makes it: plain text both ways.
async fn machine(router: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, String) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::from(body.to_owned()))
        .unwrap();
    let res = router.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

/// Day, in and out on the facility's clock, minutes late and early, source.
async fn attendance(
    pool: &PgPool,
    employee: &str,
) -> Vec<(String, String, String, i32, i32, String)> {
    sqlx::query_as(
        "SELECT a.day::text, to_char(a.clock_in_at AT TIME ZONE f.time_zone, 'HH24:MI'),
                coalesce(to_char(a.clock_out_at AT TIME ZONE f.time_zone, 'HH24:MI'), '-'),
                a.late_minutes, a.early_minutes, a.source
         FROM hr.attendance a JOIN core.facility f ON f.id = a.facility_id
         WHERE a.employee_id = $1::uuid ORDER BY a.day",
    )
    .bind(employee)
    .fetch_all(pool)
    .await
    .unwrap()
}

fn row(
    day: &str,
    come: &str,
    go: &str,
    late: i32,
    early: i32,
) -> (String, String, String, i32, i32, String) {
    let (day, come, go) = (day.to_owned(), come.to_owned(), go.to_owned());
    (day, come, go, late, early, "machine".into())
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_card_clocks_in_and_out(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}/hr/clock");
    let nurse = employee(&mut admin, &f, "P-1", "Perawat Contoh").await;
    let mut cashier = user_with_role(&mut admin, &f, "kasir", "cashier").await;
    let res = cashier.get(&format!("{base}/staff")).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let card = format!("{base}/staff/{nurse}/card");
    let first = admin.post(&card, json!({ "issue": true })).await;
    let second = admin.post(&card, json!({ "issue": true })).await;
    let code = |r: &Res| r.body["card_code"].as_str().unwrap().to_owned();
    assert_eq!(code(&second).len(), 12);
    assert_ne!(code(&first), code(&second));

    let kiosk = paired_device(&mut admin, &f, "kiosk").await;
    let station = paired_device(&mut admin, &f, "attendance_station").await;
    let mut d = Client::new(admin.router.clone());
    let scan = "/api/v1/devices/attendance/scan";
    let with = |c: String| Some(json!({ "code": c }));
    let as_station = [("authorization", station.as_str())];
    let as_kiosk = [("authorization", kiosk.as_str())];
    let res = d
        .send_with("POST", scan, with(code(&second)), false, &as_kiosk)
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let lost = with(code(&first));
    let res = d.send_with("POST", scan, lost, false, &as_station).await;
    assert_eq!(error(&res), "hr.clock_card_unknown");

    // In; the same scan again; then out some hours later.
    let typed = with(format!(" {} ", code(&second).to_lowercase()));
    let res = d
        .send_with("POST", scan, typed.clone(), false, &as_station)
        .await;
    assert_eq!(res.body["result"], "clocked_in", "{}", res.body);
    assert_eq!(res.body["employee_name"], "Perawat Contoh");
    let res = d
        .send_with("POST", scan, typed.clone(), false, &as_station)
        .await;
    assert_eq!(res.body["result"], "clocked_in");
    let scans = |pool: PgPool| async move {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM hr.punch")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    assert_eq!(scans(pool.clone()).await, 1);
    for (back, result) in [("2 minutes", "again"), ("3 hours", "clocked_out")] {
        for table in [
            "hr.punch SET punched_at = punched_at",
            "hr.attendance SET clock_in_at = clock_in_at",
        ] {
            sqlx::query(&format!("UPDATE {table} - interval '{back}'"))
                .execute(&pool)
                .await
                .unwrap();
        }
        let res = d
            .send_with("POST", scan, typed.clone(), false, &as_station)
            .await;
        assert_eq!(res.body["result"], result, "{}", res.body);
    }

    let end = admin.post(&card, json!({ "issue": false })).await;
    assert!(end.body["card_code"].is_null());
    let res = d.send_with("POST", scan, typed, false, &as_station).await;
    assert_eq!(error(&res), "hr.clock_card_unknown");
    // Nobody passes a clock-in off as one of a machine.
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/hr/me/clock-in"),
            json!({ "source": "machine" }),
        )
        .await;
    assert_ne!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_machine_sends_what_it_recorded(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let hr = format!("/api/v1/facilities/{f}/hr");
    let base = format!("{hr}/clock");
    let nurse = employee(&mut admin, &f, "P-1", "Perawat Malam").await;
    let clerk = employee(&mut admin, &f, "P-2", "Petugas Contoh").await;
    let (old, d3, d2, d1) = (
        day(&pool, -400).await,
        day(&pool, -3).await,
        day(&pool, -2).await,
        day(&pool, -1).await,
    );

    // Two nights, and the shift that follows starts in the afternoon.
    let shift = |code: &str, from: &str, to: &str| json!({ "code": code, "name": code, "starts_at": from, "ends_at": to, "grace_minutes": 5 });
    let shifts = format!("{hr}/shifts");
    let night = post_ok(&mut admin, &shifts, shift("M", "21:00", "07:00")).await;
    let noon = post_ok(&mut admin, &shifts, shift("S", "14:00", "21:00")).await;
    let entries: Vec<Value> = [(&d3, &night), (&d2, &night), (&d1, &noon)]
        .iter()
        .map(|(d, s)| json!({ "employee_id": nurse, "day": d, "shift_id": s["id"] }))
        .collect();
    let res = admin
        .send(
            "PUT",
            &format!("{hr}/roster"),
            Some(json!({ "entries": entries })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);

    let hello = "/iclock/cdata?SN=ABC12345&options=all&pushver=2.4.1";
    let (status, _) = machine(&router, "GET", hello, "").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "not registered yet");
    let mut reg = json!({ "name": "Pintu belakang", "serial_number": "abc12345", "since": d3,
                          "is_active": true });
    let m = post_ok(&mut admin, &format!("{base}/machines"), reg.clone()).await;
    let res = admin.post(&format!("{base}/machines"), reg.clone()).await;
    assert_eq!(error(&res), "hr.clock_serial_taken");
    let (status, text) = machine(&router, "GET", hello, "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(text.starts_with("GET OPTION FROM: ABC12345\n"), "{text}");
    assert!(text.contains("ATTLOGStamp=0\n") && text.contains("TimeZone=7\n"));

    // Numbers first, names later: scans wait until someone owns the number.
    let post = |table: &str| format!("/iclock/cdata?SN=ABC12345&table={table}&Stamp=77");
    let log = format!(
        "7\t{old} 08:00:00\t0\t1\n\
         007\t{d3} 20:50:00\t0\t1\t0\t0\n7\t{d2} 06:30:00\t1\t1\t0\t0\n\
         7\t{d2} 21:12:00\t0\t1\t0\t0\n7\t{d1} 07:05:00\t1\t1\t0\t0\n\
         7\t{d1} 13:55:00\t0\t1\t0\t0\n7\t{d1} 13:56:00\t0\t1\t0\t0\n7\t{d1} 21:10:00\t0\t1\t0\t0\n\
         9\t{d2} 22:00:00\t0\t15\n9\t{d1} 06:00:00\t0\t15\nnot a record\n"
    );
    let (_, text) = machine(&router, "POST", &post("ATTLOG"), &log).await;
    assert_eq!(text, "OK: 11");
    let (_, text) = machine(&router, "POST", &post("ATTLOG"), &log).await;
    assert_eq!(text, "OK: 11", "sent twice, kept once");
    let (_, text) = machine(&router, "GET", hello, "").await;
    assert!(text.contains("ATTLOGStamp=77\n"));
    assert!(attendance(&pool, &nurse).await.is_empty());
    let unknown = admin.get(&format!("{base}/unknown-pins")).await;
    assert_eq!(items(&unknown).len(), 2);

    let pin = |e: &str| format!("{base}/staff/{e}/pin");
    let seven = json!({ "machine_pin": "0007" });
    let res = admin
        .send("PUT", &pin(&nurse), Some(seven.clone()), true)
        .await;
    assert_eq!(res.body["machine_pin"], "7", "{}", res.body);
    let res = admin.send("PUT", &pin(&clerk), Some(seven), true).await;
    assert_eq!(error(&res), "hr.clock_pin_taken");
    assert_eq!(
        attendance(&pool, &nurse).await,
        [
            row(&d3, "20:50", "06:30", 0, 30),
            row(&d2, "21:12", "07:05", 7, 0),
            row(&d1, "13:55", "21:10", 0, 0),
        ]
    );
    // Without a roster a night is still one day.
    let nine = json!({ "machine_pin": "9" });
    admin.send("PUT", &pin(&clerk), Some(nine), true).await;
    assert_eq!(
        attendance(&pool, &clerk).await,
        [row(&d2, "22:00", "06:00", 0, 0)]
    );

    // What HR corrected stays, whatever comes in late.
    sqlx::query(
        "UPDATE hr.attendance SET corrected_by = (SELECT id FROM iam.user_account LIMIT 1),
                 correction = 'Contoh' WHERE employee_id = $1::uuid",
    )
    .bind(&clerk)
    .execute(&pool)
    .await
    .unwrap();
    let late = json!({ "content": format!("  9\t{d1} 06:20:00\t1\t0\t1\t0\r\n") });
    let file = format!("{base}/machines/{}/log", m["id"].as_str().unwrap());
    let res = admin.post(&file, late.clone()).await;
    assert_eq!(
        (&res.body["added"], &res.body["lines"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(admin.post(&file, late).await.body["added"], 0);
    assert_eq!(
        attendance(&pool, &clerk).await,
        [row(&d2, "22:00", "06:00", 0, 0)]
    );
    let res = admin.post(&file, json!({ "content": "%PDF-1.7" })).await;
    assert_eq!(error(&res), "hr.clock_log_unreadable");

    // Fingerprints, photos and names are taken so the machine is content,
    // and are nowhere afterwards.
    let secret = "FP PIN=7\tFID=6\tSize=1\tValid=1\tTMP=TEMPLATEOFAFINGER";
    for table in ["OPERLOG", "ATTPHOTO", "BIODATA", "options"] {
        let (status, text) = machine(&router, "POST", &post(table), secret).await;
        assert_eq!((status, text.as_str()), (StatusCode::OK, "OK"), "{table}");
    }
    let kept: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM hr.punch p WHERE p::text LIKE '%TEMPLATE%')
              + (SELECT count(*) FROM audit.event e WHERE e::text LIKE '%TEMPLATE%')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kept, 0);
    let (_, text) = machine(&router, "GET", "/iclock/getrequest?SN=ABC12345", "").await;
    assert_eq!(text, "OK");

    // From elsewhere, or switched off, it is a stranger.
    let one = format!("{base}/machines/{}", m["id"].as_str().unwrap());
    reg["network"] = json!("kantor");
    let res = admin.send("PUT", &one, Some(reg.clone()), true).await;
    assert_eq!(error(&res), "hr.clock_network_invalid");
    for (key, value) in [
        ("network", json!("192.0.2.0/24")),
        ("is_active", json!(false)),
    ] {
        let mut other = reg.clone();
        other["network"] = Value::Null;
        other[key] = value;
        let res = admin.send("PUT", &one, Some(other), true).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.body);
        let (status, _) = machine(&router, "POST", &post("ATTLOG"), &log).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{key}");
    }

    let all = admin
        .get(&format!("{base}/punches?from={d3}&to={d1}"))
        .await;
    assert_eq!(items(&all).len(), 10);
    assert_eq!(items(&all)[0]["place"], "Pintu belakang");
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn a_forgotten_clock_out_does_not_stop_the_next_day(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router.clone());
    let f = setup_and_login(&mut admin).await;
    let base = format!("/api/v1/facilities/{f}/hr/clock");
    let clerk = employee(&mut admin, &f, "P-2", "Petugas Contoh").await;
    let (d3, d2) = (day(&pool, -3).await, day(&pool, -2).await);
    let m = json!({ "name": "Lobi", "serial_number": "XYZ1", "since": d3, "is_active": true });
    post_ok(&mut admin, &format!("{base}/machines"), m).await;
    let pin = json!({ "machine_pin": "3" });
    admin
        .send("PUT", &format!("{base}/staff/{clerk}/pin"), Some(pin), true)
        .await;
    // The later day arrives first.
    for (d, t) in [(&d2, "07:30"), (&d3, "07:00"), (&d2, "15:00")] {
        let line = format!("3\t{d} {t}:00\t0\t1\n");
        machine(&router, "POST", "/iclock/cdata?SN=XYZ1&table=ATTLOG", &line).await;
    }
    assert_eq!(
        attendance(&pool, &clerk).await,
        [
            row(&d3, "07:00", "-", 0, 0),
            row(&d2, "07:30", "15:00", 0, 0)
        ]
    );
}
