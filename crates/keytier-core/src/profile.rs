//! Manufacturer depth rules ("key profiles").
//!
//! The built-in profiles carry commonly published values. Depth tables
//! differ between keyways, product lines and revisions, so every profile is
//! editable and the notes say where sources disagree. Confirm values against
//! the manufacturer's documentation before cutting keys.

use serde::{Deserialize, Serialize};

use crate::bitting::Bitting;

/// Depth rules for one lock/keyway family.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Stable identifier, e.g. `schlage-classic`.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Manufacturer.
    pub manufacturer: String,
    /// Default number of pin chambers.
    pub pins: u8,
    /// Smallest supported chamber count.
    pub min_pins: u8,
    /// Largest supported chamber count.
    pub max_pins: u8,
    /// Shallowest depth number.
    pub min_depth: u8,
    /// Deepest depth number.
    pub max_depth: u8,
    /// Depth increment in inches (for charts).
    pub increment: f64,
    /// Root depth of the shallowest cut in inches, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_root_depth: Option<f64>,
    /// Maximum adjacent cut specification: largest allowed difference between
    /// neighbouring cuts, in depth numbers.
    pub macs: u8,
    /// Progression step: 2 keeps every master pin at least two increments thick.
    pub step: u8,
    /// Smallest master pin (difference between shear points in a chamber), in increments.
    pub min_master_pin: u8,
    /// Most shear points allowed in one chamber.
    pub max_shear_points: u8,
    /// Free-text notes and caveats.
    #[serde(default)]
    pub notes: String,
}

impl Profile {
    /// Root depth in inches for a depth number, if the profile knows it.
    pub fn root_depth(&self, depth: u8) -> Option<f64> {
        self.first_root_depth.map(|first| first - f64::from(depth.saturating_sub(self.min_depth)) * self.increment)
    }

    /// Whether `depth` is a valid cut for this profile.
    pub fn depth_ok(&self, depth: u8) -> bool {
        (self.min_depth..=self.max_depth).contains(&depth)
    }

    /// Check a single key's bitting against the profile.
    pub fn bitting_violations(&self, b: &Bitting, pins: usize) -> Vec<String> {
        let mut v = Vec::new();
        if b.len() != pins {
            v.push(format!("has {} cuts, the system uses {pins} chambers", b.len()));
        }
        for (i, d) in b.depths().iter().enumerate() {
            if !self.depth_ok(*d) {
                v.push(format!("chamber {} depth {d} is outside {}–{}", i + 1, self.min_depth, self.max_depth));
            }
        }
        for (i, w) in b.depths().windows(2).enumerate() {
            let step = w[0].abs_diff(w[1]);
            if step > self.macs {
                v.push(format!("chambers {}–{} differ by {step}, above MACS {}", i + 1, i + 2, self.macs));
            }
        }
        if b.len() > 1 && b.is_uniform() {
            v.push("every cut is the same depth".into());
        }
        v
    }

    /// Basic sanity of the profile itself.
    pub fn validate(&self) -> crate::Result<()> {
        if self.min_depth >= self.max_depth || self.max_depth > 9 {
            return Err(crate::Error::invalid(format!(
                "profile {}: depth range {}–{} is not usable (0–9 supported)",
                self.name, self.min_depth, self.max_depth
            )));
        }
        if self.min_pins == 0 || self.min_pins > self.max_pins || self.max_pins > 9 {
            return Err(crate::Error::invalid(format!("profile {}: bad pin counts", self.name)));
        }
        if self.step == 0 || self.macs == 0 || self.max_shear_points < 2 {
            return Err(crate::Error::invalid(format!(
                "profile {}: step, MACS and shear points must be positive",
                self.name
            )));
        }
        Ok(())
    }
}

const VERIFY: &str =
    "Typical published values. Confirm against the manufacturer's depth and space specifications before cutting.";

/// The profiles shipped with Keytier.
#[allow(clippy::approx_constant)] // 0.318" is a depth, not 1/π
pub fn builtin_profiles() -> Vec<Profile> {
    vec![
        Profile {
            id: "schlage-classic".into(),
            name: "Schlage Classic (C, E, F … keyways)".into(),
            manufacturer: "Schlage".into(),
            pins: 6,
            min_pins: 5,
            max_pins: 6,
            min_depth: 0,
            max_depth: 9,
            increment: 0.015,
            first_root_depth: Some(0.335),
            macs: 7,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 4,
            notes: format!("{VERIFY} Depth 0 = .335\", .015\" per step, MACS 7."),
        },
        Profile {
            id: "kwikset-kw1".into(),
            name: "Kwikset KW1".into(),
            manufacturer: "Kwikset".into(),
            pins: 5,
            min_pins: 5,
            max_pins: 6,
            min_depth: 1,
            max_depth: 7,
            increment: 0.023,
            first_root_depth: Some(0.329),
            macs: 4,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 3,
            notes: format!(
                "{VERIFY} Published MACS for KW1 is given as 4 or 5 depending on the source; Keytier uses the stricter 4."
            ),
        },
        Profile {
            id: "best-a2".into(),
            name: "Best A2 SFIC (operating shear line)".into(),
            manufacturer: "Best".into(),
            pins: 7,
            min_pins: 6,
            max_pins: 7,
            min_depth: 0,
            max_depth: 9,
            increment: 0.0125,
            first_root_depth: Some(0.318),
            macs: 5,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 4,
            notes: format!(
                "{VERIFY} Sources disagree on whether a MACS applies to A2 cores; Keytier uses a conservative 5. The SFIC control key and build-up pins are not modelled."
            ),
        },
        Profile {
            id: "yale-6pin".into(),
            name: "Yale 6-pin (Y2-style)".into(),
            manufacturer: "Yale".into(),
            pins: 6,
            min_pins: 5,
            max_pins: 6,
            min_depth: 0,
            max_depth: 9,
            increment: 0.019,
            first_root_depth: Some(0.320),
            macs: 7,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 4,
            notes: format!(
                "{VERIFY} Some references list no adjacent-cut limit for this format; Keytier defaults to a conservative MACS 7."
            ),
        },
        Profile {
            id: "arrow-ar4".into(),
            name: "Arrow AR4".into(),
            manufacturer: "Arrow".into(),
            pins: 6,
            min_pins: 5,
            max_pins: 6,
            min_depth: 0,
            max_depth: 9,
            increment: 0.014,
            first_root_depth: Some(0.312),
            macs: 6,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 4,
            notes: VERIFY.into(),
        },
        Profile {
            id: "generic-6".into(),
            name: "Generic 6-pin, depths 0–9".into(),
            manufacturer: "Generic".into(),
            pins: 6,
            min_pins: 4,
            max_pins: 9,
            min_depth: 0,
            max_depth: 9,
            increment: 0.015,
            first_root_depth: None,
            macs: 7,
            step: 2,
            min_master_pin: 2,
            max_shear_points: 4,
            notes: "A neutral starting point for a custom profile.".into(),
        },
    ]
}

/// Look up a built-in profile by id.
pub fn builtin(id: &str) -> Option<Profile> {
    builtin_profiles().into_iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_valid_and_unique() {
        let all = builtin_profiles();
        for p in &all {
            p.validate().unwrap();
            assert!(p.pins >= p.min_pins && p.pins <= p.max_pins);
        }
        let mut ids: Vec<_> = all.iter().map(|p| p.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    #[test]
    fn root_depths() {
        let s = builtin("schlage-classic").unwrap();
        assert!((s.root_depth(0).unwrap() - 0.335).abs() < 1e-9);
        assert!((s.root_depth(9).unwrap() - 0.200).abs() < 1e-9);
        let k = builtin("kwikset-kw1").unwrap();
        assert!((k.root_depth(7).unwrap() - 0.191).abs() < 1e-9);
    }

    #[test]
    fn violations() {
        let s = builtin("schlage-classic").unwrap();
        assert!(s.bitting_violations(&"246135".parse().unwrap(), 6).is_empty());
        let v = s.bitting_violations(&"092135".parse().unwrap(), 6);
        assert!(v.iter().any(|m| m.contains("MACS")), "{v:?}");
        let k = builtin("kwikset-kw1").unwrap();
        let v = k.bitting_violations(&"10345".parse().unwrap(), 5);
        assert!(v.iter().any(|m| m.contains("outside")), "{v:?}");
        let v = s.bitting_violations(&"44444".parse().unwrap(), 6);
        assert_eq!(v.len(), 2, "{v:?}");
    }
}
