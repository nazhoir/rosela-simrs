// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files of employees and the monthly payroll.

use super::consultation::document;
use crate::error::{ApiResult, ErrorBody};
use crate::extract::{Auth, Meta};
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http::StatusCode;
use rosela_app::App;
use rosela_app::dto::{
    CareerInput, DocumentKind, DocumentKindInput, EmployeeDocumentInput, EmployeeProfile, List,
    PayItemsInput, PayLine, Payroll, PayrollDetail, PayrollInput, PayrollPayment, Payslip,
    PayslipInput, Personnel, PersonnelMember, PersonnelRemoval,
};
use rosela_app::usecase::personnel as uc;
use rosela_domain::consultation::MAX_FILE_SIZE;
use uuid::Uuid;

pub fn routes() -> Router<App> {
    Router::new()
        .route("/facilities/{facility_id}/hr/personnel", get(personnel))
        .route(
            "/facilities/{facility_id}/hr/personnel/{employee_id}",
            get(member).put(save_profile),
        )
        .route(
            "/facilities/{facility_id}/hr/personnel/{employee_id}/career",
            post(add_career),
        )
        .route(
            "/facilities/{facility_id}/hr/career/{career_id}/remove",
            post(remove_career),
        )
        .route(
            "/facilities/{facility_id}/hr/document-kinds",
            get(document_kinds).post(add_document_kind),
        )
        .route(
            "/facilities/{facility_id}/hr/document-kinds/{kind_id}",
            put(save_document_kind),
        )
        .route(
            "/facilities/{facility_id}/hr/personnel/{employee_id}/documents",
            post(add_document).layer(DefaultBodyLimit::max(MAX_FILE_SIZE / 3 * 4 + 64 * 1024)),
        )
        .route(
            "/facilities/{facility_id}/hr/documents/{document_id}",
            get(open_document),
        )
        .route(
            "/facilities/{facility_id}/hr/documents/{document_id}/remove",
            post(remove_document),
        )
        .route(
            "/facilities/{facility_id}/hr/personnel/{employee_id}/pay-items",
            get(pay_items).put(save_pay_items),
        )
        .route(
            "/facilities/{facility_id}/hr/payrolls",
            get(payrolls).post(create_payroll),
        )
        .route(
            "/facilities/{facility_id}/hr/payrolls/{payroll_id}",
            get(payroll),
        )
        .route(
            "/facilities/{facility_id}/hr/payrolls/{payroll_id}/payslips/{payslip_id}",
            put(save_payslip),
        )
        .route(
            "/facilities/{facility_id}/hr/payrolls/{payroll_id}/pay",
            post(pay_payroll),
        )
        .route(
            "/facilities/{facility_id}/hr/payrolls/{payroll_id}/void",
            post(void_payroll),
        )
        .route("/facilities/{facility_id}/hr/me/payslips", get(my_payslips))
}

/// Employees with what head counts go by
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/personnel", operation_id = "listPersonnel", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<PersonnelMember>), (status = 403, body = ErrorBody)))]
pub async fn personnel(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<PersonnelMember>>> {
    Ok(Json(List {
        items: uc::personnel(&app, &a.principal, facility_id).await?,
    }))
}

/// An employee's file
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}", operation_id = "getPersonnel", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)),
    responses((status = 200, body = Personnel), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn member(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<Personnel>> {
    Ok(Json(
        uc::member(&app, &meta, &a.principal, facility_id, employee_id).await?,
    ))
}

/// Saves what is kept of an employee
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}", operation_id = "saveEmployeeProfile", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = EmployeeProfile,
    responses((status = 200, body = Personnel), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_profile(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EmployeeProfile>,
) -> ApiResult<Json<Personnel>> {
    Ok(Json(
        uc::save_profile(&app, &meta, &a.principal, facility_id, employee_id, &req).await?,
    ))
}

/// Adds a step in an employee's career
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/career", operation_id = "addCareerEntry", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = CareerInput,
    responses((status = 201, body = Personnel), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_career(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CareerInput>,
) -> ApiResult<(StatusCode, Json<Personnel>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_career(&app, &meta, &a.principal, facility_id, employee_id, &req).await?),
    ))
}

/// Takes out a step entered by mistake
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/career/{career_id}/remove", operation_id = "removeCareerEntry", tag = "hr",
    params(("facility_id" = Uuid, Path), ("career_id" = Uuid, Path)), request_body = PersonnelRemoval,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_career(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, career_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PersonnelRemoval>,
) -> ApiResult<StatusCode> {
    uc::remove_career(&app, &meta, &a.principal, facility_id, career_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Papers the facility keeps of its employees
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/document-kinds", operation_id = "listDocumentKinds", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<DocumentKind>), (status = 403, body = ErrorBody)))]
pub async fn document_kinds(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<DocumentKind>>> {
    Ok(Json(List {
        items: uc::document_kinds(&app, &a.principal, facility_id).await?,
    }))
}

/// Adds a kind of paper
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/document-kinds", operation_id = "createDocumentKind", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = DocumentKindInput,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_document_kind(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<DocumentKindInput>,
) -> ApiResult<StatusCode> {
    uc::add_document_kind(&app, &meta, &a.principal, facility_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Changes a kind of paper
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/document-kinds/{kind_id}", operation_id = "updateDocumentKind", tag = "hr",
    params(("facility_id" = Uuid, Path), ("kind_id" = Uuid, Path)), request_body = DocumentKindInput,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_document_kind(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, kind_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DocumentKindInput>,
) -> ApiResult<StatusCode> {
    uc::save_document_kind(&app, &meta, &a.principal, facility_id, kind_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adds a scanned document to an employee's file
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/documents", operation_id = "addEmployeeDocument", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = EmployeeDocumentInput,
    responses((status = 201, body = Personnel), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn add_document(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<EmployeeDocumentInput>,
) -> ApiResult<(StatusCode, Json<Personnel>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::add_document(&app, &meta, &a.principal, facility_id, employee_id, &req).await?),
    ))
}

/// Takes a document out of the file
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/documents/{document_id}/remove", operation_id = "removeEmployeeDocument", tag = "hr",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)), request_body = PersonnelRemoval,
    responses((status = 204), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn remove_document(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PersonnelRemoval>,
) -> ApiResult<StatusCode> {
    uc::remove_document(&app, &meta, &a.principal, facility_id, document_id, &req).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What an employee gets every month
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/pay-items", operation_id = "listPayItems", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)),
    responses((status = 200, body = List<PayLine>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn pay_items(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<List<PayLine>>> {
    Ok(Json(List {
        items: uc::pay_items(&app, &a.principal, facility_id, employee_id).await?,
    }))
}

/// Sets what an employee gets every month
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/pay-items", operation_id = "savePayItems", tag = "hr",
    params(("facility_id" = Uuid, Path), ("employee_id" = Uuid, Path)), request_body = PayItemsInput,
    responses((status = 200, body = List<PayLine>), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_pay_items(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayItemsInput>,
) -> ApiResult<Json<List<PayLine>>> {
    Ok(Json(List {
        items: uc::save_pay_items(&app, &meta, &a.principal, facility_id, employee_id, &req)
            .await?,
    }))
}

/// Payrolls, newest month first
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/payrolls", operation_id = "listPayrolls", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Payroll>), (status = 403, body = ErrorBody)))]
pub async fn payrolls(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Payroll>>> {
    Ok(Json(List {
        items: uc::payrolls(&app, &a.principal, facility_id).await?,
    }))
}

/// Makes a payroll in draft from the pay items
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/payrolls", operation_id = "createPayroll", tag = "hr",
    params(("facility_id" = Uuid, Path)), request_body = PayrollInput,
    responses((status = 201, body = PayrollDetail), (status = 403, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn create_payroll(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path(facility_id): Path<Uuid>,
    Json(req): Json<PayrollInput>,
) -> ApiResult<(StatusCode, Json<PayrollDetail>)> {
    Ok((
        StatusCode::CREATED,
        Json(uc::create_payroll(&app, &meta, &a.principal, facility_id, &req).await?),
    ))
}

/// A payroll with its payslips
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}", operation_id = "getPayroll", tag = "hr",
    params(("facility_id" = Uuid, Path), ("payroll_id" = Uuid, Path)),
    responses((status = 200, body = PayrollDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn payroll(
    State(app): State<App>,
    a: Auth,
    Path((facility_id, payroll_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Json<PayrollDetail>> {
    Ok(Json(
        uc::payroll(&app, &a.principal, facility_id, payroll_id).await?,
    ))
}

/// Changes a payslip while the payroll is in draft
#[utoipa::path(put, path = "/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/payslips/{payslip_id}", operation_id = "savePayslip", tag = "hr",
    params(("facility_id" = Uuid, Path), ("payroll_id" = Uuid, Path), ("payslip_id" = Uuid, Path)), request_body = PayslipInput,
    responses((status = 200, body = PayrollDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn save_payslip(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payroll_id, payslip_id)): Path<(Uuid, Uuid, Uuid)>,
    Json(req): Json<PayslipInput>,
) -> ApiResult<Json<PayrollDetail>> {
    Ok(Json(
        uc::save_payslip(
            &app,
            &meta,
            &a.principal,
            facility_id,
            payroll_id,
            payslip_id,
            &req,
        )
        .await?,
    ))
}

/// Pays a payroll and journalises it
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/pay", operation_id = "payPayroll", tag = "hr",
    params(("facility_id" = Uuid, Path), ("payroll_id" = Uuid, Path)), request_body = PayrollPayment,
    responses((status = 200, body = PayrollDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn pay_payroll(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payroll_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayrollPayment>,
) -> ApiResult<Json<PayrollDetail>> {
    Ok(Json(
        uc::pay_payroll(&app, &meta, &a.principal, facility_id, payroll_id, &req).await?,
    ))
}

/// Cancels a payroll and reverses its journal
#[utoipa::path(post, path = "/api/v1/facilities/{facility_id}/hr/payrolls/{payroll_id}/void", operation_id = "voidPayroll", tag = "hr",
    params(("facility_id" = Uuid, Path), ("payroll_id" = Uuid, Path)), request_body = PersonnelRemoval,
    responses((status = 200, body = PayrollDetail), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody), (status = 409, body = ErrorBody), (status = 422, body = ErrorBody)))]
pub async fn void_payroll(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, payroll_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PersonnelRemoval>,
) -> ApiResult<Json<PayrollDetail>> {
    Ok(Json(
        uc::void_payroll(&app, &meta, &a.principal, facility_id, payroll_id, &req).await?,
    ))
}

/// The signed-in employee's own payslips that were paid
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/me/payslips", operation_id = "myPayslips", tag = "hr",
    params(("facility_id" = Uuid, Path)),
    responses((status = 200, body = List<Payslip>), (status = 403, body = ErrorBody)))]
pub async fn my_payslips(
    State(app): State<App>,
    a: Auth,
    Path(facility_id): Path<Uuid>,
) -> ApiResult<Json<List<Payslip>>> {
    Ok(Json(List {
        items: uc::my_payslips(&app, &a.principal, facility_id).await?,
    }))
}

/// Opens a document from an employee's file
#[utoipa::path(get, path = "/api/v1/facilities/{facility_id}/hr/documents/{document_id}", operation_id = "openEmployeeDocument", tag = "hr",
    params(("facility_id" = Uuid, Path), ("document_id" = Uuid, Path)),
    responses((status = 200, description = "The document", content_type = "application/octet-stream"), (status = 403, body = ErrorBody), (status = 404, body = ErrorBody)))]
pub async fn open_document(
    State(app): State<App>,
    Meta(meta): Meta,
    a: Auth,
    Path((facility_id, document_id)): Path<(Uuid, Uuid)>,
) -> ApiResult<Response> {
    let (media, content) =
        uc::open_document(&app, &meta, &a.principal, facility_id, document_id).await?;
    Ok(document(media, content))
}
