// SPDX-License-Identifier: AGPL-3.0-or-later
//! Opt-in installation registry and usage statistics.
//!
//! Every option is off until a facility admin turns it on, and nothing is
//! sent before that. Patient data, NIK, employee names, diagnoses, actions,
//! prescriptions, bills, user IP addresses and audit log contents are never
//! part of any payload: the payload types below simply have no field for
//! them, and `deny_unknown_fields` plus the field-list test keep it that way.
//!
//! The worker sends what [`preview`] shows, nothing more, to the registry
//! configured in `telemetry.registry_url`.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Payload schema version. Bump it whenever a payload field changes.
pub const SCHEMA_VERSION: u32 = 2;

/// Environment variable that disables every transmission, whatever the
/// settings in the UI say. Intended for hospitals on closed networks.
pub const KILL_SWITCH_ENV: &str = "ROSELA_TELEMETRY";

/// The four independent choices, all false by default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct TelemetrySettings {
    /// Daily update check: version, OS and a random installation ID.
    pub update_check: bool,
    /// Register the facility (name, kind, regency, province, optional email).
    pub register_facility: bool,
    /// Allow the facility name and city on the project's public user list.
    pub public_listing: bool,
    /// Monthly basic statistics in ranges, never exact patient counts.
    pub basic_stats: bool,
}

impl TelemetrySettings {
    pub fn any_enabled(&self) -> bool {
        self.update_check || self.register_facility || self.public_listing || self.basic_stats
    }
}

/// Reads the kill switch. Any of `off`, `0`, `false` or `disabled` turns
/// telemetry off for the whole installation.
pub fn kill_switch_active(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "false" | "disabled")
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCheckPayload {
    pub schema_version: u32,
    pub installation_id: Uuid,
    pub rosela_version: String,
    pub os: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct FacilityRegistrationPayload {
    pub schema_version: u32,
    pub installation_id: Uuid,
    /// Stands for the facility without revealing its id, see [`facility_ref`].
    pub facility_ref: Uuid,
    pub facility_name: String,
    pub facility_kind: String,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub contact_email: Option<String>,
    pub public_listing: bool,
}

/// Counts of one facility, reported as ranges such as `"100-499"`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BasicStatsPayload {
    pub schema_version: u32,
    pub installation_id: Uuid,
    pub facility_ref: Uuid,
    pub rosela_version: String,
    pub enabled_modules: Vec<String>,
    pub active_users_range: String,
    pub monthly_visits_range: String,
    pub bed_count_range: String,
}

/// Exactly what would be sent for the current settings. `None` means that
/// message is not sent. Shown to admins through "Lihat contoh data".
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct TelemetryPreview {
    pub kill_switch_active: bool,
    pub update_check: Option<UpdateCheckPayload>,
    pub facility_registration: Option<FacilityRegistrationPayload>,
    pub basic_stats: Option<BasicStatsPayload>,
}

/// The registry's answer to an update check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct UpdateAnswer {
    /// The newest released version, for example `0.2.0`.
    pub latest_version: String,
    /// Release notes and download page.
    pub release_url: Option<String>,
    /// The newest release fixes a security problem.
    pub security: bool,
}

/// A stable id for a facility that cannot be turned back into its id:
/// a name-based UUID of the facility id under the installation id.
pub fn facility_ref(installation_id: Uuid, facility_id: Uuid) -> Uuid {
    Uuid::new_v5(&installation_id, facility_id.as_bytes())
}

/// True when `latest` is a newer version than `current`, by SemVer: a test
/// build (`0.2.0-beta.1`) comes before its release (`0.2.0`).
pub fn is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| {
        let v = v.trim();
        semver::Version::parse(v.strip_prefix('v').unwrap_or(v)).ok()
    };
    match (parse(latest), parse(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// Facility facts that may appear in a registration payload.
#[derive(Debug, Clone)]
pub struct FacilityFacts {
    pub facility_ref: Uuid,
    pub name: String,
    pub kind: String,
    pub regency: Option<String>,
    pub province: Option<String>,
    pub contact_email: Option<String>,
}

/// Aggregate facts for basic statistics (already reduced to ranges).
#[derive(Debug, Clone, Default)]
pub struct UsageFacts {
    pub enabled_modules: Vec<String>,
    pub active_users: u64,
    pub monthly_visits: u64,
    pub beds: u64,
}

/// Buckets a count into a coarse range so exact numbers never leave the
/// installation.
pub fn range(count: u64) -> String {
    match count {
        0 => "0".into(),
        1..=9 => "1-9".into(),
        10..=49 => "10-49".into(),
        50..=99 => "50-99".into(),
        100..=499 => "100-499".into(),
        500..=999 => "500-999".into(),
        1_000..=4_999 => "1000-4999".into(),
        5_000..=9_999 => "5000-9999".into(),
        _ => "10000+".into(),
    }
}

pub struct PreviewInput<'a> {
    pub settings: &'a TelemetrySettings,
    pub kill_switch: bool,
    /// The installation ID, or a placeholder while nobody has consented yet.
    pub installation_id: Uuid,
    pub rosela_version: &'a str,
    pub os: &'a str,
    pub facility: &'a FacilityFacts,
    pub usage: &'a UsageFacts,
}

pub fn preview(input: PreviewInput<'_>) -> TelemetryPreview {
    if input.kill_switch {
        return TelemetryPreview {
            kill_switch_active: true,
            ..Default::default()
        };
    }
    let s = input.settings;
    TelemetryPreview {
        kill_switch_active: false,
        update_check: s.update_check.then(|| UpdateCheckPayload {
            schema_version: SCHEMA_VERSION,
            installation_id: input.installation_id,
            rosela_version: input.rosela_version.to_owned(),
            os: input.os.to_owned(),
        }),
        facility_registration: s.register_facility.then(|| FacilityRegistrationPayload {
            schema_version: SCHEMA_VERSION,
            installation_id: input.installation_id,
            facility_ref: input.facility.facility_ref,
            facility_name: input.facility.name.clone(),
            facility_kind: input.facility.kind.clone(),
            regency: input.facility.regency.clone(),
            province: input.facility.province.clone(),
            contact_email: input.facility.contact_email.clone(),
            public_listing: s.public_listing,
        }),
        basic_stats: s.basic_stats.then(|| BasicStatsPayload {
            schema_version: SCHEMA_VERSION,
            installation_id: input.installation_id,
            facility_ref: input.facility.facility_ref,
            rosela_version: input.rosela_version.to_owned(),
            enabled_modules: input.usage.enabled_modules.clone(),
            active_users_range: range(input.usage.active_users),
            monthly_visits_range: range(input.usage.monthly_visits),
            bed_count_range: range(input.usage.beds),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> (FacilityFacts, UsageFacts) {
        (
            FacilityFacts {
                facility_ref: Uuid::nil(),
                name: "Klinik Contoh".into(),
                kind: "clinic".into(),
                regency: Some("Kabupaten Contoh".into()),
                province: Some("Jawa Tengah".into()),
                contact_email: None,
            },
            UsageFacts {
                active_users: 12,
                ..Default::default()
            },
        )
    }

    #[test]
    fn everything_is_off_by_default() {
        let settings = TelemetrySettings::default();
        assert!(!settings.any_enabled());
        let (f, u) = facts();
        let p = preview(PreviewInput {
            settings: &settings,
            kill_switch: false,
            installation_id: Uuid::nil(),
            rosela_version: "0.1.0",
            os: "linux",
            facility: &f,
            usage: &u,
        });
        assert!(p.update_check.is_none() && p.facility_registration.is_none());
        assert!(p.basic_stats.is_none());
    }

    #[test]
    fn kill_switch_wins() {
        assert!(kill_switch_active(Some("off")));
        assert!(kill_switch_active(Some(" OFF ")));
        assert!(!kill_switch_active(Some("on")));
        assert!(!kill_switch_active(None));
        let settings = TelemetrySettings {
            update_check: true,
            register_facility: true,
            public_listing: true,
            basic_stats: true,
        };
        let (f, u) = facts();
        let p = preview(PreviewInput {
            settings: &settings,
            kill_switch: true,
            installation_id: Uuid::nil(),
            rosela_version: "0.1.0",
            os: "linux",
            facility: &f,
            usage: &u,
        });
        assert!(p.kill_switch_active && p.update_check.is_none() && p.basic_stats.is_none());
    }

    /// Any new payload field must be added here on purpose, after review.
    #[test]
    fn payload_fields_are_reviewed() {
        let settings = TelemetrySettings {
            update_check: true,
            register_facility: true,
            public_listing: false,
            basic_stats: true,
        };
        let (f, u) = facts();
        let p = preview(PreviewInput {
            settings: &settings,
            kill_switch: false,
            installation_id: Uuid::nil(),
            rosela_version: "0.1.0",
            os: "linux",
            facility: &f,
            usage: &u,
        });
        let keys = |v: serde_json::Value| -> Vec<String> {
            let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
            k.sort();
            k
        };
        assert_eq!(
            keys(serde_json::to_value(p.update_check.unwrap()).unwrap()),
            ["installation_id", "os", "rosela_version", "schema_version"]
        );
        assert_eq!(
            keys(serde_json::to_value(p.facility_registration.unwrap()).unwrap()),
            [
                "contact_email",
                "facility_kind",
                "facility_name",
                "facility_ref",
                "installation_id",
                "province",
                "public_listing",
                "regency",
                "schema_version"
            ]
        );
        let stats = p.basic_stats.unwrap();
        assert_eq!(stats.active_users_range, "10-49");
        assert_eq!(
            keys(serde_json::to_value(stats).unwrap()),
            [
                "active_users_range",
                "bed_count_range",
                "enabled_modules",
                "facility_ref",
                "installation_id",
                "monthly_visits_range",
                "rosela_version",
                "schema_version"
            ]
        );
    }

    #[test]
    fn versions_and_refs() {
        assert!(is_newer("0.2.0", "0.1.9"));
        assert!(is_newer("v1.0.0", "0.9.0-rc.1"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(is_newer("0.2.0", "0.2.0-beta.2"));
        assert!(is_newer("0.2.0-beta.10", "0.2.0-beta.9"));
        assert!(!is_newer("0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer("garbage", "0.1.0"));
        let i = Uuid::from_u128(1);
        let f = Uuid::from_u128(2);
        assert_eq!(facility_ref(i, f), facility_ref(i, f));
        assert_ne!(facility_ref(i, f), f);
        assert_ne!(facility_ref(Uuid::from_u128(3), f), facility_ref(i, f));
    }

    #[test]
    fn ranges() {
        assert_eq!(range(0), "0");
        assert_eq!(range(9), "1-9");
        assert_eq!(range(10_000), "10000+");
    }
}
