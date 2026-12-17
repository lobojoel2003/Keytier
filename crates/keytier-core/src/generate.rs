//! Bitting generation by total position progression (TPP).
//!
//! A random top master key (TMK) is drawn first. Each hierarchy level is
//! given its own block of chambers; a key at that level replaces the TMK
//! depths in its block with progression depths of the same parity (two-step
//! by default), so every master pin is at least two increments thick and no
//! key in the system can operate a branch it does not belong to. Every key —
//! masters included — must pass the profile's depth range and MACS; a
//! backtracking search guarantees each master leaves room for its children.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::bitting::Bitting;
use crate::model::{Cylinder, GenParams, KeyNode, KeySystem, Level, Project, RoleKeys};
use crate::planner::{self, Plan};
use crate::profile::{self, Profile};
use crate::rng::{SeededRng, new_id, os_seed};
use crate::{Error, Result};

/// A generated system plus the reasoning behind it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub system: KeySystem,
    pub notes: Vec<String>,
    pub split_roles: Vec<planner::SplitRole>,
}

/// Name of a tier by its distance above the change keys.
pub fn tier_name(distance: usize) -> &'static str {
    match distance {
        0 => "Change keys",
        1 => "Masters (MK)",
        2 => "Grand masters (GMK)",
        3 => "Great grand masters (GGMK)",
        _ => "Great great grand masters (GGGMK)",
    }
}

/// Symbol of the top master for a hierarchy of `height` levels.
pub fn top_symbol(height: usize) -> &'static str {
    match height {
        0 | 1 => "MK",
        2 => "GMK",
        3 => "GGMK",
        _ => "GGGMK",
    }
}

fn letter(i: usize) -> String {
    if i < 26 { ((b'A' + i as u8) as char).to_string() } else { format!("({})", i + 1) }
}

/// Depths a chamber may progress to from the TMK depth `t`.
pub fn progression(profile: &Profile, t: u8) -> Vec<u8> {
    (profile.min_depth..=profile.max_depth)
        .filter(|&d| d != t && d.abs_diff(t) % profile.step == 0 && d.abs_diff(t) >= profile.min_master_pin)
        .collect()
}

fn macs_ok(b: &[u8], macs: u8) -> bool {
    b.windows(2).all(|w| w[0].abs_diff(w[1]) <= macs) && !(b.len() > 1 && b.windows(2).all(|w| w[0] == w[1]))
}

/// Draw a TMK: per chamber pick a depth whose parity class leaves the most
/// progression options, then require the TMK itself to be cuttable.
pub fn choose_tmk(profile: &Profile, pins: usize, rng: &mut SeededRng) -> Result<Vec<u8>> {
    let candidates: Vec<u8> = (profile.min_depth..=profile.max_depth).collect();
    let best = candidates.iter().map(|&d| progression(profile, d).len()).max().unwrap_or(0);
    if best == 0 {
        return Err(Error::Capacity(format!(
            "profile {} leaves no progression depths with step {} and minimum master pin {}",
            profile.name, profile.step, profile.min_master_pin
        )));
    }
    let good: Vec<u8> = candidates.into_iter().filter(|&d| progression(profile, d).len() == best).collect();
    for _ in 0..10_000 {
        let t: Vec<u8> = (0..pins).map(|_| good[rng.below(good.len() as u64) as usize]).collect();
        if macs_ok(&t, profile.macs) {
            return Ok(t);
        }
    }
    Err(Error::Capacity("could not draw a top master key that satisfies MACS".into()))
}

fn cartesian(lists: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![Vec::new()];
    for l in lists {
        let mut next = Vec::with_capacity(out.len() * l.len());
        for prefix in &out {
            for &v in l {
                let mut p = prefix.clone();
                p.push(v);
                next.push(p);
            }
        }
        out = next;
    }
    out
}

fn with_block(base: &[u8], block: &[usize], combo: &[u8]) -> Vec<u8> {
    let mut b = base.to_vec();
    for (p, v) in block.iter().zip(combo) {
        b[*p] = *v;
    }
    b
}

struct Allocation {
    blocks: Vec<Vec<usize>>,
    capacity: Vec<u32>,
    headroom_ok: bool,
}

fn allocate(plan: &Plan, profile: &Profile, tmk: &[u8], prog: &[Vec<u8>], headroom: f64) -> Option<Allocation> {
    let n = tmk.len();
    let h = plan.height;
    if h == 0 || h > n {
        return None;
    }
    let fan: Vec<usize> = (1..=h).map(|k| plan.fan_out(k)).collect();
    // capacity of block [start, start+len) with TMK elsewhere
    let mut cap = HashMap::new();
    for start in 0..n {
        for len in 1..=n - start {
            let block: Vec<usize> = (start..start + len).collect();
            let lists: Vec<Vec<u8>> = block.iter().map(|&p| prog[p].clone()).collect();
            let c = cartesian(&lists)
                .into_iter()
                .filter(|combo| macs_ok(&with_block(tmk, &block, combo), profile.macs))
                .count();
            cap.insert((start, len), c);
        }
    }
    let mut best: Option<(usize, f64, Vec<usize>, bool)> = None;
    let mut sizes = vec![1usize; h];
    loop {
        let total: usize = sizes.iter().sum();
        if total <= n {
            let mut start = 0;
            let mut caps = Vec::with_capacity(h);
            for &s in &sizes {
                caps.push(cap[&(start, s)]);
                start += s;
            }
            for strict in [true, false] {
                let need: Vec<f64> = fan
                    .iter()
                    .map(|&f| if strict { (f as f64 * (1.0 + headroom)).ceil().max(f as f64) } else { f as f64 })
                    .collect();
                if caps.iter().zip(&need).all(|(c, nd)| *c as f64 >= *nd) {
                    let ratio = caps.iter().zip(&need).map(|(c, nd)| *c as f64 / nd.max(1.0)).fold(f64::MAX, f64::min);
                    let better = match &best {
                        None => true,
                        Some((bt, br, _, bs)) => {
                            (strict && !bs) || (strict == *bs && (total < *bt || (total == *bt && ratio > *br)))
                        }
                    };
                    if better {
                        best = Some((total, ratio, sizes.clone(), strict));
                    }
                    break;
                }
            }
        }
        // next composition (odometer over 1..=n)
        let mut i = h;
        loop {
            if i == 0 {
                let (_, _, sizes, strict) = best?;
                let mut start = 0;
                let mut blocks = Vec::new();
                let mut capacity = Vec::new();
                for s in sizes {
                    blocks.push((start..start + s).collect());
                    capacity.push(cap[&(start, s)] as u32);
                    start += s;
                }
                return Some(Allocation { blocks, capacity, headroom_ok: strict });
            }
            i -= 1;
            if sizes[i] < n {
                sizes[i] += 1;
                for s in sizes.iter_mut().skip(i + 1) {
                    *s = 1;
                }
                break;
            }
            sizes[i] = 1;
        }
    }
}

struct Search<'a> {
    children: &'a [Vec<usize>],
    depth: Vec<usize>,
    blocks: &'a [Vec<usize>],
    combos: Vec<Vec<Vec<u8>>>,
    macs: u8,
    bits: Vec<Option<Vec<u8>>>,
    budget: usize,
}

impl Search<'_> {
    fn room_for(&self, b: &[u8], level: usize) -> usize {
        if level > self.blocks.len() {
            return 0;
        }
        let block = &self.blocks[level - 1];
        self.combos[level - 1].iter().filter(|c| macs_ok(&with_block(b, block, c), self.macs)).count()
    }

    fn assign(&mut self, node: usize) -> bool {
        let kids = self.children[node].clone();
        if kids.is_empty() {
            return true;
        }
        let mut used = Vec::new();
        self.assign_kids(node, &kids, 0, &mut used)
    }

    fn assign_kids(&mut self, node: usize, kids: &[usize], k: usize, used: &mut Vec<usize>) -> bool {
        if k == kids.len() {
            return true;
        }
        let level = self.depth[node] + 1;
        let block = self.blocks[level - 1].clone();
        let base = self.bits[node].clone().expect("parent assigned");
        let kid = kids[k];
        for ci in 0..self.combos[level - 1].len() {
            if self.budget == 0 {
                return false;
            }
            self.budget -= 1;
            if used.contains(&ci) {
                continue;
            }
            let b = with_block(&base, &block, &self.combos[level - 1][ci]);
            if !macs_ok(&b, self.macs) {
                continue;
            }
            let grandkids = self.children[kid].len();
            if grandkids > 0 && self.room_for(&b, level + 1) < grandkids {
                continue;
            }
            self.bits[kid] = Some(b);
            used.push(ci);
            if self.assign(kid) && self.assign_kids(node, kids, k + 1, used) {
                return true;
            }
            used.pop();
            self.bits[kid] = None;
        }
        false
    }
}

/// Propose a complete key system for the project.
pub fn propose(project: &Project, params: &GenParams, custom: Option<Profile>, now: &str) -> Result<Proposal> {
    let profile = match custom {
        Some(p) => p,
        None => profile::builtin(&params.profile_id)
            .ok_or_else(|| Error::not_found(format!("profile {}", params.profile_id)))?,
    };
    profile.validate()?;
    if params.pins < profile.min_pins || params.pins > profile.max_pins {
        return Err(Error::invalid(format!(
            "{} supports {}–{} chambers, not {}",
            profile.name, profile.min_pins, profile.max_pins, params.pins
        )));
    }
    if !(0.0..=4.0).contains(&params.headroom) {
        return Err(Error::invalid("headroom must be between 0 and 4 (0 %–400 %)"));
    }
    let pins = params.pins as usize;
    let max_levels = (params.max_levels.clamp(1, 4) as usize).min(pins);
    let seed = if params.seed == 0 { os_seed()? } else { params.seed };
    let mut rng = SeededRng::new(seed);
    let tmk = choose_tmk(&profile, pins, &mut rng)?;
    let prog: Vec<Vec<u8>> = tmk.iter().map(|&t| progression(&profile, t)).collect();

    let mut last_err = None;
    for drop in 0..64 {
        let plan = match planner::plan(project, max_levels, drop) {
            Ok(p) => p,
            Err(e @ Error::Capacity(_)) => {
                last_err = Some(e);
                continue;
            }
            Err(e) => return Err(e),
        };
        let Some(alloc) = allocate(&plan, &profile, &tmk, &prog, params.headroom) else {
            last_err = Some(Error::Capacity(format!(
                "{} level(s) with up to {} keys per master do not fit {} chambers of {}",
                plan.height,
                (1..=plan.height).map(|k| plan.fan_out(k)).max().unwrap_or(0),
                pins,
                profile.name
            )));
            if plan.nodes.iter().all(|n| n.reserved || n.parent.is_none() || n.depth == plan.height) {
                break; // nothing left to flatten
            }
            continue;
        };
        return build(project, params, profile, seed, tmk, plan, alloc, &mut rng, now);
    }
    Err(last_err.unwrap_or_else(|| Error::Capacity("hierarchy does not fit".into())))
}

#[allow(clippy::too_many_arguments)]
fn build(
    project: &Project,
    params: &GenParams,
    profile: Profile,
    seed: u64,
    tmk: Vec<u8>,
    plan: Plan,
    alloc: Allocation,
    rng: &mut SeededRng,
    now: &str,
) -> Result<Proposal> {
    let children = plan.children();
    let mut combos = Vec::new();
    for block in &alloc.blocks {
        let lists: Vec<Vec<u8>> = block.iter().map(|&p| progression(&profile, tmk[p])).collect();
        let mut c = cartesian(&lists);
        rng.shuffle(&mut c);
        combos.push(c);
    }
    let mut search = Search {
        children: &children,
        depth: plan.nodes.iter().map(|n| n.depth).collect(),
        blocks: &alloc.blocks,
        combos,
        macs: profile.macs,
        bits: vec![None; plan.nodes.len()],
        budget: 2_000_000,
    };
    search.bits[0] = Some(tmk.clone());
    if !search.assign(0) {
        return Err(Error::Capacity(
            "no bitting assignment satisfies MACS for every key; try more chambers, more headroom off, or a profile with a larger MACS".into(),
        ));
    }

    // Symbols, ids and names.
    let height = plan.height;
    let mut symbols = vec![String::new(); plan.nodes.len()];
    symbols[0] = top_symbol(height).to_string();
    let mut queue = vec![0usize];
    while let Some(n) = queue.pop() {
        for (i, &c) in children[n].iter().enumerate() {
            let prefix = if n == 0 { String::new() } else { symbols[n].clone() };
            symbols[c] = if plan.nodes[c].depth == height {
                format!("{prefix}{}", i + 1)
            } else {
                format!("{prefix}{}", letter(i))
            };
            queue.push(c);
        }
    }
    let ids: Vec<String> = (0..plan.nodes.len()).map(|_| new_id("k")).collect::<Result<_>>()?;
    let role_name: HashMap<&str, &str> = project.roles.iter().map(|r| (r.id.as_str(), r.name.as_str())).collect();
    // Depth-first order, so lists and charts read as a tree.
    let mut dfs = Vec::with_capacity(plan.nodes.len());
    let mut stack = vec![0usize];
    while let Some(n) = stack.pop() {
        dfs.push(n);
        stack.extend(children[n].iter().rev());
    }
    let nodes: Vec<KeyNode> = dfs
        .iter()
        .map(|&i| (i, &plan.nodes[i]))
        .map(|(i, n)| {
            let name = if i == 0 {
                let roles: Vec<&str> = n.roles.iter().filter_map(|r| role_name.get(r.as_str()).copied()).collect();
                if roles.is_empty() {
                    "Top master · all doors".to_string()
                } else {
                    format!("Top master · {}", roles.join(" · "))
                }
            } else {
                n.label.clone()
            };
            KeyNode {
                id: ids[i].clone(),
                symbol: symbols[i].clone(),
                name,
                parent: n.parent.map(|p| ids[p].clone()),
                level: n.depth as u8,
                bitting: Bitting(search.bits[i].clone().expect("assigned")),
                reserved: n.reserved,
            }
        })
        .collect();
    let cylinders: Vec<Cylinder> = plan
        .nodes
        .iter()
        .enumerate()
        .flat_map(|(i, n)| n.doors.iter().map(move |d| (d.clone(), i)))
        .map(|(door_id, i)| Cylinder { door_id, node_id: ids[i].clone(), extra: Vec::new(), rekeyed_at: None })
        .collect();
    let levels: Vec<Level> = alloc
        .blocks
        .iter()
        .enumerate()
        .map(|(k, block)| Level {
            name: tier_name(height - (k + 1)).to_string(),
            positions: block.iter().map(|&p| p as u8).collect(),
            capacity: alloc.capacity[k],
            used: plan.fan_out(k + 1) as u32,
        })
        .collect();
    let role_keys = plan
        .role_nodes
        .iter()
        .map(|(r, ns)| RoleKeys { role_id: r.clone(), node_ids: ns.iter().map(|&i| ids[i].clone()).collect() })
        .collect();

    let mut notes = plan.notes.clone();
    let constant = tmk.len() - alloc.blocks.iter().map(Vec::len).sum::<usize>();
    if constant > 0 {
        notes.push(format!(
            "{constant} chamber(s) stay at the top master depth for every key: no master pins there, which keeps those chambers as secure as a non-master-keyed lock."
        ));
    }
    if !alloc.headroom_ok {
        notes.push("The system fits, but without the requested growth headroom. Consider more chambers.".into());
    }
    let mut params = params.clone();
    params.seed = seed;
    params.profile_id = profile.id.clone();
    let system =
        KeySystem { profile, params, levels, nodes, cylinders, role_keys, revision: 1, generated_at: now.to_string() };
    Ok(Proposal { system, notes, split_roles: plan.split_roles })
}

/// Add a key under `parent_id` using the next free progression slot.
pub fn add_child(sys: &mut KeySystem, parent_id: &str, name: &str) -> Result<String> {
    let parent = sys.node(parent_id).ok_or_else(|| Error::not_found(format!("key {parent_id}")))?.clone();
    let level = parent.level as usize + 1;
    if level > sys.levels.len() {
        return Err(Error::invalid(format!("{} is a change key; keys can only be added under masters", parent.symbol)));
    }
    let block: Vec<usize> = sys.levels[level - 1].positions.iter().map(|&p| p as usize).collect();
    let tmk = sys.nodes[0].bitting.0.clone();
    let lists: Vec<Vec<u8>> = block.iter().map(|&p| progression(&sys.profile, tmk[p])).collect();
    let taken: Vec<Vec<u8>> = sys
        .nodes
        .iter()
        .filter(|n| n.parent.as_deref() == Some(parent_id))
        .map(|n| block.iter().map(|&p| n.bitting.at(p)).collect())
        .collect();
    let sibling_count = taken.len();
    let combo = cartesian(&lists)
        .into_iter()
        .filter(|c| !taken.contains(c))
        .find(|c| macs_ok(&with_block(&parent.bitting.0, &block, c), sys.profile.macs))
        .ok_or_else(|| Error::Capacity(format!("no free slots left under {}", parent.symbol)))?;
    let change = level == sys.levels.len();
    let prefix = if parent.parent.is_none() { String::new() } else { parent.symbol.clone() };
    let mut i = sibling_count;
    let symbol = loop {
        let s = if change { format!("{prefix}{}", i + 1) } else { format!("{prefix}{}", letter(i)) };
        if !sys.nodes.iter().any(|n| n.symbol == s) {
            break s;
        }
        i += 1;
    };
    let id = new_id("k")?;
    sys.nodes.push(KeyNode {
        id: id.clone(),
        symbol,
        name: name.to_string(),
        parent: Some(parent_id.to_string()),
        level: level as u8,
        bitting: Bitting(with_block(&parent.bitting.0, &block, &combo)),
        reserved: false,
    });
    if let Some(l) = sys.levels.get_mut(level - 1) {
        l.used = l.used.max(sibling_count as u32 + 1);
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check;
    use crate::sample;

    #[test]
    fn progression_is_two_step() {
        let p = profile::builtin("schlage-classic").unwrap();
        assert_eq!(progression(&p, 4), vec![0, 2, 6, 8]);
        assert_eq!(progression(&p, 9), vec![1, 3, 5, 7]);
        let k = profile::builtin("kwikset-kw1").unwrap();
        assert_eq!(progression(&k, 3), vec![1, 5, 7]);
    }

    #[test]
    fn tmk_is_cuttable() {
        for id in ["schlage-classic", "kwikset-kw1", "best-a2", "yale-6pin", "arrow-ar4"] {
            let p = profile::builtin(id).unwrap();
            let mut rng = SeededRng::new(9);
            for _ in 0..50 {
                let t = choose_tmk(&p, p.pins as usize, &mut rng).unwrap();
                assert!(p.bitting_violations(&Bitting(t), p.pins as usize).is_empty());
            }
        }
    }

    #[test]
    fn sample_generates_clean_systems_for_many_seeds() {
        let project = sample::building("2026-01-01T00:00:00Z");
        for seed in 1..=40u64 {
            let params = GenParams { seed, ..GenParams::default() };
            let prop = propose(&project, &params, None, "2026-01-01T00:00:00Z").unwrap();
            let mut p = project.clone();
            p.system = Some(prop.system);
            let report = check::check(&p, "2026-01-01T00:00:00Z");
            let errors: Vec<_> = report.issues.iter().filter(|i| i.severity == check::Severity::Error).collect();
            assert!(errors.is_empty(), "seed {seed}: {errors:#?}");
            assert_eq!(report.stats.unintended, 0);
        }
    }

    #[test]
    fn same_seed_same_bittings() {
        let project = sample::building("2026-01-01T00:00:00Z");
        let params = GenParams { seed: 77, ..GenParams::default() };
        let a = propose(&project, &params, None, "t").unwrap().system;
        let b = propose(&project, &params, None, "t").unwrap().system;
        let ab: Vec<_> = a.nodes.iter().map(|n| (n.symbol.clone(), n.bitting.clone())).collect();
        let bb: Vec<_> = b.nodes.iter().map(|n| (n.symbol.clone(), n.bitting.clone())).collect();
        assert_eq!(ab, bb);
    }

    #[test]
    fn every_door_gets_a_cylinder_and_symbols_are_unique() {
        let project = sample::building("t");
        let sys = propose(&project, &GenParams { seed: 5, ..Default::default() }, None, "t").unwrap().system;
        assert_eq!(sys.cylinders.len(), project.doors.len());
        let mut syms: Vec<_> = sys.nodes.iter().map(|n| n.symbol.clone()).collect();
        syms.sort();
        let len = syms.len();
        syms.dedup();
        assert_eq!(len, syms.len());
    }

    #[test]
    fn other_profiles_fit_the_sample() {
        let project = sample::building("t");
        for (id, pins) in [("best-a2", 7u8), ("yale-6pin", 6), ("arrow-ar4", 6), ("kwikset-kw1", 6)] {
            let params = GenParams { seed: 3, pins, profile_id: id.into(), ..Default::default() };
            let prop = propose(&project, &params, None, "t").unwrap_or_else(|e| panic!("{id}: {e}"));
            let mut p = project.clone();
            p.system = Some(prop.system);
            let r = check::check(&p, "t");
            assert!(r.issues.iter().all(|i| i.severity != check::Severity::Error), "{id}: {:#?}", r.issues);
        }
    }

    #[test]
    fn add_child_finds_free_slot() {
        let project = sample::building("t");
        let mut sys = propose(&project, &GenParams { seed: 11, ..Default::default() }, None, "t").unwrap().system;
        let master = sys.nodes.iter().find(|n| n.level as usize == sys.levels.len() - 1).unwrap().id.clone();
        let id = add_child(&mut sys, &master, "New room").unwrap();
        let mut p = project.clone();
        let door = p.doors[0].id.clone();
        sys.cylinders.iter_mut().find(|c| c.door_id == door).unwrap().node_id = id;
        p.system = Some(sys);
        let r = check::check(&p, "t");
        assert_eq!(r.stats.unintended, 0);
    }
}
