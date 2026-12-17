//! System checks: depth rules, pinning rules, cross-keying, coverage,
//! emergency access and register hygiene — run before anything is cut.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::model::{CopyStatus, Project};
use crate::shear::{operates, shear_masks, shear_sets, theoretical_keys};

/// How serious an issue is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// One finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub severity: Severity,
    pub code: String,
    pub title: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub doors: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copies: Vec<String>,
}

/// Summary numbers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub keys: usize,
    pub cylinders: usize,
    pub doors: usize,
    pub levels: usize,
    /// Key × cylinder pairs tested for cross-keying.
    pub pairs_checked: usize,
    /// Pairs where a key turns a cylinder it should not.
    pub unintended: usize,
    /// Highest number of possible bittings that turn any one cylinder.
    pub max_theoretical_keys: u64,
    pub copies_out: usize,
    pub copies_missing: usize,
    pub doors_exposed: usize,
}

/// Full report.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub issues: Vec<Issue>,
    pub stats: Stats,
}

impl Report {
    fn push(
        &mut self,
        severity: Severity,
        code: &str,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) -> &mut Issue {
        self.issues.push(Issue {
            severity,
            code: code.into(),
            title: title.into(),
            detail: detail.into(),
            nodes: Vec::new(),
            doors: Vec::new(),
            copies: Vec::new(),
        });
        self.issues.last_mut().expect("just pushed")
    }

    /// Number of issues at a severity.
    pub fn count(&self, s: Severity) -> usize {
        self.issues.iter().filter(|i| i.severity == s).count()
    }
}

/// Doors each key bitting actually opens (by the pinning, not the plan).
pub fn doors_opened(project: &Project, bitting: &crate::Bitting) -> Vec<String> {
    let Some(sys) = &project.system else { return Vec::new() };
    sys.cylinders.iter().filter(|c| operates(&shear_masks(sys, c), bitting)).map(|c| c.door_id.clone()).collect()
}

/// Run every check. `now` is used for overdue keys.
pub fn check(project: &Project, now: &str) -> Report {
    let mut r = Report::default();
    r.stats.doors = project.doors.len();
    let Some(sys) = &project.system else {
        if !project.doors.is_empty() {
            r.push(
                Severity::Info,
                "no-system",
                "No key system yet",
                "Draw doors, drag roles onto rooms, then propose tiers.",
            );
        }
        return r;
    };
    let pins = sys.params.pins as usize;
    let profile = &sys.profile;
    r.stats.keys = sys.nodes.len();
    r.stats.cylinders = sys.cylinders.len();
    r.stats.levels = sys.levels.len() + 1;
    let door_label: HashMap<&str, String> = project.doors.iter().map(|d| (d.id.as_str(), d.label())).collect();
    let idx = sys.index();

    // Depth rules on every key.
    for n in &sys.nodes {
        let v = profile.bitting_violations(&n.bitting, pins);
        if !v.is_empty() {
            r.push(Severity::Error, "depth-rules", format!("{} breaks {} rules", n.symbol, profile.name), v.join("; "))
                .nodes
                .push(n.id.clone());
        }
        if let Some(p) = &n.parent
            && !idx.contains_key(p.as_str())
        {
            r.push(
                Severity::Error,
                "broken-parent",
                format!("{} has a missing parent", n.symbol),
                "The hierarchy is corrupt.",
            )
            .nodes
            .push(n.id.clone());
        }
    }

    // Duplicate bittings.
    let mut by_bitting: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for n in &sys.nodes {
        by_bitting.entry(n.bitting.to_string()).or_default().push(n.id.as_str());
    }
    for ids in by_bitting.values().filter(|v| v.len() > 1) {
        let syms: Vec<String> = ids.iter().filter_map(|i| sys.node(i)).map(|n| n.symbol.clone()).collect();
        r.push(
            Severity::Error,
            "duplicate-bitting",
            format!("{} share one bitting", syms.join(", ")),
            "Two keys with the same cuts are the same key.",
        )
        .nodes = ids.iter().map(|s| s.to_string()).collect();
    }

    // Pinning rules and cross-keying.
    let masks: Vec<Vec<u16>> = sys.cylinders.iter().map(|c| shear_masks(sys, c)).collect();
    let mut unintended: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (ci, cyl) in sys.cylinders.iter().enumerate() {
        let label = door_label.get(cyl.door_id.as_str()).cloned().unwrap_or_else(|| cyl.door_id.clone());
        if !door_label.contains_key(cyl.door_id.as_str()) {
            r.push(
                Severity::Error,
                "orphan-cylinder",
                format!("Cylinder for a deleted door ({})", cyl.door_id),
                "Remove it or re-key the door.",
            );
        }
        if !idx.contains_key(cyl.node_id.as_str()) {
            r.push(
                Severity::Error,
                "orphan-cylinder",
                format!("{label} is keyed to a missing key"),
                "Re-key the door.",
            )
            .doors
            .push(cyl.door_id.clone());
            continue;
        }
        if !cyl.extra.is_empty() {
            r.push(
                Severity::Warning,
                "cross-keyed",
                format!("{label} is deliberately cross-keyed"),
                "Cross-keying adds shear points and lets more unissued bittings turn the cylinder. Prefer giving the holder a second key.",
            )
            .doors
            .push(cyl.door_id.clone());
        }
        for (chamber, set) in shear_sets(sys, cyl).iter().enumerate() {
            let depths: Vec<u8> = set.iter().copied().collect();
            if depths.len() > profile.max_shear_points as usize {
                r.push(
                    Severity::Error,
                    "shear-points",
                    format!("{label}: chamber {} needs {} shear points", chamber + 1, depths.len()),
                    format!("{} allows at most {}.", profile.name, profile.max_shear_points),
                )
                .doors
                .push(cyl.door_id.clone());
            }
            if let Some(w) = depths.windows(2).find(|w| w[1] - w[0] < profile.min_master_pin) {
                r.push(
                    Severity::Error,
                    "master-pin",
                    format!("{label}: chamber {} needs a {}-step master pin", chamber + 1, w[1] - w[0]),
                    format!("Master pins thinner than {} steps can tip or jam.", profile.min_master_pin),
                )
                .doors
                .push(cyl.door_id.clone());
            }
        }
        r.stats.max_theoretical_keys = r.stats.max_theoretical_keys.max(theoretical_keys(&masks[ci]));
        let intended = sys.intended(cyl);
        for n in &sys.nodes {
            r.stats.pairs_checked += 1;
            if operates(&masks[ci], &n.bitting) && !intended.contains(&n.id) {
                r.stats.unintended += 1;
                unintended.entry(n.id.clone()).or_default().insert(cyl.door_id.clone());
            }
        }
    }
    for (node_id, doors) in unintended {
        let n = sys.node(&node_id).expect("indexed");
        let names: Vec<String> = doors.iter().filter_map(|d| door_label.get(d.as_str()).cloned()).collect();
        let issue = r.push(
            Severity::Error,
            "cross-keying",
            format!("{} also opens {} door(s) outside its branch", n.symbol, doors.len()),
            format!("Unintended access: {}.", names.join(", ")),
        );
        issue.nodes.push(node_id);
        issue.doors = doors.into_iter().collect();
    }

    // Doors without a cylinder.
    let keyed: BTreeSet<&str> = sys.cylinders.iter().map(|c| c.door_id.as_str()).collect();
    let unkeyed: Vec<String> =
        project.doors.iter().filter(|d| !keyed.contains(d.id.as_str())).map(|d| d.id.clone()).collect();
    if !unkeyed.is_empty() {
        let names: Vec<String> = unkeyed.iter().filter_map(|d| door_label.get(d.as_str()).cloned()).collect();
        let title = format!("{} door(s) have no cylinder", unkeyed.len());
        r.push(Severity::Warning, "unkeyed-door", title, format!("Key them into the system: {}.", names.join(", ")))
            .doors = unkeyed;
    }

    // Role coverage.
    let opened: HashMap<&str, BTreeSet<String>> = sys
        .nodes
        .iter()
        .map(|n| {
            let doors: BTreeSet<String> = sys
                .cylinders
                .iter()
                .zip(&masks)
                .filter(|(_, m)| operates(m, &n.bitting))
                .map(|(c, _)| c.door_id.clone())
                .collect();
            (n.id.as_str(), doors)
        })
        .collect();
    for role in &project.roles {
        let need = project.role_doors(role);
        if need.is_empty() {
            continue;
        }
        let keys =
            sys.role_keys.iter().find(|rk| rk.role_id == role.id).map(|rk| rk.node_ids.clone()).unwrap_or_default();
        let have: BTreeSet<String> = keys.iter().filter_map(|k| opened.get(k.as_str())).flatten().cloned().collect();
        let missing: Vec<String> = need.difference(&have).cloned().collect();
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().filter_map(|d| door_label.get(d.as_str()).cloned()).collect();
            let title = format!("{} cannot open {} door(s) it needs", role.name, missing.len());
            r.push(
                Severity::Warning,
                "role-uncovered",
                title,
                format!("Re-propose tiers or issue extra keys: {}.", names.join(", ")),
            )
            .doors = missing;
        } else if keys.len() > 1 {
            let title = format!("{} carries {} keys", role.name, keys.len());
            r.push(
                Severity::Info,
                "role-split",
                title,
                "Its area overlaps another role's, so no single master fits it without over-granting.",
            )
            .nodes = keys;
        }
    }

    // Emergency access (DOJ review of the 2022 Uvalde response: no master
    // key for all interior doors, 40+ minutes spent looking for keys).
    let interior = project.interior_doors();
    if !interior.is_empty() {
        let full: Vec<&str> =
            sys.nodes.iter().filter(|n| interior.is_subset(&opened[n.id.as_str()])).map(|n| n.id.as_str()).collect();
        if full.is_empty() {
            r.push(
                Severity::Error,
                "emergency-access",
                "No key opens every interior door",
                "Responders need one key for all interior doors. Re-key so the top master covers them.",
            );
        } else {
            let emergency_roles: Vec<&str> =
                project.roles.iter().filter(|r| r.emergency).map(|r| r.id.as_str()).collect();
            let held = sys
                .role_keys
                .iter()
                .filter(|rk| emergency_roles.contains(&rk.role_id.as_str()))
                .any(|rk| rk.node_ids.iter().any(|k| full.contains(&k.as_str())));
            let issued = project.copies.iter().any(|c| {
                full.contains(&c.node_id.as_str())
                    && c.status == CopyStatus::Issued
                    && c.holder_id
                        .as_deref()
                        .and_then(|h| project.person(h))
                        .is_some_and(|p| p.role_ids.iter().any(|r| emergency_roles.contains(&r.as_str())))
            });
            if !held {
                r.push(
                    Severity::Warning,
                    "emergency-access",
                    "No emergency role holds the all-interior-doors key",
                    "Mark a responder or Knox-box role as emergency and give it the top master, so responders never have to search for keys.",
                );
            } else if !issued && !project.copies.is_empty() {
                r.push(
                    Severity::Warning,
                    "emergency-access",
                    "The emergency key has not been issued",
                    "Cut a copy of the top master and issue it to the emergency role's holder (e.g. the Knox box).",
                );
            }
        }
    }

    // Copies in circulation.
    let mut exposed: BTreeSet<String> = BTreeSet::new();
    let current: HashMap<&str, &crate::Bitting> = sys.nodes.iter().map(|n| (n.id.as_str(), &n.bitting)).collect();
    for c in &project.copies {
        if !c.status.exists() {
            continue;
        }
        if c.status == CopyStatus::Issued {
            r.stats.copies_out += 1;
        }
        let stamp = copy_stamp(project, c);
        let doors: Vec<String> = sys
            .cylinders
            .iter()
            .zip(&masks)
            .filter(|(_, m)| operates(m, &c.bitting))
            .map(|(cyl, _)| cyl.door_id.clone())
            .collect();
        let is_current = current.get(c.node_id.as_str()).is_some_and(|b| **b == c.bitting);
        if c.status.is_missing() {
            r.stats.copies_missing += 1;
            if !doors.is_empty() {
                exposed.extend(doors.iter().cloned());
                let issue = r.push(
                    Severity::Error,
                    "lost-key-exposure",
                    format!(
                        "{} {} still opens {} door(s)",
                        if c.status == CopyStatus::Stolen { "Stolen" } else { "Lost" },
                        stamp,
                        doors.len()
                    ),
                    "Open the Lost keys view for the smallest rekey that closes the gap.",
                );
                issue.copies.push(c.id.clone());
                issue.doors = doors;
            }
        } else if !is_current {
            let issue = r.push(
                Severity::Warning,
                "superseded-copy",
                format!("{stamp} was cut before a rekey"),
                if doors.is_empty() {
                    "It no longer opens anything: recut it and collect the old key."
                } else {
                    "It still opens some doors: collect and recut it."
                },
            );
            issue.copies.push(c.id.clone());
            issue.doors = doors;
        }
        if c.status == CopyStatus::Issued {
            if let Some(p) = c.holder_id.as_deref().and_then(|h| project.person(h))
                && !p.active
            {
                r.push(
                    Severity::Warning,
                    "inactive-holder",
                    format!("{} still holds {stamp}", p.name),
                    "Collect keys from people who have left.",
                )
                .copies
                .push(c.id.clone());
            }
            let overdue = project.issuances.iter().any(|i| {
                i.copy_id == c.id
                    && i.returned_at.is_none()
                    && i.due_at.as_deref().is_some_and(|d| !d.is_empty() && d < now)
            });
            if overdue {
                r.push(
                    Severity::Warning,
                    "overdue",
                    format!("{stamp} is past its return date"),
                    "Collect or renew the loan.",
                )
                .copies
                .push(c.id.clone());
            }
        }
    }
    r.stats.doors_exposed = exposed.len();

    // Copies cut for a previous key system.
    for c in project.copies.iter().filter(|c| c.status.exists() && sys.node(&c.node_id).is_none()) {
        r.push(
            Severity::Warning,
            "orphan-copy",
            format!("{} belongs to a replaced key system", copy_stamp(project, c)),
            "Collect and destroy keys from earlier systems.",
        )
        .copies
        .push(c.id.clone());
    }

    // Reserved structural keys should not be in circulation.
    for c in project.copies.iter().filter(|c| c.status.exists()) {
        if sys.node(&c.node_id).is_some_and(|n| n.reserved) {
            r.push(
                Severity::Info,
                "reserved-key-cut",
                format!("{} is a reserved structural key", copy_stamp(project, c)),
                "Reserved masters exist to keep the hierarchy even; issuing one widens access.",
            )
            .copies
            .push(c.id.clone());
        }
    }

    if r.stats.max_theoretical_keys > 256 {
        r.push(
            Severity::Info,
            "incidental-keys",
            format!("Up to {} bittings could turn one cylinder", r.stats.max_theoretical_keys),
            "Each master pin doubles the bittings a cylinder accepts. Fewer tiers or constant chambers reduce it.",
        );
    }

    r.issues.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.code.cmp(&b.code)));
    r
}

/// Stamp text of a copy, e.g. `AA1-3`.
pub fn copy_stamp(project: &Project, c: &crate::model::KeyCopy) -> String {
    let sym = project
        .system
        .as_ref()
        .and_then(|s| s.node(&c.node_id))
        .map(|n| n.symbol.clone())
        .unwrap_or_else(|| if c.symbol.is_empty() { "?".into() } else { c.symbol.clone() });
    format!("{sym}-{}", c.number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::propose;
    use crate::model::GenParams;
    use crate::sample;

    fn system() -> Project {
        let mut p = sample::building("t");
        p.system = Some(propose(&p, &GenParams { seed: 21, ..Default::default() }, None, "t").unwrap().system);
        p
    }

    #[test]
    fn clean_system_has_no_errors() {
        let p = system();
        let r = check(&p, "t");
        assert_eq!(r.count(Severity::Error), 0, "{:#?}", r.issues);
        assert!(r.stats.pairs_checked > 100);
        assert_eq!(r.stats.cylinders, p.doors.len());
    }

    #[test]
    fn detects_cross_keying() {
        let mut p = system();
        let sys = p.system.as_mut().unwrap();
        // Force two change keys under different masters to share cuts in a
        // way that lets one open the other's door: copy a sibling's bitting.
        let leaves: Vec<usize> =
            (0..sys.nodes.len()).filter(|&i| sys.nodes[i].level as usize == sys.levels.len()).collect();
        let a = leaves[0];
        let b = *leaves.last().unwrap();
        sys.nodes[b].bitting = sys.nodes[a].bitting.clone();
        let r = check(&p, "t");
        assert!(r.issues.iter().any(|i| i.code == "duplicate-bitting"));
        assert!(r.issues.iter().any(|i| i.code == "cross-keying"));
        assert!(r.stats.unintended > 0);
    }

    #[test]
    fn detects_macs_and_thin_master_pins() {
        let mut p = system();
        let sys = p.system.as_mut().unwrap();
        let last = sys.nodes.len() - 1;
        sys.nodes[last].bitting = "090909".parse().unwrap();
        let r = check(&p, "t");
        assert!(r.issues.iter().any(|i| i.code == "depth-rules"));
    }

    #[test]
    fn detects_missing_emergency_key() {
        let mut p = system();
        for r in &mut p.roles {
            r.emergency = false;
        }
        let r = check(&p, "t");
        assert!(r.issues.iter().any(|i| i.code == "emergency-access"));
    }
}
