//! Encrypted project files (`.keytier`).
//!
//! ```text
//! offset  size  field
//! 0       8     magic "KEYTIER\0"
//! 8       2     format version (LE) = 1
//! 10      1     KDF id = 1 (Argon2id v1.3)
//! 11      4     memory cost KiB (LE)
//! 15      4     time cost (LE)
//! 19      4     parallelism (LE)
//! 23      16    salt
//! 39      24    XChaCha20-Poly1305 nonce
//! 63      …     ciphertext + 16-byte tag; AAD = bytes 0..63
//! ```
//!
//! The passphrase never leaves memory; the derived key is zeroised on drop.
//! A fresh nonce is drawn for every save.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::rng::os_random;
use crate::{Error, Result};

const MAGIC: &[u8; 8] = b"KEYTIER\0";
const VERSION: u16 = 1;
const KDF_ARGON2ID: u8 = 1;
/// Length of the authenticated header.
pub const HEADER_LEN: usize = 63;
/// Shortest accepted passphrase.
pub const MIN_PASSPHRASE: usize = 10;

/// Argon2id cost parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    /// 64 MiB, 3 passes, 1 lane.
    fn default() -> Self {
        Self { memory_kib: 64 * 1024, iterations: 3, parallelism: 1 }
    }
}

impl KdfParams {
    /// Cheap parameters for tests only.
    pub fn insecure_for_tests() -> Self {
        Self { memory_kib: 64, iterations: 1, parallelism: 1 }
    }
}

/// A derived 256-bit file key plus the salt and costs it came from.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct VaultKey {
    key: [u8; 32],
    #[zeroize(skip)]
    pub salt: [u8; 16],
    #[zeroize(skip)]
    pub params: KdfParams,
}

impl std::fmt::Debug for VaultKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VaultKey(…)")
    }
}

impl VaultKey {
    /// Derive a key with a new random salt.
    pub fn create(passphrase: &str, params: KdfParams) -> Result<Self> {
        if passphrase.chars().count() < MIN_PASSPHRASE {
            return Err(Error::invalid(format!("use a passphrase of at least {MIN_PASSPHRASE} characters")));
        }
        let mut salt = [0u8; 16];
        os_random(&mut salt)?;
        Self::derive(passphrase, salt, params)
    }

    /// Derive a key from an existing salt.
    pub fn derive(passphrase: &str, salt: [u8; 16], params: KdfParams) -> Result<Self> {
        if params.memory_kib > 4 * 1024 * 1024 || params.iterations > 64 || params.parallelism > 16 {
            return Err(Error::Format("unreasonable key-derivation costs in file header".into()));
        }
        let p = Params::new(params.memory_kib, params.iterations, params.parallelism, Some(32))
            .map_err(|e| Error::Crypto(format!("argon2 parameters: {e}")))?;
        let mut key = [0u8; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, p)
            .hash_password_into(passphrase.as_bytes(), &salt, &mut key)
            .map_err(|e| Error::Crypto(format!("argon2: {e}")))?;
        Ok(Self { key, salt, params })
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new_from_slice(&self.key).expect("32-byte key")
    }
}

/// Parsed header fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub version: u16,
    pub params: KdfParams,
    pub salt: [u8; 16],
    pub nonce: [u8; 24],
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Read and validate a file header.
pub fn header(data: &[u8]) -> Result<Header> {
    if data.len() < HEADER_LEN + 16 || &data[..8] != MAGIC {
        return Err(Error::Format("not a Keytier file".into()));
    }
    let version = u16::from_le_bytes([data[8], data[9]]);
    if version != VERSION {
        return Err(Error::Format(format!("unsupported Keytier file version {version}")));
    }
    if data[10] != KDF_ARGON2ID {
        return Err(Error::Format("unknown key-derivation function".into()));
    }
    let params =
        KdfParams { memory_kib: u32_at(data, 11), iterations: u32_at(data, 15), parallelism: u32_at(data, 19) };
    let mut salt = [0u8; 16];
    salt.copy_from_slice(&data[23..39]);
    let mut nonce = [0u8; 24];
    nonce.copy_from_slice(&data[39..63]);
    Ok(Header { version, params, salt, nonce })
}

/// Encrypt `plaintext` with an already-derived key.
pub fn seal_with(key: &VaultKey, plaintext: &[u8]) -> Result<Vec<u8>> {
    let mut nonce = [0u8; 24];
    os_random(&mut nonce)?;
    let mut out = Vec::with_capacity(HEADER_LEN + plaintext.len() + 16);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.push(KDF_ARGON2ID);
    out.extend_from_slice(&key.params.memory_kib.to_le_bytes());
    out.extend_from_slice(&key.params.iterations.to_le_bytes());
    out.extend_from_slice(&key.params.parallelism.to_le_bytes());
    out.extend_from_slice(&key.salt);
    out.extend_from_slice(&nonce);
    debug_assert_eq!(out.len(), HEADER_LEN);
    let ct = key
        .cipher()
        .encrypt(&XNonce::from(nonce), Payload { msg: plaintext, aad: &out[..HEADER_LEN] })
        .map_err(|_| Error::Crypto("encryption failed".into()))?;
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt with an already-derived key.
pub fn open_with(key: &VaultKey, data: &[u8]) -> Result<Vec<u8>> {
    let h = header(data)?;
    if h.salt != key.salt {
        return Err(Error::Crypto("this key belongs to a different file".into()));
    }
    key.cipher()
        .decrypt(&XNonce::from(h.nonce), Payload { msg: &data[HEADER_LEN..], aad: &data[..HEADER_LEN] })
        .map_err(|_| Error::Crypto("wrong passphrase, or the file was modified".into()))
}

/// Encrypt with a passphrase (new salt).
pub fn seal(passphrase: &str, plaintext: &[u8], params: KdfParams) -> Result<(Vec<u8>, VaultKey)> {
    let key = VaultKey::create(passphrase, params)?;
    Ok((seal_with(&key, plaintext)?, key))
}

/// Decrypt with a passphrase. Returns the plaintext and the derived key so the
/// caller can save again without asking for the passphrase.
pub fn open(passphrase: &str, data: &[u8]) -> Result<(Vec<u8>, VaultKey)> {
    let h = header(data)?;
    let key = VaultKey::derive(passphrase, h.salt, h.params)?;
    let pt = open_with(&key, data)?;
    Ok((pt, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASS: &str = "correct horse battery";

    #[test]
    fn roundtrip() {
        let (blob, key) = seal(PASS, b"{\"hello\":1}", KdfParams::insecure_for_tests()).unwrap();
        assert_eq!(&blob[..8], MAGIC);
        let (pt, key2) = open(PASS, &blob).unwrap();
        assert_eq!(pt, b"{\"hello\":1}");
        assert_eq!(key.salt, key2.salt);
        // re-save with the session key, new nonce, same salt
        let blob2 = seal_with(&key2, b"x").unwrap();
        assert_ne!(blob[39..63], blob2[39..63]);
        assert_eq!(open_with(&key, &blob2).unwrap(), b"x");
    }

    #[test]
    fn wrong_passphrase_and_tampering_fail() {
        let (blob, _) = seal(PASS, b"secret chart", KdfParams::insecure_for_tests()).unwrap();
        assert!(open("wrong passphrase!", &blob).is_err());
        let mut t = blob.clone();
        let last = t.len() - 1;
        t[last] ^= 1;
        assert!(open(PASS, &t).is_err());
        let mut h = blob.clone();
        h[12] ^= 1; // header is authenticated
        assert!(open(PASS, &h).is_err());
        assert!(open(PASS, b"garbage").is_err());
    }

    #[test]
    fn short_passphrase_rejected() {
        assert!(seal("short", b"x", KdfParams::insecure_for_tests()).is_err());
    }

    #[test]
    fn default_params_are_strong() {
        let d = KdfParams::default();
        assert!(d.memory_kib >= 19 * 1024 && d.iterations >= 2);
    }
}
