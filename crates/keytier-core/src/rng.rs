//! Small deterministic random number generator.
//!
//! Key systems are generated from a 64-bit seed so that the same building,
//! roles and parameters always reproduce the same bitting list. The seed is
//! drawn from the operating system's CSPRNG when the user does not pin one.

/// SplitMix64 generator: tiny, fast and statistically solid for shuffling.
#[derive(Debug, Clone)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Create a generator from a seed.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform integer in `0..n` (n > 0) without modulo bias.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "below(0)");
        let zone = u64::MAX - (u64::MAX % n);
        loop {
            let v = self.next_u64();
            if v < zone {
                return v % n;
            }
        }
    }

    /// Fisher–Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }
}

/// Fill `buf` from the operating system CSPRNG.
pub fn os_random(buf: &mut [u8]) -> crate::Result<()> {
    getrandom::fill(buf).map_err(|e| crate::Error::Crypto(format!("system random source failed: {e}")))
}

/// A fresh random 64-bit seed from the operating system CSPRNG.
pub fn os_seed() -> crate::Result<u64> {
    let mut b = [0u8; 8];
    os_random(&mut b)?;
    Ok(u64::from_le_bytes(b))
}

/// A short random identifier such as `k_3f9a2b7c`.
pub fn new_id(prefix: &str) -> crate::Result<String> {
    let mut b = [0u8; 6];
    os_random(&mut b)?;
    let mut s = String::with_capacity(prefix.len() + 13);
    s.push_str(prefix);
    s.push('_');
    for byte in b {
        s.push_str(&format!("{byte:02x}"));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn below_is_in_range() {
        let mut r = SeededRng::new(7);
        for n in 1..50 {
            for _ in 0..50 {
                assert!(r.below(n) < n);
            }
        }
    }

    #[test]
    fn shuffle_is_permutation() {
        let mut r = SeededRng::new(1);
        let mut v: Vec<u32> = (0..20).collect();
        r.shuffle(&mut v);
        let mut s = v.clone();
        s.sort();
        assert_eq!(s, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn ids_are_unique() {
        let a = new_id("k").unwrap();
        let b = new_id("k").unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with("k_"));
        assert_eq!(a.len(), 14);
    }
}
