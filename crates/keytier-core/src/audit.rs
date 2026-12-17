//! Tamper-evident audit log: every entry commits to the previous one with
//! SHA-256, so editing or deleting history breaks the chain.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::{AuditEntry, Project};

const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn entry_hash(seq: u64, at: &str, action: &str, subject: &str, detail: &str, prev: &str) -> String {
    let canonical =
        serde_json::to_string(&(seq, at, action, subject, detail, prev)).expect("tuple of strings serialises");
    hex(&Sha256::digest(canonical.as_bytes()))
}

/// Append an event to the project's audit chain.
pub fn append(project: &mut Project, now: &str, action: &str, subject: &str, detail: &str) {
    let (seq, prev) = match project.audit.last() {
        Some(e) => (e.seq + 1, e.hash.clone()),
        None => (1, GENESIS.to_string()),
    };
    let hash = entry_hash(seq, now, action, subject, detail, &prev);
    project.audit.push(AuditEntry {
        seq,
        at: now.into(),
        action: action.into(),
        subject: subject.into(),
        detail: detail.into(),
        prev,
        hash,
    });
    project.meta.modified_at = now.into();
}

/// Result of verifying the chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub ok: bool,
    pub entries: usize,
    /// Sequence number of the first entry that fails.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broken_at: Option<u64>,
    /// Hash of the newest entry (the chain head).
    pub head: String,
}

/// Check every link of the chain.
pub fn verify(entries: &[AuditEntry]) -> Verification {
    let mut prev = GENESIS.to_string();
    for (i, e) in entries.iter().enumerate() {
        let expected = entry_hash(e.seq, &e.at, &e.action, &e.subject, &e.detail, &prev);
        if e.seq != i as u64 + 1 || e.prev != prev || e.hash != expected {
            return Verification { ok: false, entries: entries.len(), broken_at: Some(e.seq), head: prev };
        }
        prev = e.hash.clone();
    }
    Verification { ok: true, entries: entries.len(), broken_at: None, head: prev }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_verifies_and_detects_tampering() {
        let mut p = Project::new("t", "o", "t0");
        append(&mut p, "t1", "issue", "AA1-1", "to Pat");
        append(&mut p, "t2", "lost", "AA1-1", "reported");
        append(&mut p, "t3", "rekey", "AA1", "chamber 4");
        let v = verify(&p.audit);
        assert!(v.ok);
        assert_eq!(v.entries, 3);
        assert_eq!(v.head, p.audit[2].hash);

        let mut bad = p.audit.clone();
        bad[1].detail = "nothing happened".into();
        assert_eq!(verify(&bad).broken_at, Some(2));

        let mut removed = p.audit.clone();
        removed.remove(1);
        assert!(!verify(&removed).ok);
    }
}
