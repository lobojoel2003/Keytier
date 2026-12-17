//! Lost-key exposure and the smallest rekey that closes the gap.
//!
//! Exposure is computed from the bitting physically cut into the missing
//! copy, against the real pinning of every cylinder — so incidental and
//! cross-keyed access shows up too. Rekey candidates follow the structure of
//! total position progression:
//!
//! * **Move the branch** — give the lost key (and everything below it) a new
//!   progression depth in one chamber of its own tier. Only the cylinders
//!   under it are re-pinned, in that one chamber.
//! * **Change the master depth** — give the top master a new depth in one
//!   chamber of the tier just below the lost key. Every cylinder is re-pinned
//!   in one chamber, but only the keys above that tier are recut. For a lost
//!   top master this is the classic one-chamber rekey.
//!
//! Every candidate is simulated and kept only if the lost bitting opens
//! nothing afterwards and every remaining key still opens exactly what it did.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::audit;
use crate::bitting::Bitting;
use crate::check::copy_stamp;
use crate::generate::progression;
use crate::model::{CopyStatus, KeySystem, Project};
use crate::shear::{operates, shear_masks, shear_sets};
use crate::{Error, Result};

/// What a missing key opens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Exposure {
    pub copy_id: String,
    pub stamp: String,
    pub status: CopyStatus,
    pub holder: String,
    /// Every door the cut bitting turns.
    pub doors: Vec<String>,
    /// Doors opened only through cross-keying or incidental shear points.
    pub unintended: Vec<String>,
    /// Floors touched.
    pub floors: Vec<String>,
}

/// Doors whose cylinders a bitting turns.
pub fn doors_for_bitting(sys: &KeySystem, b: &Bitting) -> Vec<String> {
    sys.cylinders.iter().filter(|c| operates(&shear_masks(sys, c), b)).map(|c| c.door_id.clone()).collect()
}

/// Exposure of one copy.
pub fn exposure(p: &Project, copy_id: &str) -> Result<Exposure> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let c = p.copy(copy_id).ok_or_else(|| Error::not_found(format!("key copy {copy_id}")))?;
    let doors = doors_for_bitting(sys, &c.bitting);
    let intended: BTreeSet<String> = sys
        .cylinders
        .iter()
        .filter(|cyl| sys.intended(cyl).contains(&c.node_id))
        .map(|cyl| cyl.door_id.clone())
        .collect();
    let unintended = doors.iter().filter(|d| !intended.contains(*d)).cloned().collect();
    let floors: BTreeSet<String> = doors.iter().filter_map(|d| p.door(d)).map(|d| d.floor_id.clone()).collect();
    Ok(Exposure {
        copy_id: c.id.clone(),
        stamp: copy_stamp(p, c),
        status: c.status,
        holder: c.holder_id.as_deref().and_then(|h| p.person(h)).map(|x| x.name.clone()).unwrap_or_default(),
        doors,
        unintended,
        floors: floors.into_iter().collect(),
    })
}

/// One chamber change in one cylinder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChamberChange {
    pub door_id: String,
    /// 1-based chamber.
    pub chamber: u8,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

/// A key whose bitting changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyChange {
    pub node_id: String,
    pub symbol: String,
    pub before: Bitting,
    pub after: Bitting,
}

/// A verified rekey option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RekeyPlan {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub cylinders: Vec<ChamberChange>,
    pub keys: Vec<KeyChange>,
    /// Current copies of changed keys that must be recut (issued or in stock).
    pub copies_to_recut: Vec<String>,
    /// People who must swap keys.
    pub people: Vec<String>,
    pub cost: f64,
    pub currency: String,
}

struct Candidate {
    id: String,
    kind: &'static str,
    title: String,
    changes: BTreeMap<String, Bitting>,
}

fn valid(sys: &KeySystem, b: &[u8]) -> bool {
    sys.profile.bitting_violations(&Bitting(b.to_vec()), sys.params.pins as usize).is_empty()
}

fn candidates(sys: &KeySystem, node_id: &str) -> Vec<Candidate> {
    let mut out = Vec::new();
    let Some(node) = sys.node(node_id) else { return out };
    let tmk = sys.nodes[0].bitting.0.clone();
    let k = node.level as usize;

    // A. Move the branch within its own tier.
    if k >= 1 && k <= sys.levels.len() {
        let block: Vec<usize> = sys.levels[k - 1].positions.iter().map(|&p| p as usize).collect();
        let taken: Vec<Vec<u8>> = sys
            .nodes
            .iter()
            .filter(|n| n.parent == node.parent && n.id != node.id)
            .map(|n| block.iter().map(|&p| n.bitting.at(p)).collect())
            .collect();
        let subtree = sys.subtree(node_id);
        let current: Vec<u8> = block.iter().map(|&p| node.bitting.at(p)).collect();
        // Prefer touching a single chamber; fall back to any free slot.
        let lists: Vec<Vec<u8>> = block.iter().map(|&p| progression(&sys.profile, tmk[p])).collect();
        let mut targets: Vec<Vec<u8>> = Vec::new();
        for (i, l) in lists.iter().enumerate() {
            for &v in l {
                if v != current[i] {
                    let mut c = current.clone();
                    c[i] = v;
                    targets.push(c);
                }
            }
        }
        let mut all: Vec<Vec<u8>> = vec![Vec::new()];
        for l in &lists {
            all = all
                .into_iter()
                .flat_map(|pre| {
                    l.iter().map(move |&v| {
                        let mut x = pre.clone();
                        x.push(v);
                        x
                    })
                })
                .collect();
        }
        targets.extend(all.into_iter().filter(|c| c.iter().zip(&current).filter(|(a, b)| a != b).count() > 1));
        for combo in targets {
            if taken.contains(&combo) {
                continue;
            }
            let mut changes = BTreeMap::new();
            let mut ok = true;
            for id in &subtree {
                let n = sys.node(id).expect("subtree");
                let mut b = n.bitting.0.clone();
                for (q, v) in block.iter().zip(&combo) {
                    b[*q] = *v;
                }
                if !valid(sys, &b) {
                    ok = false;
                    break;
                }
                changes.insert(id.clone(), Bitting(b));
            }
            if ok {
                let chambers: Vec<String> = block
                    .iter()
                    .zip(combo.iter().zip(&current))
                    .filter(|(_, (a, b))| a != b)
                    .map(|(q, _)| (q + 1).to_string())
                    .collect();
                out.push(Candidate {
                    id: format!("branch:{node_id}:{}", combo.iter().map(u8::to_string).collect::<String>()),
                    kind: "branch",
                    title: format!(
                        "Move {} to a new slot (chamber{} {})",
                        node.symbol,
                        if chambers.len() == 1 { "" } else { "s" },
                        chambers.join(", ")
                    ),
                    changes,
                });
                break;
            }
        }
    }

    // B. Change the top master's depth in one chamber of a tier below the
    //    lost key (the nearest tier that has a free depth is cheapest), or
    //    as a last resort in a constant chamber (every key is recut).
    let h = sys.levels.len();
    let mut tiers: Vec<(usize, Vec<usize>)> =
        (k + 1..=h).map(|j| (j, sys.levels[j - 1].positions.iter().map(|&p| p as usize).collect())).collect();
    let progressed: BTreeSet<usize> = sys.levels.iter().flat_map(|l| l.positions.iter().map(|&p| p as usize)).collect();
    tiers.push((h + 1, (0..tmk.len()).filter(|p| !progressed.contains(p)).collect()));
    'tier: for (j, block) in tiers {
        if j > h && !out.is_empty() {
            break; // a branch move already closes the gap far more cheaply
        }
        for &p in &block {
            let used: BTreeSet<u8> =
                sys.nodes.iter().filter(|n| n.level as usize >= j).map(|n| n.bitting.at(p)).collect();
            for t in progression(&sys.profile, tmk[p]) {
                if used.contains(&t) || used.iter().any(|u| u.abs_diff(t) < sys.profile.min_master_pin) {
                    continue;
                }
                let mut changes = BTreeMap::new();
                let mut ok = true;
                for n in sys.nodes.iter().filter(|n| (n.level as usize) < j) {
                    let mut b = n.bitting.0.clone();
                    b[p] = t;
                    if !valid(sys, &b) {
                        ok = false;
                        break;
                    }
                    changes.insert(n.id.clone(), Bitting(b));
                }
                if ok {
                    let title = if j > h {
                        format!("Rekey the whole system in chamber {}", p + 1)
                    } else if j == 1 {
                        format!("Give the top master a new depth in chamber {}", p + 1)
                    } else {
                        format!("Change the master depth in chamber {} (recut every key above tier {})", p + 1, j + 1)
                    };
                    out.push(Candidate { id: format!("top:{j}:{p}:{t}"), kind: "top", title, changes });
                    break 'tier;
                }
            }
        }
    }
    out
}

fn simulate(sys: &KeySystem, changes: &BTreeMap<String, Bitting>) -> KeySystem {
    let mut s = sys.clone();
    for n in &mut s.nodes {
        if let Some(b) = changes.get(&n.id) {
            n.bitting = b.clone();
        }
    }
    s
}

fn access(sys: &KeySystem) -> BTreeMap<String, BTreeSet<String>> {
    let masks: Vec<Vec<u16>> = sys.cylinders.iter().map(|c| shear_masks(sys, c)).collect();
    sys.nodes
        .iter()
        .map(|n| {
            let doors = sys
                .cylinders
                .iter()
                .zip(&masks)
                .filter(|(_, m)| operates(m, &n.bitting))
                .map(|(c, _)| c.door_id.clone())
                .collect();
            (n.id.clone(), doors)
        })
        .collect()
}

/// Verified rekey plans for a missing copy, cheapest first.
pub fn plans(p: &Project, copy_id: &str) -> Result<Vec<RekeyPlan>> {
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let copy = p.copy(copy_id).ok_or_else(|| Error::not_found(format!("key copy {copy_id}")))?;
    let lost = copy.bitting.clone();
    if doors_for_bitting(sys, &lost).is_empty() {
        return Ok(Vec::new());
    }
    let before = access(sys);
    let lost_node = copy.node_id.clone();
    let mut plans = Vec::new();
    for cand in candidates(sys, &copy.node_id) {
        let after_sys = simulate(sys, &cand.changes);
        if !doors_for_bitting(&after_sys, &lost).is_empty() {
            continue;
        }
        let after = access(&after_sys);
        if before.iter().any(|(id, doors)| after.get(id) != Some(doors)) {
            continue; // someone would gain or lose access
        }
        let mut cylinders = Vec::new();
        for cyl in &sys.cylinders {
            let old = shear_sets(sys, cyl);
            let new = shear_sets(&after_sys, cyl);
            for (i, (o, n)) in old.iter().zip(&new).enumerate() {
                if o != n {
                    cylinders.push(ChamberChange {
                        door_id: cyl.door_id.clone(),
                        chamber: i as u8 + 1,
                        before: o.iter().copied().collect(),
                        after: n.iter().copied().collect(),
                    });
                }
            }
        }
        let order = sys.index();
        let mut keys: Vec<KeyChange> = cand
            .changes
            .iter()
            .filter_map(|(id, b)| {
                let n = sys.node(id)?;
                (n.bitting != *b).then(|| KeyChange {
                    node_id: id.clone(),
                    symbol: n.symbol.clone(),
                    before: n.bitting.clone(),
                    after: b.clone(),
                })
            })
            .collect();
        keys.sort_by_key(|k| order.get(k.node_id.as_str()).copied().unwrap_or(usize::MAX));
        let changed: BTreeSet<&str> = keys.iter().map(|k| k.node_id.as_str()).collect();
        let recut: Vec<&crate::model::KeyCopy> = p
            .copies
            .iter()
            .filter(|c| {
                c.id != copy_id
                    && changed.contains(c.node_id.as_str())
                    && matches!(c.status, CopyStatus::Issued | CopyStatus::InStock)
                    && sys.node(&c.node_id).is_some_and(|n| n.bitting == c.bitting)
            })
            .collect();
        let people: BTreeSet<String> = recut.iter().filter_map(|c| c.holder_id.clone()).collect();
        let replacement = usize::from(changed.contains(lost_node.as_str()) && copy.holder_id.is_some());
        let cost = cylinders.len() as f64 * p.settings.cylinder_cost
            + (recut.len() + replacement) as f64 * p.settings.key_cost;
        let cyl_doors: BTreeSet<&str> = cylinders.iter().map(|c| c.door_id.as_str()).collect();
        let summary = format!(
            "Re-pin {} chamber{} in {} cylinder{}, recut {} key{} for {} {}.",
            cylinders.len(),
            if cylinders.len() == 1 { "" } else { "s" },
            cyl_doors.len(),
            if cyl_doors.len() == 1 { "" } else { "s" },
            recut.len() + replacement,
            if recut.len() + replacement == 1 { "" } else { "s" },
            people.len() + replacement,
            if people.len() + replacement == 1 { "person" } else { "people" }
        );
        plans.push(RekeyPlan {
            id: cand.id,
            kind: cand.kind.to_string(),
            title: cand.title,
            summary,
            cylinders,
            keys,
            copies_to_recut: recut.iter().map(|c| c.id.clone()).collect(),
            people: people.into_iter().collect(),
            cost,
            currency: p.settings.currency.clone(),
        });
    }
    plans.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.cylinders.len().cmp(&b.cylinders.len())));
    Ok(plans)
}

/// Apply a plan returned by [`plans`].
pub fn apply(p: &mut Project, copy_id: &str, plan_id: &str, now: &str) -> Result<RekeyPlan> {
    let plan = plans(p, copy_id)?
        .into_iter()
        .find(|x| x.id == plan_id)
        .ok_or_else(|| Error::invalid("that rekey plan no longer applies; refresh the plans"))?;
    let stamp = copy_stamp(p, p.copy(copy_id).expect("checked"));
    let sys = p.system.as_mut().expect("checked");
    for k in &plan.keys {
        if let Some(n) = sys.nodes.iter_mut().find(|n| n.id == k.node_id) {
            n.bitting = k.after.clone();
        }
    }
    let doors: BTreeSet<&str> = plan.cylinders.iter().map(|c| c.door_id.as_str()).collect();
    for c in sys.cylinders.iter_mut().filter(|c| doors.contains(c.door_id.as_str())) {
        c.rekeyed_at = Some(now.to_string());
    }
    sys.revision += 1;
    let detail = format!("{} — {} ({} {:.2})", plan.title, plan.summary, plan.currency, plan.cost);
    audit::append(p, now, "rekey", &stamp, &detail);
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::propose;
    use crate::model::GenParams;
    use crate::{register, sample};

    fn setup(seed: u64) -> Project {
        let mut p = sample::building("t0");
        let prop = propose(&p, &GenParams { seed, ..Default::default() }, None, "t0").unwrap();
        register::adopt(&mut p, prop, "t0").unwrap();
        p
    }

    fn lose(p: &mut Project, node_index: usize) -> String {
        let node = p.system.as_ref().unwrap().nodes[node_index].id.clone();
        let ids = register::cut(p, &node, 2, "t1").unwrap();
        let person = p.people[0].id.clone();
        register::issue(p, &ids[0], &person, "t1", None).unwrap();
        register::issue(p, &ids[1], &p.people[1].id.clone(), "t1", None).unwrap();
        register::mark_missing(p, &ids[0], false, "", "t2").unwrap();
        ids[0].clone()
    }

    #[test]
    fn every_key_level_can_be_closed() {
        for seed in [3u64, 17, 99] {
            let base = setup(seed);
            let n = base.system.as_ref().unwrap().nodes.len();
            let step = if seed == 3 { 1 } else { 3 };
            for idx in (0..n).step_by(step) {
                let mut p = base.clone();
                let copy = lose(&mut p, idx);
                let exp = exposure(&p, &copy).unwrap();
                assert!(!exp.doors.is_empty());
                let ps = plans(&p, &copy).unwrap();
                assert!(!ps.is_empty(), "seed {seed} node {idx}: no plan");
                for w in ps.windows(2) {
                    assert!(w[0].cost <= w[1].cost);
                }
                let first = ps[0].id.clone();
                apply(&mut p, &copy, &first, "t3").unwrap();
                assert!(exposure(&p, &copy).unwrap().doors.is_empty(), "gap closed");
                let r = crate::check::check(&p, "t3");
                assert_eq!(r.stats.unintended, 0);
                assert!(!r.issues.iter().any(|i| i.code == "lost-key-exposure"));
                assert!(crate::audit::verify(&p.audit).ok);
            }
        }
    }

    #[test]
    fn lost_top_master_needs_only_itself_recut() {
        let mut p = setup(5);
        let copy = lose(&mut p, 0);
        let ps = plans(&p, &copy).unwrap();
        let top = ps.iter().find(|x| x.kind == "top").expect("top plan");
        assert_eq!(top.keys.len(), 1);
        let cyl_doors: BTreeSet<&str> = top.cylinders.iter().map(|c| c.door_id.as_str()).collect();
        assert_eq!(cyl_doors.len(), p.doors.len());
        assert!(top.cylinders.iter().all(|c| c.chamber == top.cylinders[0].chamber));
    }

    #[test]
    fn lost_change_key_touches_only_its_doors() {
        let mut p = setup(12);
        let idx = p.system.as_ref().unwrap().nodes.len() - 1;
        let copy = lose(&mut p, idx);
        let exp = exposure(&p, &copy).unwrap();
        let ps = plans(&p, &copy).unwrap();
        let cyl_doors: BTreeSet<&str> = ps[0].cylinders.iter().map(|c| c.door_id.as_str()).collect();
        assert_eq!(cyl_doors.len(), exp.doors.len());
        assert_eq!(ps[0].copies_to_recut.len(), 1, "the other holder's copy");
    }

    #[test]
    fn found_key_has_no_plans_after_rekey() {
        let mut p = setup(4);
        let idx = p.system.as_ref().unwrap().nodes.len() - 2;
        let copy = lose(&mut p, idx);
        let id = plans(&p, &copy).unwrap()[0].id.clone();
        apply(&mut p, &copy, &id, "t3").unwrap();
        assert!(plans(&p, &copy).unwrap().is_empty());
    }
}
