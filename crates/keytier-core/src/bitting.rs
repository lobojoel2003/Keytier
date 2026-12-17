//! Key bittings: one cut depth per pin chamber.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Error, Result};

/// A key bitting, bow to tip, one depth number per chamber (0–9).
///
/// Serialised as a compact digit string such as `"246135"`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Bitting(pub Vec<u8>);

impl Bitting {
    /// Build from depths, rejecting depths above 9.
    pub fn new(depths: Vec<u8>) -> Result<Self> {
        if let Some(d) = depths.iter().find(|d| **d > 9) {
            return Err(Error::invalid(format!("depth {d} is out of range 0-9")));
        }
        Ok(Self(depths))
    }

    /// Number of chambers.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// True for a zero-length bitting.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Depth at chamber `i` (0-based).
    pub fn at(&self, i: usize) -> u8 {
        self.0[i]
    }

    /// Depth slice.
    pub fn depths(&self) -> &[u8] {
        &self.0
    }

    /// Largest difference between adjacent cuts.
    pub fn max_adjacent_step(&self) -> u8 {
        self.0.windows(2).map(|w| w[0].abs_diff(w[1])).max().unwrap_or(0)
    }

    /// True when every chamber has the same depth (easy to guess or impression).
    pub fn is_uniform(&self) -> bool {
        self.0.windows(2).all(|w| w[0] == w[1])
    }
}

impl fmt::Display for Bitting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for d in &self.0 {
            write!(f, "{d}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Bitting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Bitting({self})")
    }
}

impl FromStr for Bitting {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let depths = s
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| {
                c.to_digit(10).map(|d| d as u8).ok_or_else(|| Error::invalid(format!("'{c}' is not a depth digit")))
            })
            .collect::<Result<Vec<_>>>()?;
        Bitting::new(depths)
    }
}

impl Serialize for Bitting {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Bitting {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_display() {
        let b: Bitting = "24 61-35".parse().unwrap();
        assert_eq!(b.depths(), &[2, 4, 6, 1, 3, 5]);
        assert_eq!(b.to_string(), "246135");
        assert!("12a".parse::<Bitting>().is_err());
    }

    #[test]
    fn adjacent_and_uniform() {
        let b: Bitting = "2907".parse().unwrap();
        assert_eq!(b.max_adjacent_step(), 9);
        assert!(!b.is_uniform());
        assert!("5555".parse::<Bitting>().unwrap().is_uniform());
    }

    #[test]
    fn serde_roundtrip() {
        let b: Bitting = "135792".parse().unwrap();
        let j = serde_json::to_string(&b).unwrap();
        assert_eq!(j, "\"135792\"");
        let back: Bitting = serde_json::from_str(&j).unwrap();
        assert_eq!(back, b);
    }
}
