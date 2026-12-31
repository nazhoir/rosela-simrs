// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bank payments over SNAP BI: closed-amount virtual accounts and dynamic
//! QRIS for the open invoice of a self-paying patient, the bank's
//! notifications, and reconciliation with the account statement
//! (host-to-host).
//!
//! A notification never settles an invoice by itself: it queues a status
//! inquiry, and only a confirmed payment of the requested amount pays the
//! invoice. When the invoice total changed after the request, the payment
//! is kept as paid with a mismatch for the cashier to settle.

use super::{audit, audit_for, secrets, validate};
use crate::dto::{
    BankPayment, BankPaymentInput, BankPaymentQuery, BankStatementLine, MatchInput,
    PaymentGatewayInput, PaymentGatewaySettings, Reconciliation, StatementFetchInput,
};
use crate::state::Tx;
use crate::usecase::billing;
use crate::usecase::outbox::Outcome;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::repo::billing as bill;
use rosela_db::repo::core;
use rosela_db::repo::payments::{self as repo, GatewayRow, NewLine, NewRequest, RequestRow};
use rosela_domain::billing::{BankMethod, BankPaymentStatus, InvoiceStatus};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use rosela_domain::visit::Payer;
use rosela_payments_core::{
    Method, PaymentProvider, PaymentRequest, PaymentStatus, QRIS_MAX_PER_TRANSACTION, Rupiah,
};
use rosela_payments_snap::{self as snap, SnapClient, SnapConfig};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub const KIND: &str = "payments.confirm";

fn aad(facility: Uuid, what: &str) -> Vec<u8> {
    format!("payments:{what}:{facility}").into_bytes()
}

fn notify_path(facility: Uuid) -> String {
    format!("/api/v1/payments/snap/{facility}/notify")
}

// ----- settings ---------------------------------------------------------------------

pub async fn settings(
    app: &App,
    p: &Principal,
    facility: Uuid,
) -> AppResult<PaymentGatewaySettings> {
    p.require(FacilityId(facility), codes::GATEWAY_MANAGE)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(match repo::get_gateway(&mut tx, facility).await? {
        Some(g) => PaymentGatewaySettings {
            configured: true,
            enabled: g.enabled,
            bank_name: g.bank_name,
            base_url: g.base_url,
            client_key: g.client_key,
            channel_id: g.channel_id,
            partner_service_id: g.partner_service_id,
            merchant_id: g.merchant_id,
            account_no: g.account_no,
            va_enabled: g.va_enabled,
            qris_enabled: g.qris_enabled,
            valid_minutes: g.valid_minutes,
            transfer_enabled: g.transfer_enabled,
            has_client_secret: !g.client_secret.is_empty(),
            has_private_key: !g.private_key.is_empty(),
            has_notify_secret: !g.notify_secret.is_empty(),
            notify_path: notify_path(facility),
            updated_at: Some(g.updated_at),
        },
        None => PaymentGatewaySettings {
            configured: false,
            enabled: false,
            bank_name: String::new(),
            base_url: String::new(),
            client_key: String::new(),
            channel_id: String::new(),
            partner_service_id: String::new(),
            merchant_id: String::new(),
            account_no: String::new(),
            va_enabled: true,
            qris_enabled: true,
            valid_minutes: 60,
            transfer_enabled: false,
            has_client_secret: false,
            has_private_key: false,
            has_notify_secret: false,
            notify_path: notify_path(facility),
            updated_at: None,
        },
    })
}

/// A new private key must be one SNAP can sign with; none keeps the old one.
fn check_private_key(pem: Option<&str>) -> AppResult<()> {
    if let Some(pem) = pem.filter(|v| !v.trim().is_empty()) {
        snap::pem_to_der(pem)
            .ok()
            .filter(|der| ring_check(der))
            .ok_or(AppError::invalid(
                "private_key",
                "payments.private_key_invalid",
            ))?;
    }
    Ok(())
}

/// The checked texts of the gateway settings.
struct GatewayTexts {
    bank_name: String,
    base_url: String,
    client_key: String,
    channel_id: String,
    partner_service_id: String,
    merchant_id: String,
    account_no: String,
}

fn check_settings(input: &PaymentGatewayInput) -> AppResult<GatewayTexts> {
    let bank_name = validate::required("bank_name", &input.bank_name, 80)?;
    let base_url = validate::required("base_url", &input.base_url, 300)?;
    snap::check_url(&base_url)
        .map_err(|_| AppError::invalid("base_url", "payments.url_invalid"))?;
    let client_key = validate::required("client_key", &input.client_key, 100)?;
    let channel_id = validate::required("channel_id", &input.channel_id, 20)?;
    let partner_service_id =
        validate::required("partner_service_id", &input.partner_service_id, 8)?;
    if !partner_service_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::invalid(
            "partner_service_id",
            "payments.partner_service_id_invalid",
        ));
    }
    let merchant_id =
        validate::optional("merchant_id", Some(&input.merchant_id), 50)?.unwrap_or_default();
    let account_no =
        validate::optional("account_no", Some(&input.account_no), 40)?.unwrap_or_default();
    if input.qris_enabled && merchant_id.is_empty() {
        return Err(AppError::invalid("merchant_id", "common.required"));
    }
    if input.transfer_enabled && account_no.is_empty() {
        return Err(AppError::invalid("account_no", "common.required"));
    }
    if !(5..=10_080).contains(&input.valid_minutes) {
        return Err(AppError::invalid(
            "valid_minutes",
            "payments.valid_minutes_invalid",
        ));
    }
    check_private_key(input.private_key.as_deref())?;
    Ok(GatewayTexts {
        bank_name,
        base_url,
        client_key,
        channel_id,
        partner_service_id,
        merchant_id,
        account_no,
    })
}

pub async fn save_settings(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &PaymentGatewayInput,
) -> AppResult<PaymentGatewaySettings> {
    p.require(FacilityId(facility), codes::GATEWAY_MANAGE)?;
    let texts = check_settings(input)?;
    let mut tx = app.facility_tx(facility).await?;
    let old = repo::get_gateway(&mut tx, facility).await?;
    let seal = |field, value: &Option<String>, stored, max| {
        secrets::seal_or_keep(
            app,
            &aad(facility, field),
            field,
            value.as_deref(),
            max,
            stored,
        )
    };
    let row = GatewayRow {
        facility_id: facility,
        enabled: input.enabled,
        bank_name: texts.bank_name,
        base_url: texts.base_url,
        client_key: texts.client_key,
        client_secret: seal(
            "client_secret",
            &input.client_secret,
            old.as_ref().map(|o| &o.client_secret),
            secrets::MAX_LEN,
        )?,
        private_key: seal(
            "private_key",
            &input.private_key,
            old.as_ref().map(|o| &o.private_key),
            10_000,
        )?,
        notify_secret: seal(
            "notify_secret",
            &input.notify_secret,
            old.as_ref().map(|o| &o.notify_secret),
            secrets::MAX_LEN,
        )?,
        channel_id: texts.channel_id,
        partner_service_id: texts.partner_service_id,
        merchant_id: texts.merchant_id,
        account_no: texts.account_no,
        va_enabled: input.va_enabled,
        qris_enabled: input.qris_enabled,
        valid_minutes: input.valid_minutes,
        transfer_enabled: input.transfer_enabled,
        updated_at: OffsetDateTime::now_utc(),
    };
    repo::save_gateway(&mut tx, &row, p.user_id.0).await?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.gateway.settings",
        "facility",
        facility,
    );
    r.details = json!({
        "enabled": input.enabled,
        "bank_name": row.bank_name,
        "transfers": input.transfer_enabled,
        "client_secret_changed": secrets::given(input.client_secret.as_deref()),
        "private_key_changed": secrets::given(input.private_key.as_deref()),
        "notify_secret_changed": secrets::given(input.notify_secret.as_deref()),
    });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    settings(app, p, facility).await
}

/// True when the DER is an RSA private key SNAP can sign with.
fn ring_check(der: &[u8]) -> bool {
    snap::token_signature(der, "check", "check").is_ok()
}

pub(crate) struct Gateway {
    pub(crate) client: SnapClient,
    pub(crate) transfer_enabled: bool,
    va_enabled: bool,
    qris_enabled: bool,
    valid_minutes: i32,
    account_no: String,
    notify_secret: String,
}

pub(crate) async fn connect(app: &App, facility: Uuid) -> AppResult<Gateway> {
    let mut tx = app.facility_tx(facility).await?;
    let g = repo::get_gateway(&mut tx, facility)
        .await?
        .filter(|g| g.enabled)
        .ok_or(AppError::Conflict("payments.not_configured"))?;
    drop(tx);
    let open = |sealed: &[u8], what: &str| {
        secrets::open(
            app,
            &aad(facility, what),
            sealed,
            "payments.secret_unreadable",
        )
    };
    let config = SnapConfig {
        base_url: g.base_url.clone(),
        client_key: g.client_key.clone(),
        client_secret: open(&g.client_secret, "client_secret")?,
        private_key_pem: open(&g.private_key, "private_key")?,
        channel_id: g.channel_id.clone(),
        partner_service_id: g.partner_service_id.clone(),
        merchant_id: g.merchant_id.clone(),
        account_no: g.account_no.clone(),
    };
    let client =
        SnapClient::new(config).map_err(|_| AppError::Conflict("payments.not_configured"))?;
    Ok(Gateway {
        client,
        transfer_enabled: g.transfer_enabled,
        va_enabled: g.va_enabled,
        qris_enabled: g.qris_enabled,
        valid_minutes: g.valid_minutes,
        account_no: g.account_no,
        notify_secret: open(&g.notify_secret, "notify_secret")?,
    })
}

fn upstream(e: rosela_payments_core::PaymentError) -> AppError {
    match e {
        rosela_payments_core::PaymentError::AboveQrisLimit => {
            AppError::invalid("method", "payments.qris_limit")
        }
        rosela_payments_core::PaymentError::NonPositiveAmount => {
            AppError::invalid("expected_total", "payments.amount_invalid")
        }
        rosela_payments_core::PaymentError::Provider(message) => AppError::Refused {
            code: "payments.bank_refused",
            message,
        },
    }
}

pub(crate) fn to_rupiah(amount: Decimal) -> AppResult<Rupiah> {
    let cents = (amount.round_dp(2) * Decimal::from(100)).trunc();
    i64::try_from(cents)
        .map(Rupiah)
        .map_err(|_| AppError::invalid("expected_total", "payments.amount_invalid"))
}

fn method_of(m: &str) -> BankMethod {
    BankMethod::parse(m).unwrap_or(BankMethod::VirtualAccount)
}

fn core_method(m: BankMethod) -> Method {
    match m {
        BankMethod::VirtualAccount => Method::VirtualAccount,
        BankMethod::Qris => Method::QrisDynamic,
    }
}

fn dto(r: RequestRow) -> BankPayment {
    BankPayment {
        id: r.id,
        invoice_id: r.invoice_id,
        invoice_number: r.invoice_number,
        visit_id: r.visit_id,
        patient_name: r.patient_name,
        reference: r.reference,
        method: method_of(&r.method),
        amount: r.amount,
        status: BankPaymentStatus::parse(&r.status).unwrap_or(BankPaymentStatus::Pending),
        virtual_account_no: r.virtual_account_no.map(|v| v.trim().to_owned()),
        qr_content: r.qr_content,
        expires_at: r.expires_at,
        created_at: r.created_at,
        checked_at: r.checked_at,
        paid_at: r.paid_at,
        mismatch: r.mismatch,
    }
}

async fn load(tx: &mut Tx, facility: Uuid, id: Uuid) -> AppResult<RequestRow> {
    repo::get_request(tx, facility, id)
        .await?
        .ok_or(AppError::NotFound("payments.request_not_found"))
}

// ----- issuing ----------------------------------------------------------------------

/// An invoice the bank may be asked to collect.
struct Payable {
    invoice: bill::InvoiceRow,
    total: Decimal,
    amount: Rupiah,
    reference: String,
    patient_name: String,
}

/// Checks that the invoice can be paid with this method, for the total the
/// cashier saw, and takes the next reference.
async fn payable(
    app: &App,
    facility: Uuid,
    gw: &Gateway,
    invoice_id: Uuid,
    input: &BankPaymentInput,
) -> AppResult<Payable> {
    let enabled = match input.method {
        BankMethod::VirtualAccount => gw.va_enabled,
        BankMethod::Qris => gw.qris_enabled,
    };
    if !enabled {
        return Err(AppError::invalid("method", "payments.method_disabled"));
    }
    let mut tx = app.facility_tx(facility).await?;
    let (inv, v) = billing::unpaid_invoice(&mut tx, facility, invoice_id).await?;
    if Payer::parse(&v.payer) == Some(Payer::Bpjs) {
        return Err(AppError::invalid("method", "billing.method_payer_mismatch"));
    }
    let total = billing::refresh(&mut tx, facility, inv.id, &v).await?;
    if total != input.expected_total.round_dp(2) {
        tx.commit().await?;
        return Err(AppError::Conflict("billing.total_changed"));
    }
    if repo::list_requests(&mut tx, facility, Some(inv.id), None)
        .await?
        .iter()
        .any(|r| r.status == "pending")
    {
        return Err(AppError::Conflict("payments.request_pending"));
    }
    let amount = to_rupiah(total)?;
    if input.method == BankMethod::Qris && amount > QRIS_MAX_PER_TRANSACTION {
        return Err(AppError::invalid("method", "payments.qris_limit"));
    }
    let reference = format!("{:012}", repo::next_reference(&mut tx, facility).await?);
    let patient_name = rosela_db::repo::patient::get(&mut tx, facility, inv.patient_id)
        .await?
        .map(|p| p.full_name)
        .unwrap_or_default();
    tx.commit().await?;
    Ok(Payable {
        invoice: inv,
        total,
        amount,
        reference,
        patient_name,
    })
}

/// Issues a virtual account or a dynamic QRIS for the invoice's total.
pub async fn issue(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    invoice_id: Uuid,
    input: &BankPaymentInput,
) -> AppResult<BankPayment> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    let gw = connect(app, facility).await?;
    let Payable {
        invoice,
        total,
        amount,
        reference,
        patient_name,
    } = payable(app, facility, &gw, invoice_id, input).await?;

    let expires_at = OffsetDateTime::now_utc() + Duration::minutes(gw.valid_minutes.into());
    let created = gw
        .client
        .create(&PaymentRequest {
            reference: reference.clone(),
            amount,
            method: core_method(input.method),
            payer_name: patient_name,
            expires_at: snap::timestamp(expires_at),
        })
        .await
        .map_err(upstream)?;

    let (virtual_account_no, qr_content) = match input.method {
        BankMethod::VirtualAccount => {
            let number = created.virtual_account_no.as_deref();
            (Some(number.unwrap_or(&created.provider_reference)), None)
        }
        BankMethod::Qris => (
            None,
            Some(created.qr_content.as_deref().unwrap_or_default()),
        ),
    };

    let mut tx = app.facility_tx(facility).await?;
    let id = Uuid::now_v7();
    repo::insert_request(
        &mut tx,
        &NewRequest {
            id,
            facility_id: facility,
            invoice_id: invoice.id,
            reference: &reference,
            method: input.method.as_str(),
            amount: total,
            provider_reference: &created.provider_reference,
            virtual_account_no,
            qr_content,
            expires_at,
            created_by: p.user_id.0,
        },
    )
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("payments.request_pending"),
        other => other,
    })?;
    let mut r = audit_for(
        meta,
        p,
        facility,
        "billing.bank_payment.issue",
        "invoice",
        invoice.id,
    );
    r.details = json!({ "method": input.method.as_str(), "reference": reference,
                        "amount": total.to_string() });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let out = dto(load(&mut tx, facility, id).await?);
    tx.commit().await?;
    app.events.billing_changed(facility, invoice.visit_id).await;
    Ok(out)
}

pub async fn list(
    app: &App,
    p: &Principal,
    facility: Uuid,
    q: &BankPaymentQuery,
) -> AppResult<Vec<BankPayment>> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = match (q.invoice_id, q.date) {
        (Some(_), d) => d,
        (None, Some(d)) => Some(d),
        (None, None) => Some(core::facility_today(&mut tx, facility).await?.0),
    };
    Ok(repo::list_requests(&mut tx, facility, q.invoice_id, day)
        .await?
        .into_iter()
        .map(dto)
        .collect())
}

pub async fn get(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<BankPayment> {
    p.require(FacilityId(facility), codes::INVOICE_READ)?;
    let mut tx = app.facility_tx(facility).await?;
    Ok(dto(load(&mut tx, facility, id).await?))
}

// ----- confirming -------------------------------------------------------------------

/// Asks the bank how the payment stands and settles the invoice once it is
/// paid. Safe to call any number of times. A request that expired or was
/// cancelled here is asked about too: a virtual account stays payable at the
/// bank until it expires there, and its notification can come late.
pub async fn confirm(app: &App, facility: Uuid, id: Uuid) -> AppResult<RequestRow> {
    let mut tx = app.facility_tx(facility).await?;
    let r = load(&mut tx, facility, id).await?;
    drop(tx);
    if r.status == "paid" {
        return Ok(r);
    }
    let gw = connect(app, facility).await?;
    let method = core_method(method_of(&r.method));
    let status = gw
        .client
        .status(method, &r.reference, &r.provider_reference)
        .await
        .map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    repo::lock_request(&mut tx, facility, id).await?;
    let r = load(&mut tx, facility, id).await?;
    if r.status == "paid" {
        return Ok(r);
    }
    let overdue = r.expires_at + Duration::minutes(15) < OffsetDateTime::now_utc();
    repo::touch(&mut tx, facility, id).await?;
    match status {
        PaymentStatus::Paid => settle(&mut tx, facility, &r).await?,
        PaymentStatus::Cancelled => {
            repo::close_request(&mut tx, facility, id, "cancelled").await?;
        }
        PaymentStatus::Expired => {
            repo::close_request(&mut tx, facility, id, "expired").await?;
        }
        PaymentStatus::Pending if overdue => {
            repo::close_request(&mut tx, facility, id, "expired").await?;
        }
        PaymentStatus::Pending => {}
    }
    let out = load(&mut tx, facility, id).await?;
    tx.commit().await?;
    app.events.billing_changed(facility, out.visit_id).await;
    Ok(out)
}

/// Asks the bank once more about every request whose time ran out, so that a
/// payment whose notification was lost is still recorded. The worker runs
/// this every hour. Returns how many were asked about.
pub async fn confirm_overdue(app: &App) -> AppResult<usize> {
    let mut tx = app.system_tx().await?;
    let overdue = repo::overdue_requests(&mut tx, 200).await?;
    drop(tx);
    let mut unreachable = None;
    let mut asked = 0;
    for (facility, id) in overdue {
        // One failure is enough to leave a facility's bank for the next hour.
        if unreachable == Some(facility) {
            continue;
        }
        if let Err(err) = confirm(app, facility, id).await {
            tracing::warn!(error = ?err, %facility, request = %id, "bank payment not confirmed");
            let mut tx = app.facility_tx(facility).await?;
            let gave_up = repo::give_up_on_request(&mut tx, facility, id).await?;
            tx.commit().await?;
            if !gave_up {
                unreachable = Some(facility);
            }
            continue;
        }
        asked += 1;
    }
    Ok(asked)
}

/// Records the bank payment on the invoice, or keeps it as a mismatch when
/// the invoice changed since the request or was settled another way.
async fn settle(tx: &mut Tx, facility: Uuid, r: &RequestRow) -> AppResult<()> {
    let inv = bill::invoice_of_visit(tx, facility, r.visit_id)
        .await?
        .filter(|i| i.id == r.invoice_id);
    let open = inv
        .as_ref()
        .is_some_and(|i| i.status == InvoiceStatus::Open.as_str());
    let total_now = match (&inv, open) {
        (Some(_), true) => {
            let v = billing::ready_visit(tx, facility, r.visit_id).await.ok();
            match v {
                Some(v) => Some(billing::charges(tx, facility, &v).await?.1),
                None => None,
            }
        }
        _ => None,
    };
    let fits = open && total_now == Some(r.amount);
    if fits {
        bill::insert_payment(
            tx,
            &bill::PaymentRow {
                id: Uuid::now_v7(),
                facility_id: facility,
                invoice_id: r.invoice_id,
                method: method_of(&r.method).payment_method().as_str().into(),
                amount: r.amount,
                tendered: None,
                change: None,
                edc_reference: None,
                bank_reference: Some(
                    r.virtual_account_no
                        .as_deref()
                        .map(str::trim)
                        .unwrap_or(&r.provider_reference)
                        .to_owned(),
                ),
                request_id: Some(r.id),
                deposit_amount: Decimal::ZERO,
                receivable_amount: Decimal::ZERO,
                received_by: r.created_by,
                receiver_name: String::new(),
                received_at: OffsetDateTime::now_utc(),
            },
        )
        .await?;
        bill::mark_paid(tx, facility, r.invoice_id).await?;
        if let Some(inv) = bill::get_invoice(tx, facility, r.invoice_id).await? {
            super::fee::accrue(tx, facility, &inv).await?;
        }
        crate::usecase::finance::queue_invoice(tx, facility, r.invoice_id, "paid").await?;
    }
    repo::mark_request_paid(tx, facility, r.id, !fits).await?;
    let mut a = audit(
        &RequestMeta::default(),
        None,
        Some(facility),
        "billing.bank_payment.paid",
        "invoice",
    );
    a.resource_id = Some(r.invoice_id.to_string());
    a.details = json!({ "reference": r.reference, "amount": r.amount.to_string(),
                        "mismatch": !fits });
    rosela_db::repo::audit::append(tx, &a).await?;
    Ok(())
}

/// The cashier's "check now".
pub async fn check(app: &App, p: &Principal, facility: Uuid, id: Uuid) -> AppResult<BankPayment> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    Ok(dto(confirm(app, facility, id).await?))
}

/// Cancels a pending request after one more inquiry, so that a payment
/// made meanwhile is still settled. The bank keeps its own record until it
/// expires there.
pub async fn cancel(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    id: Uuid,
) -> AppResult<BankPayment> {
    p.require(FacilityId(facility), codes::INVOICE_MANAGE)?;
    let r = confirm(app, facility, id).await?;
    if r.status != "pending" {
        return Err(AppError::Conflict("payments.not_pending"));
    }
    let mut tx = app.facility_tx(facility).await?;
    repo::lock_request(&mut tx, facility, id).await?;
    if !repo::close_request(&mut tx, facility, id, "cancelled").await? {
        return Err(AppError::Conflict("payments.not_pending"));
    }
    let mut a = audit_for(
        meta,
        p,
        facility,
        "billing.bank_payment.cancel",
        "invoice",
        r.invoice_id,
    );
    a.details = json!({ "reference": r.reference });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let out = dto(load(&mut tx, facility, id).await?);
    tx.commit().await?;
    Ok(out)
}

/// A notification from the bank: checks its signature and queues a status
/// inquiry. Returns the answer the bank expects.
pub async fn notify(
    app: &App,
    facility: Uuid,
    timestamp: &str,
    signature: &str,
    body: &str,
) -> AppResult<Value> {
    let gw = connect(app, facility)
        .await
        .map_err(|_| AppError::Unauthenticated("payments.signature_invalid"))?;
    if !snap::verify_notification(
        &gw.notify_secret,
        "POST",
        &notify_path(facility),
        body,
        timestamp,
        signature,
    ) {
        return Err(AppError::Unauthenticated("payments.signature_invalid"));
    }
    let value: Value = serde_json::from_str(body)
        .map_err(|_| AppError::invalid("body", "payments.notification_invalid"))?;
    let service = if value.get("virtualAccountNo").is_some() {
        "25"
    } else {
        "52"
    };
    let reference = snap::notification_reference(&value)
        .or_else(|| {
            value
                .get("virtualAccountNo")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
        })
        .ok_or(AppError::invalid("body", "payments.notification_invalid"))?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = repo::request_by_reference(&mut tx, facility, &reference).await? {
        crate::usecase::outbox::enqueue(
            &mut tx,
            Some(facility),
            KIND,
            &json!({ "request_id": id }),
        )
        .await?;
    } else {
        // Answered as received, or the bank would send it again and again.
        tracing::warn!(%facility, "bank notification for an unknown payment reference");
    }
    tx.commit().await?;
    Ok(snap::notification_ack(service))
}

/// The outbox job a notification queued.
pub async fn confirm_job(app: &App, facility: Uuid, payload: &Value) -> AppResult<Outcome> {
    let Some(id) = payload["request_id"]
        .as_str()
        .and_then(|v| v.parse::<Uuid>().ok())
    else {
        return Ok(Outcome::Done);
    };
    match confirm(app, facility, id).await {
        Ok(_) => Ok(Outcome::Done),
        Err(AppError::Refused { message, .. }) => Ok(Outcome::Retry(message)),
        Err(AppError::NotFound(_)) => Ok(Outcome::Done),
        Err(e) => Err(e),
    }
}

// ----- reconciliation ---------------------------------------------------------------

async fn reconciliation_of(
    tx: &mut Tx,
    facility: Uuid,
    day: time::Date,
) -> AppResult<Reconciliation> {
    let lines: Vec<BankStatementLine> = repo::lines_of_day(tx, facility, day)
        .await?
        .into_iter()
        .map(|l| BankStatementLine {
            id: l.id,
            bank_reference: l.bank_reference,
            booked_at: l.booked_at,
            amount: l.amount,
            description: l.description,
            request_id: l.request_id,
            request_reference: l.request_reference,
            invoice_number: l.invoice_number,
        })
        .collect();
    let mut unmatched = Vec::new();
    for id in repo::unmatched_paid(tx, facility, day).await? {
        unmatched.push(dto(load(tx, facility, id).await?));
    }
    let money_in = lines
        .iter()
        .filter(|l| l.amount > Decimal::ZERO)
        .map(|l| l.amount)
        .sum();
    let matched = lines
        .iter()
        .filter(|l| l.request_id.is_some())
        .map(|l| l.amount)
        .sum();
    Ok(Reconciliation {
        date: day,
        lines,
        unmatched_payments: unmatched,
        money_in,
        matched,
    })
}

pub async fn reconciliation(
    app: &App,
    p: &Principal,
    facility: Uuid,
    day: Option<time::Date>,
) -> AppResult<Reconciliation> {
    p.require(FacilityId(facility), codes::RECONCILE)?;
    let mut tx = app.facility_tx(facility).await?;
    let day = match day {
        Some(d) => d,
        None => core::facility_today(&mut tx, facility).await?.0,
    };
    let out = reconciliation_of(&mut tx, facility, day).await?;
    tx.commit().await?;
    Ok(out)
}

/// Reads the account statement of a day from the bank, stores new lines
/// and matches them with the bank payments.
pub async fn fetch_statement(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &StatementFetchInput,
) -> AppResult<Reconciliation> {
    p.require(FacilityId(facility), codes::RECONCILE)?;
    let gw = connect(app, facility).await?;
    if gw.account_no.is_empty() {
        return Err(AppError::Conflict("payments.account_missing"));
    }
    let day = input.date;
    let from = format!("{day}T00:00:00+07:00");
    let to = format!("{day}T23:59:59+07:00");
    let lines = gw.client.statement(&from, &to).await.map_err(upstream)?;
    let mut tx = app.facility_tx(facility).await?;
    let mut added = 0;
    for l in &lines {
        let booked_at =
            OffsetDateTime::parse(&l.booked_at, &time::format_description::well_known::Rfc3339)
                .unwrap_or_else(|_| OffsetDateTime::now_utc());
        let amount = Decimal::new(l.amount.0, 2);
        if repo::insert_line(
            &mut tx,
            &NewLine {
                facility_id: facility,
                account_no: &gw.account_no,
                bank_reference: &l.bank_reference,
                booked_at,
                amount,
                description: &l.description,
            },
        )
        .await?
        {
            added += 1;
        }
    }
    let matched = repo::auto_match(&mut tx, facility).await?;
    let mut a = audit_for(
        meta,
        p,
        facility,
        "billing.statement.fetch",
        "facility",
        facility,
    );
    a.details = json!({ "date": day.to_string(), "lines": lines.len(), "new": added,
                        "matched": matched });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let out = reconciliation_of(&mut tx, facility, day).await?;
    tx.commit().await?;
    Ok(out)
}

/// Matches a statement line with a bank payment by hand, or removes the
/// match.
pub async fn match_line(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    line_id: Uuid,
    input: &MatchInput,
) -> AppResult<Reconciliation> {
    p.require(FacilityId(facility), codes::RECONCILE)?;
    let mut tx = app.facility_tx(facility).await?;
    if let Some(id) = input.request_id {
        let r = load(&mut tx, facility, id).await?;
        if r.status != "paid" {
            return Err(AppError::invalid("request_id", "payments.not_paid"));
        }
    }
    if !repo::set_line_match(&mut tx, facility, line_id, input.request_id).await? {
        return Err(AppError::NotFound("payments.line_not_found"));
    }
    let date = repo::line_day(&mut tx, facility, line_id)
        .await?
        .ok_or(AppError::NotFound("payments.line_not_found"))?;
    let mut a = audit_for(
        meta,
        p,
        facility,
        "billing.statement.match",
        "statement_line",
        line_id,
    );
    a.details = json!({ "request_id": input.request_id });
    rosela_db::repo::audit::append(&mut tx, &a).await?;
    let out = reconciliation_of(&mut tx, facility, date).await?;
    tx.commit().await?;
    Ok(out)
}
