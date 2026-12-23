// SPDX-License-Identifier: AGPL-3.0-or-later
//! Audit events and their hash chain.
//!
//! Every row stores the SHA-256 of the previous row's hash plus its own
//! canonical content, so a deleted or edited row breaks the chain. The
//! database also blocks UPDATE and DELETE on `audit.event` with a trigger.

use serde::Serialize;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

/// Hash used before the first event of an installation.
pub const GENESIS_HASH: [u8; 32] = [0u8; 32];

/// Content covered by the hash. Field order is fixed by the struct, and the
/// timestamp is truncated to microseconds to match PostgreSQL.
#[derive(Debug, Clone, Serialize)]
pub struct AuditRecord {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    pub actor_user_id: Option<Uuid>,
    pub facility_id: Option<Uuid>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<String>,
    pub outcome: Outcome,
    pub ip: Option<String>,
    pub request_id: Option<String>,
    pub reason: Option<String>,
    pub details: serde_json::Value,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Denied,
    Failure,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Success => "success",
            Outcome::Denied => "denied",
            Outcome::Failure => "failure",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "success" => Some(Outcome::Success),
            "denied" => Some(Outcome::Denied),
            "failure" => Some(Outcome::Failure),
            _ => None,
        }
    }
}

impl AuditRecord {
    /// Creates a record stamped now, truncated to microsecond precision.
    pub fn now(action: &str, resource_type: &str) -> Self {
        let now = OffsetDateTime::now_utc();
        let micros = now.nanosecond() / 1_000 * 1_000;
        Self {
            id: Uuid::now_v7(),
            occurred_at: now.replace_nanosecond(micros).unwrap_or(now),
            actor_user_id: None,
            facility_id: None,
            action: action.to_owned(),
            resource_type: resource_type.to_owned(),
            resource_id: None,
            outcome: Outcome::Success,
            ip: None,
            request_id: None,
            reason: None,
            details: serde_json::Value::Object(Default::default()),
        }
    }

    /// Canonical bytes: compact JSON with keys in struct order, and every
    /// object inside `details` sorted by key. PostgreSQL `jsonb` reorders
    /// keys, so the hash must not depend on insertion order.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut copy = self.clone();
        copy.details = serde_json::Value::Null;
        let mut out = serde_json::to_vec(&copy).unwrap_or_default();
        // Replace the trailing `"details":null}` with the canonical form.
        let tail = b"null}";
        out.truncate(out.len().saturating_sub(tail.len()));
        write_canonical(&self.details, &mut out);
        out.push(b'}');
        out
    }

    /// Chain hash: SHA-256(previous hash || canonical bytes).
    pub fn chain_hash(&self, previous: &[u8]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(previous);
        hasher.update(self.canonical_bytes());
        hasher.finalize().into()
    }
}

fn write_canonical(value: &serde_json::Value, out: &mut Vec<u8>) {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push(b'{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                out.extend(serde_json::to_vec(key).unwrap_or_default());
                out.push(b':');
                write_canonical(&map[key.as_str()], out);
            }
            out.push(b'}');
        }
        serde_json::Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_canonical(item, out);
            }
            out.push(b']');
        }
        other => out.extend(serde_json::to_vec(other).unwrap_or_default()),
    }
}

/// Result of checking a sequence of stored events.
#[derive(Debug, PartialEq, Eq)]
pub enum ChainCheck {
    Intact { events: u64 },
    Broken { at_seq: i64 },
}

/// Verifies stored `(seq, record, prev_hash, hash)` rows in sequence order.
pub fn verify_chain<'a>(
    rows: impl IntoIterator<Item = (i64, &'a AuditRecord, &'a [u8], &'a [u8])>,
) -> ChainCheck {
    let mut expected_prev: Vec<u8> = GENESIS_HASH.to_vec();
    let mut count = 0;
    for (seq, record, prev, hash) in rows {
        if prev != expected_prev.as_slice() || record.chain_hash(prev).as_slice() != hash {
            return ChainCheck::Broken { at_seq: seq };
        }
        expected_prev = hash.to_vec();
        count += 1;
    }
    ChainCheck::Intact { events: count }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_tampering() {
        let a = AuditRecord::now("auth.login", "user");
        let mut b = AuditRecord::now("core.unit.create", "unit");
        let ha = a.chain_hash(&GENESIS_HASH);
        let hb = b.chain_hash(&ha);
        let rows = vec![
            (1, &a, &GENESIS_HASH[..], &ha[..]),
            (2, &b, &ha[..], &hb[..]),
        ];
        assert_eq!(verify_chain(rows), ChainCheck::Intact { events: 2 });

        b.action = "core.unit.delete".into();
        let rows = vec![
            (1, &a, &GENESIS_HASH[..], &ha[..]),
            (2, &b, &ha[..], &hb[..]),
        ];
        assert_eq!(verify_chain(rows), ChainCheck::Broken { at_seq: 2 });
    }

    #[test]
    fn hash_ignores_key_order() {
        let mut a = AuditRecord::now("a", "x");
        a.details = serde_json::json!({"b": 1, "a": {"y": 2, "x": [1, {"d": 0, "c": 1}]}});
        let mut b = a.clone();
        b.details = serde_json::json!({"a": {"x": [1, {"c": 1, "d": 0}], "y": 2}, "b": 1});
        assert_eq!(a.chain_hash(&GENESIS_HASH), b.chain_hash(&GENESIS_HASH));
        let text = String::from_utf8(a.canonical_bytes()).unwrap();
        assert!(
            text.ends_with(r#""details":{"a":{"x":[1,{"c":1,"d":0}],"y":2},"b":1}}"#),
            "{text}"
        );
    }

    #[test]
    fn detects_removed_row() {
        let a = AuditRecord::now("a", "x");
        let b = AuditRecord::now("b", "x");
        let ha = a.chain_hash(&GENESIS_HASH);
        let hb = b.chain_hash(&ha);
        let rows = vec![(2, &b, &ha[..], &hb[..])];
        assert_eq!(verify_chain(rows), ChainCheck::Broken { at_seq: 2 });
    }
}
