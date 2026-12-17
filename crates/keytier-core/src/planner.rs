//! Proposes key tiers from the building and the roles dragged onto it.
//!
//! Doors become change-key groups (one per door unless tagged keyed-alike).
//! Each role's door set is a candidate master. A key hierarchy can only give
//! a role a single key when the chosen sets form a *laminar family* (any two
//! are disjoint or nested), so candidates are accepted in priority order —
//! roles with more people first — and a role whose set overlaps an accepted
//! one is covered by the fewest whole branches instead (it carries 2+ keys).
//! Shallow leaves are padded with reserved pass-through masters so every
//! change key sits on the same level, as total position progression needs.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::{Error, Result};

/// One node of the proposed hierarchy (before bittings exist).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanNode {
    pub parent: Option<usize>,
    /// Leaf (change-key group) indices under this node.
    pub leaves: BTreeSet<usize>,
    /// Roles whose need is exactly this node.
    pub roles: Vec<String>,
    pub label: String,
    pub reserved: bool,
    pub depth: usize,
    /// Doors keyed directly to this node (only for change-key nodes).
    pub doors: Vec<String>,
}

/// A role that needs more than one key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitRole {
    pub role_id: String,
    pub keys: usize,
}

/// The proposed hierarchy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub nodes: Vec<PlanNode>,
    /// Levels below the top master (the change-key level is `height`).
    pub height: usize,
    /// Plan-node indices recommended for each role.
    pub role_nodes: Vec<(String, Vec<usize>)>,
    pub split_roles: Vec<SplitRole>,
    pub notes: Vec<String>,
}

impl Plan {
    /// Children of each node, in index order.
    pub fn children(&self) -> Vec<Vec<usize>> {
        let mut ch = vec![Vec::new(); self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if let Some(p) = n.parent {
                ch[p].push(i);
            }
        }
        ch
    }

    /// Largest number of children of any node at level `level - 1`.
    pub fn fan_out(&self, level: usize) -> usize {
        let ch = self.children();
        self.nodes.iter().enumerate().filter(|(_, n)| n.depth + 1 == level).map(|(i, _)| ch[i].len()).max().unwrap_or(0)
    }
}

struct Leaf {
    doors: Vec<String>,
    label: String,
}

struct Candidate {
    leaves: BTreeSet<usize>,
    roles: Vec<String>,
    weight: usize,
    first: usize,
}

fn laminar(a: &BTreeSet<usize>, b: &BTreeSet<usize>) -> bool {
    a.is_disjoint(b) || a.is_subset(b) || b.is_subset(a)
}

/// Build the proposal. `drop` removes that many of the lowest-priority
/// candidate masters (used to flatten a hierarchy that is too deep).
pub fn plan(project: &Project, max_height: usize, drop: usize) -> Result<Plan> {
    if project.doors.is_empty() {
        return Err(Error::invalid("draw at least one door before proposing tiers"));
    }
    let mut notes = Vec::new();

    // 1. Change-key groups.
    let mut leaves: Vec<Leaf> = Vec::new();
    let mut leaf_of: HashMap<&str, usize> = HashMap::new();
    let mut alike: HashMap<String, usize> = HashMap::new();
    for d in &project.doors {
        let room_name = d.room_id.as_deref().and_then(|r| project.room(r)).map(|r| r.name.clone()).unwrap_or_default();
        let tag = d.keyed_alike.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let idx = match tag {
            Some(tag) => *alike.entry(tag.to_string()).or_insert_with(|| {
                leaves.push(Leaf { doors: Vec::new(), label: format!("Keyed alike · {tag}") });
                leaves.len() - 1
            }),
            None => {
                let label = if room_name.is_empty() || d.label().contains(&room_name) {
                    d.label()
                } else {
                    format!("{} · {}", d.label(), room_name)
                };
                leaves.push(Leaf { doors: Vec::new(), label });
                leaves.len() - 1
            }
        };
        leaves[idx].doors.push(d.id.clone());
        leaf_of.insert(d.id.as_str(), idx);
    }
    let all: BTreeSet<usize> = (0..leaves.len()).collect();

    // 2. Role needs as leaf sets.
    let heads = project.role_headcount();
    let mut role_sets: Vec<(String, BTreeSet<usize>)> = Vec::new();
    for role in &project.roles {
        let doors = project.role_doors(role);
        if doors.is_empty() {
            continue;
        }
        let set: BTreeSet<usize> = doors.iter().filter_map(|d| leaf_of.get(d.as_str()).copied()).collect();
        let covered: usize = set.iter().map(|l| leaves[*l].doors.len()).sum();
        if covered > doors.len() {
            notes.push(format!(
                "{} also gets {} keyed-alike door(s) it did not ask for.",
                role.name,
                covered - doors.len()
            ));
        }
        role_sets.push((role.id.clone(), set));
    }

    // 3. Candidate masters, merged by identical sets.
    let mut cands: Vec<Candidate> = Vec::new();
    for (order, (rid, set)) in role_sets.iter().enumerate() {
        if set.len() <= 1 || *set == all {
            continue;
        }
        let w = heads.get(rid).copied().unwrap_or(0) + 1;
        if let Some(c) = cands.iter_mut().find(|c| &c.leaves == set) {
            c.roles.push(rid.clone());
            c.weight += w;
        } else {
            cands.push(Candidate { leaves: set.clone(), roles: vec![rid.clone()], weight: w, first: order });
        }
    }
    cands.sort_by(|a, b| b.weight.cmp(&a.weight).then(b.leaves.len().cmp(&a.leaves.len())).then(a.first.cmp(&b.first)));
    let mut accepted: Vec<Candidate> = Vec::new();
    for c in cands {
        if accepted.iter().all(|a| laminar(&a.leaves, &c.leaves)) {
            accepted.push(c);
        }
    }
    // Flatten on request: drop the lowest-priority masters first.
    let keep = accepted.len().saturating_sub(drop);
    accepted.truncate(keep);

    // 4. Tree: root, accepted masters (largest first), leaves.
    accepted.sort_by(|a, b| b.leaves.len().cmp(&a.leaves.len()).then(a.first.cmp(&b.first)));
    let mut nodes: Vec<PlanNode> = vec![PlanNode {
        parent: None,
        leaves: all.clone(),
        roles: role_sets.iter().filter(|(_, s)| *s == all).map(|(r, _)| r.clone()).collect(),
        label: "All doors".into(),
        reserved: false,
        depth: 0,
        doors: Vec::new(),
    }];
    let role_name = |id: &str| project.roles.iter().find(|r| r.id == id).map(|r| r.name.clone()).unwrap_or_default();
    for c in &accepted {
        // Smallest existing node that contains this set (nodes are largest-first).
        let parent = (0..nodes.len()).rev().find(|&i| c.leaves.is_subset(&nodes[i].leaves)).unwrap_or(0);
        let label = c.roles.iter().map(|r| role_name(r)).collect::<Vec<_>>().join(" · ");
        nodes.push(PlanNode {
            parent: Some(parent),
            leaves: c.leaves.clone(),
            roles: c.roles.clone(),
            label,
            reserved: false,
            depth: nodes[parent].depth + 1,
            doors: Vec::new(),
        });
    }
    let masters = nodes.len();
    let mut leaf_parent = vec![0usize; leaves.len()];
    for (l, lp) in leaf_parent.iter_mut().enumerate() {
        *lp = (0..masters).rev().find(|&i| nodes[i].leaves.contains(&l)).unwrap_or(0);
    }
    let height = leaf_parent.iter().map(|&p| nodes[p].depth + 1).max().unwrap_or(1);
    if height > max_height {
        return Err(Error::Capacity(format!("hierarchy needs {height} levels, at most {max_height} allowed")));
    }

    // 5. Pad: leaves of a shallow master hang below a chain of reserved masters.
    let mut leaf_home: Vec<usize> = leaf_parent.clone();
    for m in 0..masters {
        let depth = nodes[m].depth;
        if depth + 1 >= height {
            continue;
        }
        let mine: Vec<usize> = (0..leaves.len()).filter(|&l| leaf_parent[l] == m).collect();
        if mine.is_empty() {
            continue;
        }
        let mut parent = m;
        for d in depth + 1..height {
            let label = if m == 0 { "General doors".to_string() } else { format!("{} · doors", nodes[m].label) };
            nodes.push(PlanNode {
                parent: Some(parent),
                leaves: mine.iter().copied().collect(),
                roles: Vec::new(),
                label,
                reserved: true,
                depth: d,
                doors: Vec::new(),
            });
            parent = nodes.len() - 1;
        }
        for l in mine {
            leaf_home[l] = parent;
        }
    }
    let mut leaf_node = vec![0usize; leaves.len()];
    for (l, leaf) in leaves.iter().enumerate() {
        let parent = leaf_home[l];
        nodes.push(PlanNode {
            parent: Some(parent),
            leaves: BTreeSet::from([l]),
            roles: Vec::new(),
            label: leaf.label.clone(),
            reserved: false,
            depth: height,
            doors: leaf.doors.clone(),
        });
        leaf_node[l] = nodes.len() - 1;
    }

    // 6. Keys per role: fewest whole branches inside the role's set.
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&i| (nodes[i].depth, i));
    let mut role_nodes = Vec::new();
    let mut split_roles = Vec::new();
    for (rid, set) in &role_sets {
        let mut chosen: Vec<usize> = Vec::new();
        let mut covered: BTreeSet<usize> = BTreeSet::new();
        for &i in &order {
            let n = &nodes[i];
            if n.reserved && n.leaves.len() > 1 {
                continue; // prefer issuing the real master above it
            }
            if n.leaves.is_subset(set) && n.leaves.is_disjoint(&covered) {
                covered.extend(n.leaves.iter().copied());
                chosen.push(i);
            }
        }
        // A reserved chain might be the only exact fit; fall back to leaves.
        for l in set.difference(&covered.clone()) {
            chosen.push(leaf_node[*l]);
        }
        if chosen.len() == 1 && nodes[chosen[0]].leaves.len() == 1 {
            // A single change key: record the role on it for labelling.
            nodes[chosen[0]].roles.push(rid.clone());
        }
        if chosen.len() > 1 {
            split_roles.push(SplitRole { role_id: rid.clone(), keys: chosen.len() });
            notes.push(format!(
                "{} overlaps another role's area, so it carries {} keys instead of one.",
                role_name(rid),
                chosen.len()
            ));
        }
        role_nodes.push((rid.clone(), chosen));
    }
    if drop > 0 {
        notes.push(format!("Flattened {drop} master tier(s) to fit the lock's combinations."));
    }

    Ok(Plan { nodes, height, role_nodes, split_roles, notes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Door, Person, Role};

    fn door(id: &str) -> Door {
        Door {
            id: id.into(),
            floor_id: "f".into(),
            room_id: None,
            number: id.into(),
            name: String::new(),
            x: 0.0,
            y: 0.0,
            orientation: Default::default(),
            exterior: false,
            keyed_alike: None,
            hardware: Default::default(),
            critical: false,
        }
    }

    fn role(id: &str, doors: &[&str]) -> Role {
        Role {
            id: id.into(),
            name: id.into(),
            color: String::new(),
            emergency: false,
            rooms: vec![],
            doors: doors.iter().map(|d| d.to_string()).collect(),
            notes: String::new(),
        }
    }

    fn project(doors: &[&str], roles: Vec<Role>) -> Project {
        let mut p = Project::new("t", "o", "now");
        p.doors = doors.iter().map(|d| door(d)).collect();
        p.roles = roles;
        p
    }

    #[test]
    fn nested_roles_make_tiers() {
        let p = project(
            &["a1", "a2", "b1", "b2", "m"],
            vec![role("wingA", &["a1", "a2"]), role("wingB", &["b1", "b2"]), role("teach", &["a1", "a2", "b1", "b2"])],
        );
        let plan = plan(&p, 4, 0).unwrap();
        assert_eq!(plan.height, 3);
        assert!(plan.split_roles.is_empty());
        for (_, nodes) in &plan.role_nodes {
            assert_eq!(nodes.len(), 1);
        }
        // every change key on the bottom level
        let ch = plan.children();
        for (i, n) in plan.nodes.iter().enumerate() {
            if ch[i].is_empty() {
                assert_eq!(n.depth, plan.height, "{}", n.label);
            }
        }
    }

    #[test]
    fn overlapping_roles_split() {
        let mut p = project(&["a", "b", "c", "d"], vec![role("x", &["a", "b", "c"]), role("y", &["b", "c", "d"])]);
        p.people.push(Person {
            id: "p".into(),
            name: "P".into(),
            title: String::new(),
            role_ids: vec!["x".into()],
            email: String::new(),
            phone: String::new(),
            active: true,
        });
        let plan = plan(&p, 4, 0).unwrap();
        assert_eq!(plan.split_roles.len(), 1);
        assert_eq!(plan.split_roles[0].role_id, "y");
        let y = plan.role_nodes.iter().find(|(r, _)| r == "y").unwrap();
        let covered: BTreeSet<usize> = y.1.iter().flat_map(|i| plan.nodes[*i].leaves.iter().copied()).collect();
        assert_eq!(covered.len(), 3);
    }

    #[test]
    fn keyed_alike_groups_share_a_leaf() {
        let mut p = project(&["r1", "r2", "r3"], vec![]);
        p.doors[0].keyed_alike = Some("REST".into());
        p.doors[1].keyed_alike = Some("REST".into());
        let plan = plan(&p, 4, 0).unwrap();
        let leaves: Vec<_> = plan.nodes.iter().filter(|n| !n.doors.is_empty()).collect();
        assert_eq!(leaves.len(), 2);
        assert!(leaves.iter().any(|n| n.doors.len() == 2));
    }

    #[test]
    fn depth_limit_and_flatten() {
        let p = project(
            &["a", "b", "c", "d", "e"],
            vec![role("r1", &["a", "b", "c", "d"]), role("r2", &["a", "b", "c"]), role("r3", &["a", "b"])],
        );
        assert!(plan(&p, 2, 0).is_err());
        let flat = plan(&p, 2, 2).unwrap();
        assert!(flat.height <= 2);
    }
}
