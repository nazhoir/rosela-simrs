// SPDX-License-Identifier: AGPL-3.0-or-later
//! Human resources: shifts, the duty roster, clocking in and out, leave
//! and its approval, corrections and the monthly recap. All staff here are
//! made up.
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use http::StatusCode;
use serde_json::json;
use sqlx::PgPool;

async fn employee(admin: &mut Client, f: &str, number: &str, name: &str) -> String {
    let res = admin
        .post(
            &format!("/api/v1/facilities/{f}/employees"),
            json!({ "employee_number": number, "full_name": name, "profession": "Perawat" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.body);
    id(&res)
}

/// Links a user account to an employee record.
async fn link(admin: &mut Client, f: &str, username: &str, employee: &str) {
    let res = admin.get(&format!("/api/v1/facilities/{f}/users")).await;
    let u = res.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == username)
        .unwrap()
        .clone();
    let res = admin
        .send(
            "PUT",
            &format!("/api/v1/facilities/{f}/users/{}", u["id"].as_str().unwrap()),
            Some(json!({ "display_name": username, "role_ids": u["role_ids"],
                         "employee_id": employee })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
}

#[sqlx::test(migrator = "rosela_db::MIGRATOR")]
async fn shifts_roster_attendance_and_leave(pool: PgPool) {
    let (_app, router) = app(pool.clone()).await;
    let mut admin = Client::new(router);
    let f = setup_and_login(&mut admin).await;
    let api = |p: &str| format!("/api/v1/facilities/{f}/hr/{p}");
    let day = |offset: i32| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT (((now() AT TIME ZONE time_zone)::date) + $1)::text FROM core.facility LIMIT 1",
            )
            .bind(offset)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let today = day(0).await;
    let tomorrow = day(1).await;
    let yesterday = day(-1).await;

    let rina = employee(&mut admin, &f, "P-001", "Rina Perawat").await;
    let dewi = employee(&mut admin, &f, "P-002", "Dewi Perawat").await;
    let mut nurse = user_with_role(&mut admin, &f, "rina", "nurse").await;
    let mut other = user_with_role(&mut admin, &f, "dewi", "nurse").await;
    let mut hr = user_with_role(&mut admin, &f, "sdm", "hr_officer").await;
    let mut stranger = user_with_role(&mut admin, &f, "tamu", "nurse").await;
    link(&mut admin, &f, "rina", &rina).await;
    link(&mut admin, &f, "dewi", &dewi).await;

    // Shifts.
    let res = nurse
        .post(
            &api("shifts"),
            json!({ "code": "P", "name": "Pagi", "starts_at": "07:00", "ends_at": "14:00" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = hr
        .post(
            &api("shifts"),
            json!({ "code": "pagi-1", "name": "Pagi", "starts_at": "07:00", "ends_at": "14:00" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "hr.shift_code_invalid");
    let res = hr
        .post(
            &api("shifts"),
            json!({ "code": "p", "name": "Pagi", "starts_at": "07:00", "ends_at": "14:00",
                    "grace_minutes": 10 }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["code"], "P");
    let pagi = id(&res);
    let res = hr
        .post(
            &api("shifts"),
            json!({ "code": "M", "name": "Malam", "starts_at": "21:00", "ends_at": "07:00" }),
        )
        .await;
    let malam = id(&res);
    let res = hr
        .post(
            &api("shifts"),
            json!({ "code": "P", "name": "Pagi lagi", "starts_at": "07:00", "ends_at": "14:00" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "hr.shift_code_taken");

    // The roster.
    let res = hr
        .send(
            "PUT",
            &api("roster"),
            Some(json!({ "entries": [
                { "employee_id": rina, "day": today, "shift_id": pagi },
                { "employee_id": rina, "day": tomorrow, "shift_id": malam },
                { "employee_id": dewi, "day": today, "shift_id": pagi },
                { "employee_id": dewi, "day": tomorrow, "shift_id": pagi }
            ] })),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["entries"].as_array().unwrap().len(), 4);
    let res = hr
        .send(
            "PUT",
            &api("roster"),
            Some(
                json!({ "entries": [{ "employee_id": dewi, "day": tomorrow, "shift_id": null }] }),
            ),
            true,
        )
        .await;
    // Only Rina is left on tomorrow's roster.
    let entries = res.body["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{}", res.body);
    assert_eq!(entries[0]["employee_id"], rina.as_str());

    // Clocking in and out as oneself.
    let res = stranger.get(&api("me")).await;
    assert_eq!(res.body["error"]["code"], "hr.no_employee");
    let res = nurse.get(&api("me")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["today_shift"]["code"], "P");
    assert_eq!(res.body["annual_leave"]["remaining"], 12);
    assert!(res.body["open"].is_null());
    let res = nurse.post(&api("me/clock-out"), json!({})).await;
    assert_eq!(res.body["error"]["code"], "hr.not_clocked_in");
    let res = nurse
        .post(&api("me/clock-in"), json!({ "source": "web" }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["shift_code"], "P");
    let attendance = id(&res);
    let res = nurse
        .post(&api("me/clock-in"), json!({ "source": "web" }))
        .await;
    assert_eq!(res.body["error"]["code"], "hr.already_clocked_in");
    let res = nurse.get(&api("me")).await;
    assert_eq!(res.body["open"]["id"], attendance.as_str());
    let res = nurse.post(&api("me/clock-out"), json!({})).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert!(res.body["clock_out_at"].is_string());
    let res = nurse
        .post(&api("me/clock-in"), json!({ "source": "mobile" }))
        .await;
    assert_eq!(res.body["error"]["code"], "hr.attendance_exists");

    // HR corrects the times: 15 minutes late after the grace, 30 early.
    let at = |t: &str| {
        let pool = pool.clone();
        let t = t.to_owned();
        async move {
            sqlx::query_scalar::<_, String>(
                "SELECT to_char((((now() AT TIME ZONE time_zone)::date + $1::time)
                                 AT TIME ZONE time_zone) AT TIME ZONE 'UTC',
                                'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
                 FROM core.facility LIMIT 1",
            )
            .bind(t)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let correction = json!({ "clock_in_at": at("07:25").await, "clock_out_at": at("13:30").await,
                             "reason": "Lupa presensi, sesuai buku jaga" });
    let res = nurse
        .send(
            "PUT",
            &api(&format!("attendance/{attendance}")),
            Some(correction.clone()),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = hr
        .send(
            "PUT",
            &api(&format!("attendance/{attendance}")),
            Some(correction),
            true,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["late_minutes"], 15);
    assert_eq!(res.body["early_minutes"], 30);
    assert_eq!(res.body["correction"], "Lupa presensi, sesuai buku jaga");

    // Leave: counted in rostered days, checked against the entitlement.
    // Annual leave stays within one calendar year and is charged to the year
    // it falls in, so near the end of December the dates below are kept in
    // tomorrow's year and the balance checks follow the year the leave is in.
    let leave_year = tomorrow[..4].to_owned();
    let leave_last_day = std::cmp::min(day(3).await, format!("{leave_year}-12-31"));
    let leave_this_year = today[..4] == leave_year;
    let res = nurse
        .post(
            &api("me/leave"),
            json!({ "kind": "annual", "first_day": yesterday, "last_day": yesterday,
                    "reason": "Acara keluarga" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "hr.leave_in_past");
    let res = nurse
        .post(
            &api("me/leave"),
            json!({ "kind": "annual", "first_day": tomorrow, "last_day": leave_last_day,
                    "reason": "Acara keluarga" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    assert_eq!(res.body["days"], 1);
    assert_eq!(res.body["status"], "pending");
    let leave = id(&res);
    let res = nurse
        .post(
            &api("me/leave"),
            json!({ "kind": "permission", "first_day": tomorrow, "last_day": tomorrow,
                    "reason": "Urusan pribadi" }),
        )
        .await;
    assert_eq!(res.body["error"]["code"], "hr.leave_overlaps");
    let res = nurse
        .post(
            &api("me/leave"),
            json!({ "kind": "annual", "first_day": day(40).await, "last_day": day(59).await,
                    "reason": "Perjalanan" }),
        )
        .await;
    assert!(
        res.body["error"]["code"] == "hr.annual_leave_exceeded"
            || res.body["error"]["code"] == "hr.leave_one_year",
        "{}",
        res.body
    );
    let res = other
        .post(
            &api("me/leave"),
            json!({ "kind": "sick", "first_day": yesterday, "last_day": yesterday,
                    "reason": "Demam" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let sick = id(&res);

    let decide = |l: &str| api(&format!("leave/{l}/decide"));
    let res = nurse
        .post(&decide(&leave), json!({ "approve": true }))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = hr.get(&format!("{}?status=pending", api("leave"))).await;
    assert_eq!(
        res.body["items"].as_array().unwrap().len(),
        2,
        "{}",
        res.body
    );
    let res = hr.post(&decide(&sick), json!({ "approve": false })).await;
    assert_eq!(res.body["error"]["code"], "hr.reject_reason_required");
    let res = hr
        .post(
            &decide(&sick),
            json!({ "approve": true, "note": "Lekas sembuh" }),
        )
        .await;
    assert_eq!(res.body["status"], "approved", "{}", res.body);
    let res = hr.post(&decide(&leave), json!({ "approve": true })).await;
    assert_eq!(res.body["status"], "approved", "{}", res.body);
    assert_eq!(res.body["decided_by_name"], "sdm");
    let res = hr
        .post(&decide(&leave), json!({ "approve": false, "note": "x" }))
        .await;
    assert_eq!(res.body["error"]["code"], "hr.leave_decided");
    // `me` shows this year's balance: the approved day counts there unless
    // tomorrow is already in the next year.
    let used = i64::from(leave_this_year);
    let res = nurse.get(&api("me")).await;
    assert_eq!(res.body["annual_leave"]["approved"], used);
    assert_eq!(res.body["annual_leave"]["remaining"], 12 - used);

    // An approved leave that has not started can be cancelled.
    let res = nurse
        .post(&api(&format!("me/leave/{leave}/cancel")), json!({}))
        .await;
    assert_eq!(res.body["status"], "cancelled", "{}", res.body);
    let res = other
        .post(&api(&format!("me/leave/{sick}/cancel")), json!({}))
        .await;
    assert_eq!(res.body["error"]["code"], "hr.leave_not_cancellable");

    // Lists and the recap.
    let res = hr
        .get(&format!(
            "{}?from={yesterday}&to={today}",
            api("attendance")
        ))
        .await;
    assert_eq!(
        res.body["items"].as_array().unwrap().len(),
        1,
        "{}",
        res.body
    );
    let res = hr
        .get(&format!("{}?from={today}&to=2099-01-01", api("roster")))
        .await;
    assert_eq!(res.body["error"]["code"], "hr.range_too_long");
    let res = hr.get(&api("recap")).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.body);
    let row = res.body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["employee"]["id"] == rina.as_str())
        .unwrap()
        .clone();
    assert_eq!(row["present"], 1, "{}", res.body);
    assert_eq!(row["late_count"], 1);
    assert_eq!(row["late_minutes"], 15);
    assert_eq!(row["early_minutes"], 30);
    let dewi_row = res.body["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["employee"]["id"] == dewi.as_str())
        .unwrap()
        .clone();
    // Dewi has not clocked in today, which is not over yet.
    assert_eq!(dewi_row["absent"], 0);
    assert_eq!(dewi_row["present"], 0);
    let res = hr.get(&format!("{}?month=2026-13", api("recap"))).await;
    assert_eq!(res.body["error"]["code"], "hr.month_invalid");
}
