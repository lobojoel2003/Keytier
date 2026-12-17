//! The key register: cutting, issuing, returning, losing and recovering keys,
//! keying doors and adopting a generated system. Every change is audited.

use crate::audit;
use crate::check::copy_stamp;
use crate::generate::{self, Proposal};
use crate::model::{CopyStatus, Cylinder, Issuance, KeyCopy, Project};
use crate::rng::new_id;
use crate::{Error, Result};

fn copy_mut<'a>(p: &'a mut Project, id: &str) -> Result<&'a mut KeyCopy> {
    p.copies.iter_mut().find(|c| c.id == id).ok_or_else(|| Error::not_found(format!("key copy {id}")))
}

fn close_open_issuance(p: &mut Project, copy_id: &str, now: &str) {
    for i in p.issuances.iter_mut().filter(|i| i.copy_id == copy_id && i.returned_at.is_none()) {
        i.returned_at = Some(now.to_string());
    }
}

/// Adopt a proposed system as the project's key system.
pub fn adopt(p: &mut Project, proposal: Proposal, now: &str) -> Result<()> {
    let sys = proposal.system;
    let known: std::collections::BTreeSet<&str> = p.doors.iter().map(|d| d.id.as_str()).collect();
    if sys.cylinders.iter().any(|c| !known.contains(c.door_id.as_str())) {
        return Err(Error::invalid("the proposal refers to doors that no longer exist; propose again"));
    }
    let replaced = p.system.is_some();
    let detail = format!(
        "{} keys, {} cylinders, {} tiers, profile {}, seed {}",
        sys.nodes.len(),
        sys.cylinders.len(),
        sys.levels.len() + 1,
        sys.profile.name,
        sys.params.seed
    );
    p.system = Some(sys);
    audit::append(p, now, if replaced { "system-replaced" } else { "system-adopted" }, "key system", &detail);
    Ok(())
}

/// Cut `count` new copies of a key into stock.
pub fn cut(p: &mut Project, node_id: &str, count: u32, now: &str) -> Result<Vec<String>> {
    if count == 0 || count > 500 {
        return Err(Error::invalid("cut between 1 and 500 copies at a time"));
    }
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system yet"))?;
    let node = sys.node(node_id).ok_or_else(|| Error::not_found(format!("key {node_id}")))?.clone();
    let last = p.copies.iter().filter(|c| c.node_id == node_id).map(|c| c.number).max().unwrap_or(0);
    let mut ids = Vec::new();
    for next in last + 1..=last + count {
        let id = new_id("c")?;
        p.copies.push(KeyCopy {
            id: id.clone(),
            node_id: node_id.to_string(),
            symbol: node.symbol.clone(),
            number: next,
            bitting: node.bitting.clone(),
            status: CopyStatus::InStock,
            holder_id: None,
            created_at: now.to_string(),
            note: String::new(),
        });
        ids.push(id);
    }
    audit::append(
        p,
        now,
        "cut",
        &node.symbol,
        &format!("{count} cop{} cut into stock", if count == 1 { "y" } else { "ies" }),
    );
    Ok(ids)
}

/// Issue a copy to a person. Returns the issuance id.
pub fn issue(p: &mut Project, copy_id: &str, person_id: &str, now: &str, due: Option<String>) -> Result<String> {
    let person = p.person(person_id).ok_or_else(|| Error::not_found(format!("person {person_id}")))?.clone();
    if !person.active {
        return Err(Error::invalid(format!("{} is marked inactive", person.name)));
    }
    let current = {
        let c = p.copy(copy_id).ok_or_else(|| Error::not_found(format!("key copy {copy_id}")))?;
        if c.status != CopyStatus::InStock {
            return Err(Error::invalid(format!("{} is not in stock", copy_stamp(p, c))));
        }
        p.system.as_ref().and_then(|s| s.node(&c.node_id)).is_some_and(|n| n.bitting == c.bitting)
    };
    if !current {
        return Err(Error::invalid("this copy was cut before a rekey; recut it before issuing"));
    }
    let id = new_id("i")?;
    {
        let c = copy_mut(p, copy_id)?;
        c.status = CopyStatus::Issued;
        c.holder_id = Some(person_id.to_string());
    }
    p.issuances.push(Issuance {
        id: id.clone(),
        copy_id: copy_id.to_string(),
        person_id: person_id.to_string(),
        issued_at: now.to_string(),
        due_at: due.filter(|d| !d.is_empty()),
        returned_at: None,
        receipt_no: None,
        receipt_sig: None,
    });
    let stamp = copy_stamp(p, p.copy(copy_id).expect("exists"));
    audit::append(p, now, "issue", &stamp, &format!("issued to {}", person.name));
    Ok(id)
}

/// A holder hands a key back.
pub fn return_copy(p: &mut Project, copy_id: &str, now: &str) -> Result<()> {
    let holder = {
        let c = copy_mut(p, copy_id)?;
        if c.status != CopyStatus::Issued {
            return Err(Error::invalid("only issued keys can be returned"));
        }
        c.status = CopyStatus::InStock;
        c.holder_id.take()
    };
    close_open_issuance(p, copy_id, now);
    let name = holder.as_deref().and_then(|h| p.person(h)).map(|x| x.name.clone()).unwrap_or_default();
    let stamp = copy_stamp(p, p.copy(copy_id).expect("exists"));
    audit::append(p, now, "return", &stamp, &format!("returned by {name}"));
    Ok(())
}

/// Report a key lost or stolen.
pub fn mark_missing(p: &mut Project, copy_id: &str, stolen: bool, note: &str, now: &str) -> Result<()> {
    {
        let c = copy_mut(p, copy_id)?;
        if c.status.is_missing() || c.status == CopyStatus::Destroyed {
            return Err(Error::invalid("this key is already missing or destroyed"));
        }
        c.status = if stolen { CopyStatus::Stolen } else { CopyStatus::Lost };
        if !note.is_empty() {
            c.note = note.to_string();
        }
    }
    let c = p.copy(copy_id).expect("exists").clone();
    let who =
        c.holder_id.as_deref().and_then(|h| p.person(h)).map(|x| x.name.clone()).unwrap_or_else(|| "stock".into());
    let doors = crate::check::doors_opened(p, &c.bitting).len();
    let stamp = copy_stamp(p, &c);
    close_open_issuance(p, copy_id, now);
    audit::append(
        p,
        now,
        if stolen { "stolen" } else { "lost" },
        &stamp,
        &format!(
            "held by {who}; opens {doors} door(s){}",
            if note.is_empty() { String::new() } else { format!("; {note}") }
        ),
    );
    Ok(())
}

/// A missing key turned up again.
pub fn mark_found(p: &mut Project, copy_id: &str, now: &str) -> Result<()> {
    {
        let c = copy_mut(p, copy_id)?;
        if !c.status.is_missing() {
            return Err(Error::invalid("this key is not missing"));
        }
        c.status = CopyStatus::InStock;
        c.holder_id = None;
    }
    let stamp = copy_stamp(p, p.copy(copy_id).expect("exists"));
    audit::append(p, now, "found", &stamp, "recovered and returned to stock");
    Ok(())
}

/// Destroy a copy (e.g. after collecting it following a rekey).
pub fn destroy(p: &mut Project, copy_id: &str, now: &str) -> Result<()> {
    {
        let c = copy_mut(p, copy_id)?;
        if c.status == CopyStatus::Issued {
            return Err(Error::invalid("collect the key before destroying it"));
        }
        c.status = CopyStatus::Destroyed;
        c.holder_id = None;
    }
    let stamp = copy_stamp(p, p.copy(copy_id).expect("exists"));
    audit::append(p, now, "destroy", &stamp, "destroyed");
    Ok(())
}

/// Recut a copy that predates a rekey to its key's current bitting.
pub fn recut(p: &mut Project, copy_id: &str, now: &str) -> Result<()> {
    let node_bitting = {
        let c = p.copy(copy_id).ok_or_else(|| Error::not_found(format!("key copy {copy_id}")))?;
        if c.status.is_missing() || c.status == CopyStatus::Destroyed {
            return Err(Error::invalid("cannot recut a missing or destroyed key"));
        }
        let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
        sys.node(&c.node_id).ok_or_else(|| Error::invalid("this copy's key no longer exists"))?.bitting.clone()
    };
    copy_mut(p, copy_id)?.bitting = node_bitting;
    let stamp = copy_stamp(p, p.copy(copy_id).expect("exists"));
    audit::append(p, now, "recut", &stamp, "recut to the current bitting");
    Ok(())
}

/// Key a door's cylinder to an existing key.
pub fn key_door(p: &mut Project, door_id: &str, node_id: &str, now: &str) -> Result<()> {
    let label = p.door(door_id).ok_or_else(|| Error::not_found(format!("door {door_id}")))?.label();
    let sys = p.system.as_mut().ok_or_else(|| Error::invalid("no key system yet"))?;
    let symbol = sys.node(node_id).ok_or_else(|| Error::not_found(format!("key {node_id}")))?.symbol.clone();
    match sys.cylinders.iter_mut().find(|c| c.door_id == door_id) {
        Some(c) => {
            c.node_id = node_id.to_string();
            c.extra.clear();
            c.rekeyed_at = Some(now.to_string());
        }
        None => sys.cylinders.push(Cylinder {
            door_id: door_id.to_string(),
            node_id: node_id.to_string(),
            extra: Vec::new(),
            rekeyed_at: Some(now.to_string()),
        }),
    }
    audit::append(p, now, "key-door", &label, &format!("cylinder keyed to {symbol}"));
    Ok(())
}

/// Add a new key under a master, using the next free progression slot.
pub fn add_key(p: &mut Project, parent_id: &str, name: &str, now: &str) -> Result<String> {
    let sys = p.system.as_mut().ok_or_else(|| Error::invalid("no key system yet"))?;
    let id = generate::add_child(sys, parent_id, name)?;
    let symbol = sys.node(&id).expect("added").symbol.clone();
    audit::append(p, now, "add-key", &symbol, &format!("new key \"{name}\""));
    Ok(id)
}

/// Drop doors removed from the plan out of the key system.
pub fn prune(p: &mut Project) {
    let known: std::collections::BTreeSet<String> = p.doors.iter().map(|d| d.id.clone()).collect();
    if let Some(sys) = p.system.as_mut() {
        sys.cylinders.retain(|c| known.contains(&c.door_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::GenParams;
    use crate::sample;

    fn project() -> Project {
        let mut p = sample::building("t0");
        let prop = generate::propose(&p, &GenParams { seed: 8, ..Default::default() }, None, "t0").unwrap();
        adopt(&mut p, prop, "t0").unwrap();
        p
    }

    #[test]
    fn lifecycle() {
        let mut p = project();
        let leaf = p.system.as_ref().unwrap().nodes.last().unwrap().id.clone();
        let ids = cut(&mut p, &leaf, 2, "t1").unwrap();
        assert_eq!(p.copies.len(), 2);
        assert_eq!(p.copies[1].number, 2);
        let person = p.people[0].id.clone();
        issue(&mut p, &ids[0], &person, "t2", Some("2027-06-30".into())).unwrap();
        assert!(issue(&mut p, &ids[0], &person, "t2", None).is_err(), "double issue");
        return_copy(&mut p, &ids[0], "t3").unwrap();
        assert!(p.issuances[0].returned_at.is_some());
        mark_missing(&mut p, &ids[1], false, "left on bus", "t4").unwrap();
        assert_eq!(p.copy(&ids[1]).unwrap().status, CopyStatus::Lost);
        mark_found(&mut p, &ids[1], "t5").unwrap();
        destroy(&mut p, &ids[1], "t6").unwrap();
        assert!(crate::audit::verify(&p.audit).ok);
        assert!(p.audit.len() >= 7);
    }

    #[test]
    fn key_door_and_add_key() {
        let mut p = project();
        let sys = p.system.as_ref().unwrap();
        let master = sys.nodes.iter().find(|n| n.level as usize == sys.levels.len() - 1).unwrap().id.clone();
        let new_key = add_key(&mut p, &master, "Spare", "t1").unwrap();
        let door = p.doors[3].id.clone();
        key_door(&mut p, &door, &new_key, "t2").unwrap();
        let r = crate::check::check(&p, "t2");
        assert_eq!(r.stats.unintended, 0);
    }
}
