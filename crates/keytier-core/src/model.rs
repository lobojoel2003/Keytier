//! The project document: building, roles, people, the key system and the
//! register. One `Project` is what gets encrypted into a `.keytier` file.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::bitting::Bitting;
use crate::profile::Profile;

/// Current on-disk schema version of [`Project`].
pub const FORMAT_VERSION: u32 = 1;

/// The whole document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub format: u32,
    pub meta: Meta,
    #[serde(default)]
    pub floors: Vec<Floor>,
    #[serde(default)]
    pub rooms: Vec<Room>,
    #[serde(default)]
    pub doors: Vec<Door>,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(default)]
    pub people: Vec<Person>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<KeySystem>,
    #[serde(default)]
    pub copies: Vec<KeyCopy>,
    #[serde(default)]
    pub issuances: Vec<Issuance>,
    #[serde(default)]
    pub audit: Vec<AuditEntry>,
    #[serde(default)]
    pub settings: Settings,
    /// Receipt signing key pair. Only ever stored inside the encrypted vault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing: Option<SigningKeys>,
}

/// Descriptive metadata.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub name: String,
    #[serde(default)]
    pub organization: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub modified_at: String,
    #[serde(default)]
    pub notes: String,
}

/// A floor (or a single-storey building) drawn on its own plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub building: String,
    #[serde(default)]
    pub level: i32,
    /// Plan width in grid units (feet).
    pub width: f64,
    /// Plan height in grid units (feet).
    pub height: f64,
}

/// What a room is used for. Drives colours and some safety checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoomKind {
    Classroom,
    Office,
    Admin,
    Clinic,
    Mechanical,
    Electrical,
    Storage,
    Restroom,
    Corridor,
    Assembly,
    Kitchen,
    Library,
    Lab,
    #[default]
    Other,
}

/// A room drawn as an axis-aligned rectangle on a floor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub floor_id: String,
    pub name: String,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub kind: RoomKind,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Door orientation on the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Lock hardware on a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hardware {
    #[default]
    Cylindrical,
    Mortise,
    Rim,
    Sfic,
    Padlock,
    Other,
}

/// A lockable opening. Each door gets one cylinder in the key system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Door {
    pub id: String,
    pub floor_id: String,
    /// The room this door secures (the side the lock protects).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_id: Option<String>,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub name: String,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub orientation: Orientation,
    /// Opens to the outside of the building.
    #[serde(default)]
    pub exterior: bool,
    /// Doors with the same tag share one change key ("keyed alike").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyed_alike: Option<String>,
    #[serde(default)]
    pub hardware: Hardware,
    /// Safety-critical opening (e.g. a door responders must reach fast).
    #[serde(default)]
    pub critical: bool,
}

impl Door {
    /// Human label: number and name, whichever exist.
    pub fn label(&self) -> String {
        match (self.number.trim(), self.name.trim()) {
            ("", "") => self.id.clone(),
            (n, "") => n.to_string(),
            ("", m) => m.to_string(),
            (n, m) => format!("{n} {m}"),
        }
    }
}

/// A staff role that needs access to rooms and doors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    /// Responders / emergency key holders (Knox box). Keytier checks that at
    /// least one such role can open every interior door.
    #[serde(default)]
    pub emergency: bool,
    /// Rooms the role needs: every door securing these rooms.
    #[serde(default)]
    pub rooms: Vec<String>,
    /// Individual doors the role needs.
    #[serde(default)]
    pub doors: Vec<String>,
    #[serde(default)]
    pub notes: String,
}

/// A key holder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub role_ids: Vec<String>,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

/// Parameters used to generate a key system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenParams {
    /// Profile id (built-in) — the full profile is stored on the system.
    pub profile_id: String,
    /// Number of pin chambers.
    pub pins: u8,
    /// Growth headroom per level: 0.5 reserves 50 % more slots than needed.
    pub headroom: f64,
    /// Seed for the deterministic generator.
    pub seed: u64,
    /// Upper bound on hierarchy levels below the top master (1–4).
    pub max_levels: u8,
}

impl Default for GenParams {
    fn default() -> Self {
        Self { profile_id: "schlage-classic".into(), pins: 6, headroom: 0.5, seed: 0, max_levels: 4 }
    }
}

/// One tier of the hierarchy and the chambers it progresses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub name: String,
    /// 0-based chamber indices that change at this level.
    pub positions: Vec<u8>,
    /// Theoretical slots per parent at this level.
    pub capacity: u32,
    /// Most children any parent uses at this level.
    pub used: u32,
}

/// A key in the hierarchy (top master, masters, change keys).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyNode {
    pub id: String,
    /// Standard key symbol, e.g. `GMK`, `A`, `AA`, `AA1`.
    pub symbol: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// 0 = top master; deeper levels count down to change keys.
    pub level: u8,
    pub bitting: Bitting,
    /// Structural key kept for the hierarchy but not meant to be issued.
    #[serde(default)]
    pub reserved: bool,
}

/// The lock on one door: keyed to a node; everything above it also operates it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cylinder {
    pub door_id: String,
    pub node_id: String,
    /// Extra keys deliberately cross-keyed into this cylinder (discouraged).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rekeyed_at: Option<String>,
}

/// Which keys the planner recommends for a role.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleKeys {
    pub role_id: String,
    pub node_ids: Vec<String>,
}

/// A generated master key system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeySystem {
    pub profile: Profile,
    pub params: GenParams,
    pub levels: Vec<Level>,
    /// All keys; the first is the top master.
    pub nodes: Vec<KeyNode>,
    pub cylinders: Vec<Cylinder>,
    #[serde(default)]
    pub role_keys: Vec<RoleKeys>,
    #[serde(default)]
    pub revision: u32,
    #[serde(default)]
    pub generated_at: String,
}

/// Physical status of one cut key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CopyStatus {
    #[default]
    InStock,
    Issued,
    Lost,
    Stolen,
    Destroyed,
}

impl CopyStatus {
    /// The key is out of the organisation's control.
    pub fn is_missing(self) -> bool {
        matches!(self, CopyStatus::Lost | CopyStatus::Stolen)
    }
    /// The key physically exists (could open something).
    pub fn exists(self) -> bool {
        !matches!(self, CopyStatus::Destroyed)
    }
}

/// One physical key, stamped e.g. `AA1-3`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyCopy {
    pub id: String,
    pub node_id: String,
    /// Key symbol at the time the copy was cut.
    #[serde(default)]
    pub symbol: String,
    /// Copy number within its key symbol.
    pub number: u32,
    /// The bitting actually cut into this copy.
    pub bitting: Bitting,
    pub status: CopyStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub note: String,
}

/// Issue of a copy to a person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issuance {
    pub id: String,
    pub copy_id: String,
    pub person_id: String,
    pub issued_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returned_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_no: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_sig: Option<String>,
}

/// Tamper-evident audit record (SHA-256 hash chain).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub seq: u64,
    pub at: String,
    pub action: String,
    pub subject: String,
    pub detail: String,
    pub prev: String,
    pub hash: String,
}

/// Costs and preferences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Labour + parts to re-pin one cylinder.
    pub cylinder_cost: f64,
    /// Cutting and issuing one key.
    pub key_cost: f64,
    pub currency: String,
    /// Lock the desktop vault after this many idle minutes (0 = never).
    pub autolock_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { cylinder_cost: 35.0, key_cost: 6.0, currency: "USD".into(), autolock_minutes: 10 }
    }
}

/// Ed25519 receipt signing key pair (base64).
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SigningKeys {
    pub public_key: String,
    pub secret_key: String,
}

impl std::fmt::Debug for SigningKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SigningKeys").field("public_key", &self.public_key).finish_non_exhaustive()
    }
}

impl Project {
    /// An empty project.
    pub fn new(name: &str, organization: &str, now: &str) -> Self {
        Project {
            format: FORMAT_VERSION,
            meta: Meta {
                name: name.into(),
                organization: organization.into(),
                created_at: now.into(),
                modified_at: now.into(),
                notes: String::new(),
            },
            floors: Vec::new(),
            rooms: Vec::new(),
            doors: Vec::new(),
            roles: Vec::new(),
            people: Vec::new(),
            system: None,
            copies: Vec::new(),
            issuances: Vec::new(),
            audit: Vec::new(),
            settings: Settings::default(),
            signing: None,
        }
    }

    /// Doors a role needs: its listed doors plus every door of its rooms.
    pub fn role_doors(&self, role: &Role) -> BTreeSet<String> {
        let rooms: BTreeSet<&str> = role.rooms.iter().map(String::as_str).collect();
        let known: BTreeSet<&str> = self.doors.iter().map(|d| d.id.as_str()).collect();
        let mut out: BTreeSet<String> = role.doors.iter().filter(|d| known.contains(d.as_str())).cloned().collect();
        for d in &self.doors {
            if let Some(r) = &d.room_id
                && rooms.contains(r.as_str())
            {
                out.insert(d.id.clone());
            }
        }
        out
    }

    /// Lookup helpers.
    pub fn door(&self, id: &str) -> Option<&Door> {
        self.doors.iter().find(|d| d.id == id)
    }
    pub fn room(&self, id: &str) -> Option<&Room> {
        self.rooms.iter().find(|r| r.id == id)
    }
    pub fn person(&self, id: &str) -> Option<&Person> {
        self.people.iter().find(|p| p.id == id)
    }
    pub fn copy(&self, id: &str) -> Option<&KeyCopy> {
        self.copies.iter().find(|c| c.id == id)
    }

    /// Number of people in each role.
    pub fn role_headcount(&self) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for p in self.people.iter().filter(|p| p.active) {
            for r in &p.role_ids {
                *m.entry(r.clone()).or_insert(0) += 1;
            }
        }
        m
    }

    /// Doors on an interior side (not exterior).
    pub fn interior_doors(&self) -> BTreeSet<String> {
        self.doors.iter().filter(|d| !d.exterior).map(|d| d.id.clone()).collect()
    }
}

impl KeySystem {
    /// Node by id.
    pub fn node(&self, id: &str) -> Option<&KeyNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Index nodes by id.
    pub fn index(&self) -> HashMap<&str, usize> {
        self.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect()
    }

    /// Ids of `id` and all its ancestors, nearest first.
    pub fn lineage(&self, id: &str) -> Vec<String> {
        let idx = self.index();
        let mut out = Vec::new();
        let mut cur = Some(id.to_string());
        while let Some(c) = cur {
            match idx.get(c.as_str()) {
                Some(&i) => {
                    out.push(c.clone());
                    cur = self.nodes[i].parent.clone();
                }
                None => break,
            }
            if out.len() > self.nodes.len() {
                break; // corrupt cycle guard
            }
        }
        out
    }

    /// Children of every node.
    pub fn children(&self) -> BTreeMap<String, Vec<String>> {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for n in &self.nodes {
            if let Some(p) = &n.parent {
                m.entry(p.clone()).or_default().push(n.id.clone());
            }
        }
        m
    }

    /// `id` and every descendant.
    pub fn subtree(&self, id: &str) -> Vec<String> {
        let ch = self.children();
        let mut out = vec![id.to_string()];
        let mut i = 0;
        while i < out.len() {
            if let Some(c) = ch.get(&out[i]) {
                out.extend(c.iter().cloned());
            }
            i += 1;
        }
        out
    }

    /// Keys meant to operate a cylinder: its node, the node's ancestors and extras.
    pub fn intended(&self, cyl: &Cylinder) -> BTreeSet<String> {
        let mut s: BTreeSet<String> = self.lineage(&cyl.node_id).into_iter().collect();
        s.extend(cyl.extra.iter().cloned());
        s
    }

    /// Cylinder on a door.
    pub fn cylinder(&self, door_id: &str) -> Option<&Cylinder> {
        self.cylinders.iter().find(|c| c.door_id == door_id)
    }

    /// Depth of the deepest level (change-key level).
    pub fn depth(&self) -> u8 {
        self.levels.len() as u8
    }
}
