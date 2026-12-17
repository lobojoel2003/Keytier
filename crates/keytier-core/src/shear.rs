//! Shear points, pin stacks and the "does this key turn this cylinder" test.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::bitting::Bitting;
use crate::model::{Cylinder, KeySystem};

/// Per-chamber bit masks of the depths at which a cylinder shears.
pub type ShearMasks = Vec<u16>;

/// Shear depths per chamber for a cylinder, from every key meant to operate it.
pub fn shear_sets(sys: &KeySystem, cyl: &Cylinder) -> Vec<BTreeSet<u8>> {
    let pins = sys.params.pins as usize;
    let mut sets = vec![BTreeSet::new(); pins];
    for id in sys.intended(cyl) {
        if let Some(n) = sys.node(&id) {
            for (i, d) in n.bitting.depths().iter().enumerate().take(pins) {
                sets[i].insert(*d);
            }
        }
    }
    sets
}

/// Bit masks for fast membership tests.
pub fn shear_masks(sys: &KeySystem, cyl: &Cylinder) -> ShearMasks {
    shear_sets(sys, cyl).iter().map(|s| s.iter().fold(0u16, |m, d| m | (1 << d))).collect()
}

/// A key operates a cylinder when every cut lands on one of its shear points.
pub fn operates(masks: &[u16], key: &Bitting) -> bool {
    key.len() == masks.len() && key.depths().iter().zip(masks).all(|(d, m)| m & (1 << d) != 0)
}

/// Number of distinct bittings that would turn the cylinder (including ones
/// nobody was issued) — the cylinder's exposure to incidental keys.
pub fn theoretical_keys(masks: &[u16]) -> u64 {
    masks.iter().map(|m| u64::from(m.count_ones())).product()
}

/// The pins in one chamber, bottom (key side) to top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinStack {
    /// 1-based chamber number.
    pub chamber: u8,
    /// Shear depths, shallowest cut first.
    pub shear: Vec<u8>,
    /// Bottom pin size (= the shallowest shear depth).
    pub bottom: u8,
    /// Master pins between bottom pin and driver, in increments.
    pub masters: Vec<u8>,
}

/// Pinning for a cylinder. Higher depth numbers are deeper cuts; a deeper cut
/// lets the stack drop, so the bottom pin matches the shallowest shear depth
/// and each master pin fills the gap to the next deeper one.
pub fn pin_stacks(sys: &KeySystem, cyl: &Cylinder) -> Vec<PinStack> {
    shear_sets(sys, cyl)
        .into_iter()
        .enumerate()
        .map(|(i, set)| {
            let shear: Vec<u8> = set.into_iter().collect();
            let bottom = shear.first().copied().unwrap_or(0);
            let masters = shear.windows(2).map(|w| w[1] - w[0]).collect();
            PinStack { chamber: i as u8 + 1, shear, bottom, masters }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operates_and_counts() {
        let masks: ShearMasks = vec![(1 << 2) | (1 << 6), 1 << 4, (1 << 1) | (1 << 5)];
        assert!(operates(&masks, &"241".parse().unwrap()));
        assert!(operates(&masks, &"645".parse().unwrap()));
        assert!(!operates(&masks, &"244".parse().unwrap()));
        assert!(!operates(&masks, &"24".parse().unwrap()));
        assert_eq!(theoretical_keys(&masks), 4);
    }
}
