//! A fictional sample school used by the demo, the tests and the screenshots.

use crate::generate::propose;
use crate::model::*;
use crate::{Result, receipt, register};

struct R(&'static str, &'static str, RoomKind, f64, f64);

/// "Cedar Hollow Elementary": one floor, 22 rooms, 26 doors, 11 roles.
pub fn building(now: &str) -> Project {
    let mut p = Project::new("Cedar Hollow Elementary", "Cedar Hollow School District (sample)", now);
    p.meta.notes = "Fictional sample building for trying Keytier.".into();
    p.floors.push(Floor {
        id: "f1".into(),
        name: "Main building · Floor 1".into(),
        building: "Main".into(),
        level: 1,
        width: 132.0,
        height: 80.0,
    });

    use RoomKind::*;
    let north = [
        R("100", "Main office", Admin, 4.0, 20.0),
        R("100A", "Principal", Office, 24.0, 12.0),
        R("110", "Nurse", Clinic, 36.0, 10.0),
        R("111", "Records", Storage, 46.0, 8.0),
        R("112", "Staff lounge", Other, 54.0, 10.0),
        R("101", "Classroom 101", Classroom, 64.0, 16.0),
        R("102", "Classroom 102", Classroom, 80.0, 16.0),
        R("103", "Classroom 103", Classroom, 96.0, 16.0),
        R("104", "Classroom 104", Classroom, 112.0, 16.0),
    ];
    let south = [
        R("120", "Gymnasium", Assembly, 4.0, 24.0),
        R("121", "Kitchen", Kitchen, 28.0, 10.0),
        R("M1", "Mechanical", Mechanical, 38.0, 8.0),
        R("C1", "Custodial", Storage, 46.0, 6.0),
        R("R1", "Restroom", Restroom, 52.0, 6.0),
        R("R2", "Restroom", Restroom, 58.0, 6.0),
        R("105", "Classroom 105", Classroom, 64.0, 16.0),
        R("106", "Classroom 106", Classroom, 80.0, 16.0),
        R("107", "Classroom 107", Classroom, 96.0, 16.0),
        R("108", "Classroom 108", Classroom, 112.0, 16.0),
    ];
    let mut door = |id: &str,
                    room: Option<&str>,
                    number: &str,
                    name: &str,
                    x: f64,
                    y: f64,
                    o: Orientation,
                    ext: bool,
                    alike: Option<&str>| {
        p.doors.push(Door {
            id: id.into(),
            floor_id: "f1".into(),
            room_id: room.map(Into::into),
            number: number.into(),
            name: name.into(),
            x,
            y,
            orientation: o,
            exterior: ext,
            keyed_alike: alike.map(Into::into),
            hardware: if ext { Hardware::Mortise } else { Hardware::Cylindrical },
            critical: ext,
        });
    };
    for r in &north {
        door(
            &format!("d-{}", r.0),
            Some(&format!("r-{}", r.0)),
            r.0,
            "",
            r.3 + r.4 / 2.0,
            32.0,
            Orientation::Horizontal,
            false,
            None,
        );
    }
    for r in &south {
        let alike = if r.2 == Restroom { Some("RR") } else { None };
        door(
            &format!("d-{}", r.0),
            Some(&format!("r-{}", r.0)),
            r.0,
            "",
            r.3 + r.4 / 2.0,
            44.0,
            Orientation::Horizontal,
            false,
            alike,
        );
    }
    door("d-E1", None, "E1", "Main entrance", 4.0, 38.0, Orientation::Vertical, true, Some("EXT"));
    door("d-E2", None, "E2", "East exit", 128.0, 38.0, Orientation::Vertical, true, Some("EXT"));
    door("d-E3", None, "E3", "Gym exit", 4.0, 60.0, Orientation::Vertical, true, Some("EXT"));
    door("d-E4", Some("r-121"), "E4", "Kitchen delivery", 33.0, 72.0, Orientation::Horizontal, true, None);
    for r in north.iter() {
        p.rooms.push(Room {
            id: format!("r-{}", r.0),
            floor_id: "f1".into(),
            name: r.1.into(),
            number: r.0.into(),
            kind: r.2,
            x: r.3,
            y: 6.0,
            w: r.4,
            h: 26.0,
        });
    }
    p.rooms.push(Room {
        id: "r-hall".into(),
        floor_id: "f1".into(),
        name: "Main corridor".into(),
        number: "H1".into(),
        kind: Corridor,
        x: 4.0,
        y: 32.0,
        w: 124.0,
        h: 12.0,
    });
    for r in south.iter() {
        p.rooms.push(Room {
            id: format!("r-{}", r.0),
            floor_id: "f1".into(),
            name: r.1.into(),
            number: r.0.into(),
            kind: r.2,
            x: r.3,
            y: 44.0,
            w: r.4,
            h: 28.0,
        });
    }

    let all_rooms: Vec<String> = p.rooms.iter().map(|r| r.id.clone()).collect();
    let rooms = |ids: &[&str]| ids.iter().map(|i| format!("r-{i}")).collect::<Vec<_>>();
    let role =
        |id: &str, name: &str, color: &str, emergency: bool, rooms: Vec<String>, doors: &[&str], notes: &str| Role {
            id: id.into(),
            name: name.into(),
            color: color.into(),
            emergency,
            rooms,
            doors: doors.iter().map(|d| format!("d-{d}")).collect(),
            notes: notes.into(),
        };
    p.roles = vec![
        role(
            "role-responders",
            "Responders (Knox box)",
            "#ef4444",
            true,
            all_rooms.clone(),
            &["E1", "E2", "E3", "E4"],
            "Fire and police key box at the main entrance.",
        ),
        role("role-custodial", "Custodial staff", "#f59e0b", false, all_rooms.clone(), &["E1", "E2", "E3", "E4"], ""),
        role("role-principal", "Principal", "#8b5cf6", false, all_rooms.clone(), &["E1", "E2", "E3", "E4"], ""),
        role(
            "role-teachers",
            "Teachers",
            "#0ea5e9",
            false,
            rooms(&["101", "102", "103", "104", "105", "106", "107", "108"]),
            &[],
            "",
        ),
        role(
            "role-subs",
            "Substitutes",
            "#06b6d4",
            false,
            rooms(&["101", "102", "103", "104", "105", "106", "107", "108"]),
            &[],
            "Substitutes need classroom access from day one.",
        ),
        role("role-k2", "Grades K–2 team", "#22c55e", false, rooms(&["101", "102", "103", "104"]), &[], ""),
        role("role-35", "Grades 3–5 team", "#14b8a6", false, rooms(&["105", "106", "107", "108"]), &[], ""),
        role("role-office", "Office staff", "#ec4899", false, rooms(&["100", "111", "112"]), &[], ""),
        role("role-nurse", "Nurse", "#f43f5e", false, rooms(&["110"]), &[], ""),
        role("role-food", "Food service", "#a3e635", false, rooms(&["121"]), &["E4"], ""),
        role("role-facilities", "District facilities", "#64748b", false, rooms(&["M1", "C1"]), &[], ""),
        role("role-staff", "All staff", "#94a3b8", false, vec![], &["E1", "E2", "E3"], "Exterior staff entrance key."),
    ];
    let person = |id: &str, name: &str, title: &str, roles: &[&str]| Person {
        id: id.into(),
        name: name.into(),
        title: title.into(),
        role_ids: roles.iter().map(|r| format!("role-{r}")).collect(),
        email: String::new(),
        phone: String::new(),
        active: true,
    };
    p.people = vec![
        person("p-whitfield", "Dana Whitfield", "Principal", &["principal"]),
        person("p-hale", "Marcus Hale", "Head custodian", &["custodial"]),
        person("p-nguyen", "Kim Nguyen", "Night custodian", &["custodial"]),
        person("p-raman", "Priya Raman", "Office manager", &["office", "staff"]),
        person("p-becker", "Tom Becker", "Office assistant", &["office", "staff"]),
        person("p-liu", "Grace Liu", "School nurse", &["nurse", "staff"]),
        person("p-morales", "Elena Morales", "Grade 1 teacher", &["teachers", "k2", "staff"]),
        person("p-carter", "James Carter", "Grade 2 teacher", &["teachers", "k2", "staff"]),
        person("p-bello", "Aisha Bello", "Grade 4 teacher", &["teachers", "35", "staff"]),
        person("p-fischer", "Noah Fischer", "Grade 5 teacher", &["teachers", "35", "staff"]),
        person("p-ortiz", "Sam Ortiz", "Substitute", &["subs", "staff"]),
        person("p-delgado", "Rosa Delgado", "Food service lead", &["food"]),
        person("p-grant", "Leo Grant", "District facilities", &["facilities"]),
        person("p-knox", "Knox box · Main entrance", "Fire department key box", &["responders"]),
    ];
    p
}

/// The sample with a generated system, signing key and keys issued per role.
pub fn demo(now: &str) -> Result<Project> {
    let mut p = building(now);
    p.signing = Some(receipt::generate_keys()?);
    let prop = propose(&p, &GenParams { seed: 20_261_217, ..GenParams::default() }, None, now)?;
    register::adopt(&mut p, prop, now)?;
    let sys = p.system.clone().expect("adopted");
    let people = p.people.clone();
    for person in &people {
        let mut nodes: Vec<String> = Vec::new();
        for r in &person.role_ids {
            if let Some(rk) = sys.role_keys.iter().find(|rk| &rk.role_id == r) {
                for n in &rk.node_ids {
                    if !nodes.contains(n) {
                        nodes.push(n.clone());
                    }
                }
            }
        }
        // One key per branch: skip keys already covered by a master they hold.
        let covered = |n: &String, held: &[String]| sys.lineage(n).iter().skip(1).any(|a| held.contains(a));
        let held = nodes.clone();
        nodes.retain(|n| !covered(n, &held));
        for n in nodes {
            let ids = register::cut(&mut p, &n, 1, now)?;
            register::issue(&mut p, &ids[0], &person.id, now, None)?;
        }
    }
    // A spare top master in stock.
    register::cut(&mut p, &sys.nodes[0].id, 1, now)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::{Severity, check};

    #[test]
    fn building_is_consistent() {
        let p = building("t");
        for d in &p.doors {
            if let Some(r) = &d.room_id {
                assert!(p.room(r).is_some(), "{}", d.id);
            }
        }
        for r in &p.roles {
            assert!(!p.role_doors(r).is_empty(), "{}", r.name);
        }
    }

    #[test]
    fn demo_is_clean() {
        let p = demo("2026-12-17T09:00:00Z").unwrap();
        let r = check(&p, "2026-12-17T09:00:00Z");
        assert_eq!(r.count(Severity::Error), 0, "{:#?}", r.issues);
        assert!(!r.issues.iter().any(|i| i.code == "emergency-access"), "{:#?}", r.issues);
        assert!(r.stats.copies_out >= p.people.len());
        assert!(crate::audit::verify(&p.audit).ok);
    }
}
