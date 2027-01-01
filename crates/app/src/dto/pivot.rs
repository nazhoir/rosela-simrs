// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reports that the user puts together: records counted by their
//! properties and over time.

use super::iso_date;
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::ToSchema;

/// Something that can be counted, such as visits or drugs handed out.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReportDataset {
    pub code: String,
    /// What to count by, `day`, `month`, `year`, `weekday` and `hour`
    /// included.
    pub dimensions: Vec<ReportDimension>,
    pub measures: Vec<ReportMeasure>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportDimension {
    pub code: String,
    /// The values are codes; their names are messages under this key.
    pub labels: Option<String>,
    /// The possible values in order, when they are few.
    pub values: Vec<String>,
    /// Names patients: opening such a report is logged.
    pub personal: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReportMeasure {
    pub code: String,
    /// `count`, `quantity`, `money`, `minutes`, `days` or `percent`.
    pub unit: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PivotQuery {
    pub dataset: String,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub from: Date,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub to: Date,
    /// Up to eight dimensions; a row for each combination.
    #[serde(default)]
    pub rows: Vec<String>,
    /// A column for each value; without it a column for each measure.
    #[serde(default)]
    pub column: Option<String>,
    /// Up to eight, or exactly one together with `column`.
    pub measures: Vec<String>,
    #[serde(default)]
    pub filters: Vec<PivotFilter>,
    /// Only the first rows, the largest first unless rows have an order of
    /// their own.
    #[serde(default)]
    pub top: Option<u16>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PivotFilter {
    pub dimension: String,
    /// Records with one of these; `null` for not recorded.
    pub values: Vec<Option<String>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PivotReport {
    /// Values of the column dimension, or the measures.
    pub columns: Vec<Option<String>>,
    pub rows: Vec<PivotRow>,
    /// Totals over all rows, also those that `top` leaves out.
    pub totals: Vec<Option<f64>>,
    /// The total over all rows and columns.
    pub total: Option<f64>,
    /// Rows there are without `top`.
    pub row_count: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PivotRow {
    /// One value for each dimension of the rows; `null` for not recorded.
    pub labels: Vec<Option<String>>,
    /// One for each column.
    pub values: Vec<Option<f64>>,
    /// Over all columns. Not a sum where records count under several
    /// columns or the measure is an average.
    pub total: Option<f64>,
}
