// SPDX-License-Identifier: AGPL-3.0-or-later
//! User accounts and roles of a facility, and the user's own password.
//!
//! Accounts belong to the installation; roles are granted per facility. An
//! admin of one facility can only act on an account in ways that touch that
//! facility, and can never grant a permission they do not hold there. A
//! change to the account itself (name, password, active) needs the
//! management permission in every facility where the account has a role.

use super::{audit, validate};
use crate::dto::{
    FacilityUser, NewUser, NotificationKind, PasswordChange, PasswordReset, Permission, Role,
    RoleInput, UserUpdate,
};
use crate::events::Event;
use crate::sessions::Session;
use crate::{App, AppError, AppResult, RequestMeta};
use rosela_auth::authz::Principal;
use rosela_db::PgConnection;
use rosela_db::repo::core;
use rosela_db::repo::iam::{self, FacilityUserRow, RoleRow};
use rosela_domain::ids::FacilityId;
use rosela_domain::permission::codes;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

// ----- helpers ---------------------------------------------------------------

async fn hash_password(app: &App, password: &str, username: &str) -> AppResult<String> {
    app.hasher
        .check_policy(password, app.breached.as_ref())
        .map_err(|e| AppError::invalid("password", e.code()))?;
    if password.trim().eq_ignore_ascii_case(username) {
        return Err(AppError::invalid("password", "auth.password_is_username"));
    }
    let hasher = app.hasher.clone();
    let pw = password.to_owned();
    tokio::task::spawn_blocking(move || hasher.hash(&pw))
        .await
        .map_err(|e| AppError::Internal(e.into()))?
        .map_err(|e| AppError::Internal(anyhow::anyhow!("{e}")))
}

/// Roles usable in a facility with their permissions.
struct Catalogue {
    roles: Vec<RoleRow>,
    permissions: HashMap<Uuid, BTreeSet<String>>,
}

impl Catalogue {
    async fn load(c: &mut PgConnection, facility: Uuid) -> AppResult<Self> {
        let roles = iam::list_roles(c, facility).await?;
        let mut permissions: HashMap<Uuid, BTreeSet<String>> = HashMap::new();
        for rp in iam::list_role_permissions(c, facility).await? {
            permissions
                .entry(rp.role_id)
                .or_default()
                .insert(rp.permission_code);
        }
        Ok(Self { roles, permissions })
    }

    fn role(&self, id: Uuid) -> AppResult<&RoleRow> {
        self.roles
            .iter()
            .find(|r| r.id == id)
            .ok_or(AppError::NotFound("iam.role_not_found"))
    }

    /// Every permission the roles grant together.
    fn union(&self, role_ids: &[Uuid]) -> AppResult<BTreeSet<String>> {
        let mut all = BTreeSet::new();
        for id in role_ids {
            self.role(*id)?;
            if let Some(p) = self.permissions.get(id) {
                all.extend(p.iter().cloned());
            }
        }
        Ok(all)
    }
}

/// Refuses permissions the actor does not hold in the facility.
fn require_all(p: &Principal, facility: Uuid, permissions: &BTreeSet<String>) -> AppResult<()> {
    for code in permissions {
        p.require(FacilityId(facility), code)?;
    }
    Ok(())
}

/// The actor must manage users in every facility of the target account.
async fn require_account_admin(
    c: &mut PgConnection,
    p: &Principal,
    user_id: Uuid,
) -> AppResult<()> {
    for f in iam::user_facilities(c, user_id).await? {
        p.require(FacilityId(f), codes::USER_MANAGE)?;
    }
    Ok(())
}

fn not_self(p: &Principal, user_id: Uuid) -> AppResult<()> {
    if p.user_id.0 == user_id {
        Err(AppError::Conflict("iam.cannot_change_self"))
    } else {
        Ok(())
    }
}

fn user_dto(u: FacilityUserRow, role_ids: Vec<Uuid>, employee_id: Option<Uuid>) -> FacilityUser {
    FacilityUser {
        id: u.id,
        username: u.username,
        display_name: u.display_name,
        is_active: u.is_active,
        mfa_enabled: u.mfa_enabled,
        must_change_password: u.must_change_password,
        last_login_at: u.last_login_at,
        created_at: u.created_at,
        role_ids,
        employee_id,
    }
}

/// Checks that an employee to link belongs to the facility, is active and
/// is not already another account.
async fn check_employee(
    c: &mut PgConnection,
    facility: Uuid,
    user_id: Option<Uuid>,
    employee_id: Option<Uuid>,
) -> AppResult<()> {
    let Some(e) = employee_id else {
        return Ok(());
    };
    rosela_db::scope_to_facility(c, facility).await?;
    let row = core::get_employee(c, facility, e)
        .await?
        .ok_or_else(|| AppError::invalid("employee_id", "core.employee_not_found"))?;
    if !row.is_active {
        return Err(AppError::invalid("employee_id", "core.employee_inactive"));
    }
    let taken = iam::employee_links(c, facility)
        .await?
        .into_iter()
        .any(|(u, emp)| emp == e && Some(u) != user_id);
    if taken {
        return Err(AppError::invalid("employee_id", "iam.employee_taken"));
    }
    Ok(())
}

async fn load_user(c: &mut PgConnection, facility: Uuid, user_id: Uuid) -> AppResult<FacilityUser> {
    let row = iam::find_facility_user(c, facility, user_id)
        .await?
        .ok_or(AppError::NotFound("auth.user_not_found"))?;
    let roles = iam::list_user_roles(c, facility)
        .await?
        .into_iter()
        .filter(|r| r.user_id == user_id)
        .map(|r| r.role_id)
        .collect();
    let employee = iam::employee_links(c, facility)
        .await?
        .into_iter()
        .find(|(u, _)| *u == user_id)
        .map(|(_, e)| e);
    Ok(user_dto(row, roles, employee))
}

/// Ends every session of an account and tells its open streams.
async fn end_sessions(app: &App, user_id: Uuid, keep: Option<Uuid>) -> AppResult<()> {
    let ended = app.sessions.revoke_all(user_id, keep).await?;
    app.events
        .to_user(user_id, Event::sessions_ended(&ended))
        .await;
    Ok(())
}

// ----- users -----------------------------------------------------------------

pub async fn list_users(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<FacilityUser>> {
    p.require(FacilityId(facility), codes::USER_READ)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let mut roles: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for r in iam::list_user_roles(&mut conn, facility).await? {
        roles.entry(r.user_id).or_default().push(r.role_id);
    }
    let employees: HashMap<Uuid, Uuid> = iam::employee_links(&mut conn, facility)
        .await?
        .into_iter()
        .collect();
    Ok(iam::list_facility_users(&mut conn, facility)
        .await?
        .into_iter()
        .map(|u| {
            let ids = roles.remove(&u.id).unwrap_or_default();
            let employee = employees.get(&u.id).copied();
            user_dto(u, ids, employee)
        })
        .collect())
}

pub async fn create_user(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &NewUser,
) -> AppResult<FacilityUser> {
    p.require(FacilityId(facility), codes::USER_MANAGE)?;
    let username = validate::username(&input.username)?;
    let display_name = validate::required("display_name", &input.display_name, 200)?;
    if input.role_ids.is_empty() {
        return Err(AppError::invalid("role_ids", "iam.roles_required"));
    }
    let hash = hash_password(app, &input.temporary_password, &username)
        .await
        .map_err(|e| rename_field(e, "temporary_password"))?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let catalogue = Catalogue::load(&mut tx, facility).await?;
    require_all(p, facility, &catalogue.union(&input.role_ids)?)?;
    let id = Uuid::now_v7();
    iam::insert_user(&mut tx, id, &username, &display_name, &hash).await?;
    iam::set_password(&mut tx, id, &hash, true).await?;
    iam::set_user_roles(&mut tx, id, facility, &input.role_ids).await?;
    check_employee(&mut tx, facility, None, input.employee_id).await?;
    iam::set_employee(&mut tx, id, facility, input.employee_id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.user.create",
        "user",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "username": username, "role_ids": input.role_ids,
                                    "employee_id": input.employee_id });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let user = load_user(&mut tx, facility, id).await?;
    tx.commit().await?;
    Ok(user)
}

/// Changes the display name and the roles in this facility.
pub async fn update_user(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    user_id: Uuid,
    input: &UserUpdate,
) -> AppResult<Option<FacilityUser>> {
    p.require(FacilityId(facility), codes::USER_MANAGE)?;
    let display_name = validate::required("display_name", &input.display_name, 200)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let before = load_user(&mut tx, facility, user_id).await?;
    let mut details = serde_json::Map::new();
    if display_name != before.display_name {
        require_account_admin(&mut tx, p, user_id).await?;
        iam::set_display_name(&mut tx, user_id, &display_name).await?;
        details.insert("display_name_changed".into(), true.into());
    }
    let old: BTreeSet<Uuid> = before.role_ids.iter().copied().collect();
    let new: BTreeSet<Uuid> = input.role_ids.iter().copied().collect();
    if old != new {
        not_self(p, user_id)?;
        let catalogue = Catalogue::load(&mut tx, facility).await?;
        // Neither grant nor take away permissions the actor lacks here.
        let touched: Vec<Uuid> = old.symmetric_difference(&new).copied().collect();
        require_all(p, facility, &catalogue.union(&touched)?)?;
        let ids: Vec<Uuid> = new.iter().copied().collect();
        iam::set_user_roles(&mut tx, user_id, facility, &ids).await?;
        details.insert("role_ids".into(), serde_json::json!(ids));
    }
    if input.employee_id != before.employee_id && !new.is_empty() {
        check_employee(&mut tx, facility, Some(user_id), input.employee_id).await?;
        iam::set_employee(&mut tx, user_id, facility, input.employee_id).await?;
        details.insert("employee_id".into(), serde_json::json!(input.employee_id));
    }
    if new.is_empty() {
        iam::set_employee(&mut tx, user_id, facility, None).await?;
    }
    if details.is_empty() {
        tx.commit().await?;
        return Ok(Some(before));
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.user.update",
        "user",
    );
    r.resource_id = Some(user_id.to_string());
    r.details = details.into();
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    // With no roles left the account is no longer part of this facility.
    let after = if new.is_empty() {
        None
    } else {
        Some(load_user(&mut tx, facility, user_id).await?)
    };
    tx.commit().await?;
    Ok(after)
}

pub async fn set_active(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    user_id: Uuid,
    active: bool,
) -> AppResult<FacilityUser> {
    p.require(FacilityId(facility), codes::USER_MANAGE)?;
    not_self(p, user_id)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    load_user(&mut tx, facility, user_id).await?;
    require_account_admin(&mut tx, p, user_id).await?;
    iam::set_user_active(&mut tx, user_id, active).await?;
    let action = if active {
        "iam.user.activate"
    } else {
        "iam.user.deactivate"
    };
    let mut r = audit(meta, Some(p.user_id.0), Some(facility), action, "user");
    r.resource_id = Some(user_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    let user = load_user(&mut tx, facility, user_id).await?;
    tx.commit().await?;
    if !active {
        end_sessions(app, user_id, None).await?;
    }
    Ok(user)
}

/// Sets a temporary password, ends every session of the account and asks
/// for a new password at the next sign-in.
pub async fn reset_password(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    user_id: Uuid,
    input: &PasswordReset,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::USER_MANAGE)?;
    not_self(p, user_id)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let user = load_user(&mut tx, facility, user_id).await?;
    require_account_admin(&mut tx, p, user_id).await?;
    let hash = hash_password(app, &input.temporary_password, &user.username)
        .await
        .map_err(|e| rename_field(e, "temporary_password"))?;
    iam::set_password(&mut tx, user_id, &hash, true).await?;
    iam::insert_notification(
        &mut tx,
        user_id,
        NotificationKind::PasswordReset.as_str(),
        &serde_json::json!({}),
    )
    .await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.user.password_reset",
        "user",
    );
    r.resource_id = Some(user_id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    end_sessions(app, user_id, None).await
}

/// The user's own password. Other sessions end; this one stays.
pub async fn change_own_password(
    app: &App,
    meta: &RequestMeta,
    session: &Session,
    input: &PasswordChange,
) -> AppResult<()> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let user = iam::find_user(&mut conn, session.user_id)
        .await?
        .ok_or(AppError::Unauthenticated("auth.session_invalid"))?;
    drop(conn);
    let hasher = app.hasher.clone();
    let (current, stored) = (input.current_password.clone(), user.password_hash.clone());
    let ok = tokio::task::spawn_blocking(move || hasher.verify(&current, &stored))
        .await
        .map_err(|e| AppError::Internal(e.into()))?;
    if !ok {
        let mut r = audit(meta, Some(user.id), None, "auth.password_change", "user");
        r.outcome = rosela_audit::Outcome::Failure;
        r.resource_id = Some(user.id.to_string());
        super::audit_alone(app, r).await?;
        return Err(AppError::invalid(
            "current_password",
            "auth.current_password_invalid",
        ));
    }
    if input.new_password == input.current_password {
        return Err(AppError::invalid("new_password", "auth.password_unchanged"));
    }
    let hash = hash_password(app, &input.new_password, &user.username)
        .await
        .map_err(|e| rename_field(e, "new_password"))?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    iam::set_password(&mut tx, user.id, &hash, false).await?;
    iam::insert_notification(
        &mut tx,
        user.id,
        NotificationKind::PasswordChanged.as_str(),
        &serde_json::json!({ "ip": meta.ip }),
    )
    .await?;
    let mut r = audit(meta, Some(user.id), None, "auth.password_change", "user");
    r.resource_id = Some(user.id.to_string());
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    end_sessions(app, user.id, Some(session.id)).await?;
    app.events.to_user(user.id, Event::notification()).await;
    Ok(())
}

fn rename_field(err: AppError, field: &'static str) -> AppError {
    match err {
        AppError::Validation { code, .. } => AppError::Validation {
            code,
            field: Some(field),
        },
        other => other,
    }
}

// ----- roles -----------------------------------------------------------------

pub async fn list_permissions(app: &App) -> AppResult<Vec<Permission>> {
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    Ok(iam::list_permissions(&mut conn)
        .await?
        .into_iter()
        .map(|p| Permission {
            code: p.code,
            description: p.description,
        })
        .collect())
}

pub async fn list_roles(app: &App, p: &Principal, facility: Uuid) -> AppResult<Vec<Role>> {
    p.require(FacilityId(facility), codes::USER_READ)?;
    let mut conn = app.db.acquire().await.map_err(AppError::from)?;
    let catalogue = Catalogue::load(&mut conn, facility).await?;
    let mut counts: HashMap<Uuid, i64> = HashMap::new();
    for r in iam::list_user_roles(&mut conn, facility).await? {
        *counts.entry(r.role_id).or_default() += 1;
    }
    Ok(catalogue
        .roles
        .iter()
        .map(|r| Role {
            id: r.id,
            code: r.code.clone(),
            name: r.name.clone(),
            is_system: r.is_system,
            permissions: catalogue
                .permissions
                .get(&r.id)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default(),
            user_count: counts.get(&r.id).copied().unwrap_or(0),
        })
        .collect())
}

async fn checked_permissions(
    c: &mut PgConnection,
    p: &Principal,
    facility: Uuid,
    input: &[String],
) -> AppResult<BTreeSet<String>> {
    let known: BTreeSet<String> = iam::list_permission_codes(c).await?.into_iter().collect();
    let wanted: BTreeSet<String> = input.iter().cloned().collect();
    if let Some(unknown) = wanted.iter().find(|c| !known.contains(*c)) {
        tracing::debug!(%unknown, "unknown permission in role");
        return Err(AppError::invalid("permissions", "iam.permission_unknown"));
    }
    if wanted.is_empty() {
        return Err(AppError::invalid("permissions", "iam.permissions_required"));
    }
    require_all(p, facility, &wanted)?;
    Ok(wanted)
}

async fn find_role(app: &App, p: &Principal, facility: Uuid, role_id: Uuid) -> AppResult<Role> {
    list_roles(app, p, facility)
        .await?
        .into_iter()
        .find(|r| r.id == role_id)
        .ok_or(AppError::NotFound("iam.role_not_found"))
}

pub async fn create_role(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    input: &RoleInput,
) -> AppResult<Role> {
    p.require(FacilityId(facility), codes::ROLE_MANAGE)?;
    let name = validate::required("name", &input.name, 100)?;
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let perms = checked_permissions(&mut tx, p, facility, &input.permissions).await?;
    let id = Uuid::now_v7();
    let code = format!("custom_{}", id.simple());
    iam::insert_role(&mut tx, id, &code, &name, facility).await?;
    let perms: Vec<String> = perms.into_iter().collect();
    iam::set_role_permissions(&mut tx, id, &perms).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.role.create",
        "role",
    );
    r.resource_id = Some(id.to_string());
    r.details = serde_json::json!({ "name": name, "permissions": perms });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    find_role(app, p, facility, id).await
}

/// The facility's own roles only. Changes reach every holder at their next
/// request.
pub async fn update_role(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    role_id: Uuid,
    input: &RoleInput,
) -> AppResult<Role> {
    p.require(FacilityId(facility), codes::ROLE_MANAGE)?;
    let name = validate::required("name", &input.name, 100)?;
    let before = find_role(app, p, facility, role_id).await?;
    if before.is_system {
        return Err(AppError::Conflict("iam.role_is_system"));
    }
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    let perms = checked_permissions(&mut tx, p, facility, &input.permissions).await?;
    // Permissions taken away must also be ones the actor holds.
    let old: BTreeSet<String> = before.permissions.iter().cloned().collect();
    require_all(p, facility, &old)?;
    let perms: Vec<String> = perms.into_iter().collect();
    iam::rename_role(&mut tx, role_id, &name).await?;
    iam::set_role_permissions(&mut tx, role_id, &perms).await?;
    // Someone must still be able to manage users and roles here.
    for code in [codes::USER_MANAGE, codes::ROLE_MANAGE] {
        if iam::count_holders(&mut tx, facility, code, Uuid::nil()).await? == 0 {
            return Err(AppError::Conflict("iam.last_admin"));
        }
    }
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.role.update",
        "role",
    );
    r.resource_id = Some(role_id.to_string());
    r.details = serde_json::json!({ "name": name, "permissions": perms });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    find_role(app, p, facility, role_id).await
}

pub async fn delete_role(
    app: &App,
    meta: &RequestMeta,
    p: &Principal,
    facility: Uuid,
    role_id: Uuid,
) -> AppResult<()> {
    p.require(FacilityId(facility), codes::ROLE_MANAGE)?;
    let role = find_role(app, p, facility, role_id).await?;
    if role.is_system {
        return Err(AppError::Conflict("iam.role_is_system"));
    }
    let mut tx = app.db.begin().await.map_err(AppError::from)?;
    if iam::count_role_grants(&mut tx, role_id).await? > 0 {
        return Err(AppError::Conflict("iam.role_in_use"));
    }
    iam::delete_role(&mut tx, role_id).await?;
    let mut r = audit(
        meta,
        Some(p.user_id.0),
        Some(facility),
        "iam.role.delete",
        "role",
    );
    r.resource_id = Some(role_id.to_string());
    r.details = serde_json::json!({ "name": role.name });
    rosela_db::repo::audit::append(&mut tx, &r).await?;
    tx.commit().await?;
    Ok(())
}
