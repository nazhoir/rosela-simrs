// SPDX-License-Identifier: AGPL-3.0-or-later
//! Supplies other than drugs, and purchasing for everything.

use super::iso_date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// What the supplies are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupplyDomain {
    /// Office, household, technical.
    General,
    Kitchen,
    /// Goods sold in the facility's shop.
    Shop,
    /// Equipment and furniture, until it is handed to a unit.
    Asset,
    /// Drugs: only proposals and orders. They are received by batch in the pharmacy store.
    Pharmacy,
}

impl SupplyDomain {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Kitchen => "kitchen",
            Self::Shop => "shop",
            Self::Asset => "asset",
            Self::Pharmacy => "pharmacy",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "general" => Self::General,
            "kitchen" => Self::Kitchen,
            "shop" => Self::Shop,
            "asset" => Self::Asset,
            "pharmacy" => Self::Pharmacy,
            _ => return None,
        })
    }
}

/// What a document asks for or did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupplyDocumentKind {
    /// A unit asks for goods from the store.
    Request,
    /// A proposal to buy.
    Proposal,
    /// An order to a supplier.
    Order,
    /// Goods from a supplier.
    Receipt,
    /// Goods given to the facility.
    Grant,
    /// Goods handed to a unit.
    Issue,
    SupplierReturn,
    /// Broken, expired or lost.
    Disposal,
    /// A stock count, which sets the stock to what was found.
    Count,
    /// Sold in the shop; made there.
    Sale,
    /// Brought back to the shop; made there.
    SaleReturn,
}

impl SupplyDocumentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Request => "request",
            Self::Proposal => "proposal",
            Self::Order => "order",
            Self::Receipt => "receipt",
            Self::Grant => "grant",
            Self::Issue => "issue",
            Self::SupplierReturn => "supplier_return",
            Self::Disposal => "disposal",
            Self::Count => "count",
            Self::Sale => "sale",
            Self::SaleReturn => "sale_return",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "request" => Self::Request,
            "proposal" => Self::Proposal,
            "order" => Self::Order,
            "receipt" => Self::Receipt,
            "grant" => Self::Grant,
            "issue" => Self::Issue,
            "supplier_return" => Self::SupplierReturn,
            "disposal" => Self::Disposal,
            "count" => Self::Count,
            "sale" => Self::Sale,
            "sale_return" => Self::SaleReturn,
            _ => return None,
        })
    }
}

/// Where a document stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupplyStatus {
    /// Waits for a decision.
    Submitted,
    Approved,
    Rejected,
    /// An order that is not complete.
    Open,
    Done,
    Cancelled,
}

impl SupplyStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Submitted => "submitted",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Open => "open",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "submitted" => Self::Submitted,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "open" => Self::Open,
            "done" => Self::Done,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

/// The body to add or change an item.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyItemInput {
    pub domain: SupplyDomain,
    pub code: String,
    pub name: String,
    /// The facility's own grouping.
    #[serde(default)]
    pub kind: Option<String>,
    pub unit: String,
    #[schema(value_type = String)]
    pub min_stock: Decimal,
    pub is_active: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupplyItem {
    pub id: Uuid,
    pub domain: SupplyDomain,
    pub code: String,
    pub name: String,
    pub kind: Option<String>,
    pub unit: String,
    #[schema(value_type = String)]
    pub min_stock: Decimal,
    pub is_active: bool,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    /// Average purchase price of the stock.
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SupplyItemQuery {
    pub domain: SupplyDomain,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupplyMovement {
    pub document_id: Uuid,
    pub document_kind: SupplyDocumentKind,
    pub number: String,
    pub unit_name: Option<String>,
    pub supplier_name: Option<String>,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = String)]
    pub balance_after: Decimal,
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyDocumentInput {
    pub domain: SupplyDomain,
    pub kind: SupplyDocumentKind,
    /// The unit that asks for or gets the goods. Needed for a request and
    /// an issue.
    #[serde(default)]
    pub unit_id: Option<Uuid>,
    /// Needed for an order, a receipt and a return to the supplier.
    #[serde(default)]
    pub supplier_id: Option<Uuid>,
    /// The request, proposal or order this one follows.
    #[serde(default)]
    pub source_id: Option<Uuid>,
    /// The invoice of the supplier, or the letter of a grant.
    #[serde(default)]
    pub reference_no: Option<String>,
    #[serde(default)]
    pub urgent: bool,
    #[serde(default)]
    pub note: Option<String>,
    pub lines: Vec<SupplyLineInput>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyLineInput {
    /// An item, or a drug when the domain is `pharmacy`.
    pub item_id: Uuid,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    /// For a proposal, order, receipt or grant.
    #[serde(default)]
    #[schema(value_type = Option<String>)]
    pub unit_cost: Option<Decimal>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SupplyDocumentQuery {
    pub domain: Option<SupplyDomain>,
    pub kind: Option<SupplyDocumentKind>,
    pub status: Option<SupplyStatus>,
    /// First day (`YYYY-MM-DD`); all days when left out.
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub from: Option<Date>,
    #[serde(default, with = "iso_date::option")]
    #[param(value_type = Option<String>, format = Date)]
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupplyDocumentEntry {
    pub id: Uuid,
    pub domain: SupplyDomain,
    pub kind: SupplyDocumentKind,
    pub number: String,
    pub status: SupplyStatus,
    #[serde(with = "iso_date")]
    #[schema(value_type = String, format = Date)]
    pub document_date: Date,
    pub unit_name: Option<String>,
    pub supplier_name: Option<String>,
    pub reference_no: Option<String>,
    pub urgent: bool,
    pub created_by_name: String,
    #[schema(value_type = String)]
    pub total: Decimal,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupplyDocument {
    #[serde(flatten)]
    pub entry: SupplyDocumentEntry,
    pub unit_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub source_id: Option<Uuid>,
    pub source_number: Option<String>,
    pub note: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub decided_by_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided_at: Option<OffsetDateTime>,
    pub decision_note: Option<String>,
    pub lines: Vec<SupplyLine>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupplyLine {
    pub id: Uuid,
    /// The item, or the drug when the domain is `pharmacy`.
    pub item_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit: String,
    #[schema(value_type = String)]
    pub quantity: Decimal,
    #[schema(value_type = Option<String>)]
    pub approved: Option<Decimal>,
    /// In stock before a count.
    #[schema(value_type = Option<String>)]
    pub before: Option<Decimal>,
    #[schema(value_type = String)]
    pub unit_cost: Decimal,
    /// What later documents took of it.
    #[schema(value_type = String)]
    pub fulfilled: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyDecision {
    pub approve: bool,
    /// Needed when it is refused.
    #[serde(default)]
    pub note: Option<String>,
    /// Quantities other than asked for; the rest is granted in full.
    #[serde(default)]
    pub lines: Vec<SupplyLineDecision>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyLineDecision {
    pub line_id: Uuid,
    #[schema(value_type = String)]
    pub approved: Decimal,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyCheck {
    /// What was not right, if anything.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplyClose {
    /// Cancels it instead of marking it complete.
    pub cancel: bool,
}
