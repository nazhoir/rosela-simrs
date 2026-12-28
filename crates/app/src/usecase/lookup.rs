// SPDX-License-Identifier: AGPL-3.0-or-later
//! Checks and defaults several use cases share that need the facility's own
//! data. Checks of the input alone are in `validate`.

use crate::state::Tx;
use crate::{AppError, AppResult};
use rosela_db::repo::core;
use time::Date;
use uuid::Uuid;

/// The day asked for, or today in the facility's time zone.
pub async fn day_or_today(tx: &mut Tx, facility: Uuid, day: Option<Date>) -> AppResult<Date> {
    match day {
        Some(d) => Ok(d),
        None => Ok(core::facility_today(tx, facility).await?.0),
    }
}

/// The period asked for; without dates, this month up to today. `reversed`
/// is the error code for a period that ends before it starts.
pub async fn period(
    tx: &mut Tx,
    facility: Uuid,
    from: Option<Date>,
    to: Option<Date>,
    reversed: &'static str,
) -> AppResult<(Date, Date)> {
    let to = day_or_today(tx, facility, to).await?;
    let from = from.unwrap_or(to.replace_day(1).unwrap_or(to));
    if from > to {
        return Err(AppError::invalid("from", reversed));
    }
    Ok((from, to))
}

/// A doctor or dentist of the facility, still working there. `code` is the
/// error code for `field` when the employee is not one.
pub async fn check_doctor(
    tx: &mut Tx,
    facility: Uuid,
    id: Uuid,
    field: &'static str,
    code: &'static str,
) -> AppResult<()> {
    let ok = core::get_employee(tx, facility, id)
        .await?
        .filter(|e| e.is_active)
        .is_some_and(|e| {
            matches!(
                e.practitioner_kind.as_deref(),
                Some("doctor" | "specialist" | "dentist")
            )
        });
    if ok {
        Ok(())
    } else {
        Err(AppError::invalid(field, code))
    }
}

/// The tariff, when one is given, is an active tariff of the facility.
pub async fn check_tariff(tx: &mut Tx, facility: Uuid, id: Option<Uuid>) -> AppResult<()> {
    if let Some(id) = id
        && !core::list_tariffs(tx, facility)
            .await?
            .iter()
            .any(|t| t.id == id && t.is_active)
    {
        return Err(AppError::invalid("tariff_id", "billing.tariff_not_found"));
    }
    Ok(())
}
