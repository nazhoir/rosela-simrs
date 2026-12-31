// SPDX-License-Identifier: AGPL-3.0-or-later
//! Finance: accounts, posting rules, journals, closing and reports.

use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    Account, AccountInput, AccountLedgerQuery, BalanceSheet, CashFlow, CloseInput, FinanceStatus,
    IncomeStatement, Journal, JournalInput, Ledger, List, PeriodQuery, PostingRule,
    PostingRulesInput, ReverseInput, TrialBalance,
};
use rosela_app::usecase::finance as uc;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route(
            "/facilities/{facility_id}/finance/accounts",
            get(list_accounts).post(create_account),
        )
        .route(
            "/facilities/{facility_id}/finance/accounts/basic",
            post(basic_chart),
        )
        .route(
            "/facilities/{facility_id}/finance/accounts/{account_id}",
            put(update_account),
        )
        .route(
            "/facilities/{facility_id}/finance/posting-rules",
            get(rules).put(save_rules),
        )
        .route(
            "/facilities/{facility_id}/finance/journals",
            get(journals).post(create_journal),
        )
        .route(
            "/facilities/{facility_id}/finance/journals/{journal_id}",
            get(journal),
        )
        .route(
            "/facilities/{facility_id}/finance/journals/{journal_id}/reverse",
            post(reverse),
        )
        .route("/facilities/{facility_id}/finance/status", get(status))
        .route("/facilities/{facility_id}/finance/catch-up", post(catch_up))
        .route("/facilities/{facility_id}/finance/close", post(close))
        .route(
            "/facilities/{facility_id}/finance/reports/trial-balance",
            get(trial_balance),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/income-statement",
            get(income_statement),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/balance-sheet",
            get(balance_sheet),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/cash-flow",
            get(cash_flow),
        )
        .route(
            "/facilities/{facility_id}/finance/reports/ledger",
            get(ledger),
        )
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/accounts", operation_id = "listAccounts", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Account>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn list_accounts(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Account>>> {
    Ok(Json(List {
        items: uc::accounts(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/accounts", operation_id = "createAccount", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = AccountInput,
    responses((status = 201, body = Account), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_account(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<AccountInput>,
) -> ApiResult<(StatusCode, Json<Account>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_account(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// Changes an account's name or whether it is in use
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/finance/accounts/{account_id}", operation_id = "updateAccount", tag = "finance",
    params(("facility_id" = Uuid, Path), ("account_id" = Uuid, Path)), request_body = AccountInput,
    responses((status = 200, body = Account), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn update_account(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AccountInput>,
) -> ApiResult<Json<Account>> {
    Ok(Json(
        uc::update_account(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

/// Adds the basic hospital chart of accounts and posting rules
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/accounts/basic", operation_id = "useBasicChart", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Account>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn basic_chart(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Account>>> {
    Ok(Json(List {
        items: uc::use_basic_chart(&app, &meta, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/posting-rules", operation_id = "listPostingRules", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<PostingRule>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn rules(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<PostingRule>>> {
    Ok(Json(List {
        items: uc::rules(&app, &a.principal, facility_id).await?,
    }))
}

#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/finance/posting-rules", operation_id = "savePostingRules", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = PostingRulesInput,
    responses((status = 200, body = List<PostingRule>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_rules(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PostingRulesInput>,
) -> ApiResult<Json<List<PostingRule>>> {
    Ok(Json(List {
        items: uc::save_rules(&app, &meta, &a.principal, facility_id, &req).await?,
    }))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/journals", operation_id = "listJournals", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = List<Journal>), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn journals(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<List<Journal>>> {
    Ok(Json(List {
        items: uc::journals(&app, &a.principal, facility_id, &q).await?,
    }))
}

/// Posts a balanced manual journal
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/journals", operation_id = "createJournal", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = JournalInput,
    responses((status = 201, body = Journal), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_journal(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<JournalInput>,
) -> ApiResult<(StatusCode, Json<Journal>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_journal(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/journals/{journal_id}", operation_id = "getJournal", tag = "finance",
    params(("facility_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, body = Journal), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn journal(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Journal>> {
    Ok(Json(
        uc::journal(&app, &a.principal, facility_id, id).await?,
    ))
}

/// Reverses a manual journal
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/journals/{journal_id}/reverse", operation_id = "reverseJournal", tag = "finance",
    params(("facility_id" = Uuid, Path), ("journal_id" = Uuid, Path)), request_body = ReverseInput,
    responses((status = 200, body = Journal), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn reverse(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReverseInput>,
) -> ApiResult<Json<Journal>> {
    Ok(Json(
        uc::reverse(&app, &meta, &a.principal, facility_id, id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/status", operation_id = "financeStatus", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = FinanceStatus), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn status(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<FinanceStatus>> {
    Ok(Json(uc::status(&app, &a.principal, facility_id).await?))
}

/// Journalises paid and voided invoices that have no journal yet
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/catch-up", operation_id = "financeCatchUp", tag = "finance",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = FinanceStatus), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn catch_up(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<FinanceStatus>> {
    Ok(Json(
        uc::catch_up(&app, &meta, &a.principal, facility_id).await?,
    ))
}

/// Closes the books up to a day
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/finance/close", operation_id = "closeBooks", tag = "finance",
    params(("facility_id" = Uuid, Path)), request_body = CloseInput,
    responses((status = 200, body = FinanceStatus), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn close(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<CloseInput>,
) -> ApiResult<Json<FinanceStatus>> {
    Ok(Json(
        uc::close(&app, &meta, &a.principal, facility_id, &req).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/reports/trial-balance", operation_id = "trialBalance", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = TrialBalance), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn trial_balance(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<TrialBalance>> {
    Ok(Json(
        uc::trial_balance(&app, &a.principal, facility_id, &q).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/reports/income-statement", operation_id = "incomeStatement", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = IncomeStatement), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn income_statement(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<IncomeStatement>> {
    Ok(Json(
        uc::income_statement(&app, &a.principal, facility_id, &q).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/reports/balance-sheet", operation_id = "balanceSheet", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = BalanceSheet), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn balance_sheet(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<BalanceSheet>> {
    Ok(Json(
        uc::balance_sheet(&app, &a.principal, facility_id, &q).await?,
    ))
}

/// Where cash came from and went to
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/reports/cash-flow", operation_id = "cashFlow", tag = "finance",
    params(("facility_id" = Uuid, Path), PeriodQuery),
    responses((status = 200, body = CashFlow), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn cash_flow(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<PeriodQuery>,
) -> ApiResult<Json<CashFlow>> {
    Ok(Json(
        uc::cash_flow(&app, &a.principal, facility_id, &q).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/finance/reports/ledger", operation_id = "accountLedger", tag = "finance",
    params(("facility_id" = Uuid, Path), AccountLedgerQuery),
    responses((status = 200, body = Ledger), (status = 403, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn ledger(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Query(q): Query<AccountLedgerQuery>,
) -> ApiResult<Json<Ledger>> {
    Ok(Json(uc::ledger(&app, &a.principal, facility_id, &q).await?))
}
