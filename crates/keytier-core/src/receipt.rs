//! Signed key receipts.
//!
//! A receipt records who received which key copy and which doors it opens —
//! never the bitting. The receipt payload is serialised to JSON, signed with
//! the organisation's Ed25519 key (kept inside the encrypted vault) and
//! embedded in the PDF's document information next to the signature, so
//! `keytier verify-receipt` can prove the printout was issued by this
//! register and has not been altered. This is a Keytier signature, not an
//! Adobe/PAdES certificate signature.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use crate::audit;
use crate::check::copy_stamp;
use crate::model::{Project, SigningKeys};
use crate::pdf::{self, Document, Font, Rgb};
use crate::rng::os_random;
use crate::time::date_part;
use crate::{Error, Result};

/// Create a new Ed25519 key pair.
pub fn generate_keys() -> Result<SigningKeys> {
    let mut seed = [0u8; 32];
    os_random(&mut seed)?;
    let sk = SigningKey::from_bytes(&seed);
    seed.zeroize();
    let keys =
        SigningKeys { public_key: B64.encode(sk.verifying_key().to_bytes()), secret_key: B64.encode(sk.to_bytes()) };
    Ok(keys)
}

fn signing_key(keys: &SigningKeys) -> Result<SigningKey> {
    let mut raw = B64.decode(&keys.secret_key).map_err(|_| Error::Crypto("signing key is not base64".into()))?;
    let arr: [u8; 32] =
        raw.as_slice().try_into().map_err(|_| Error::Crypto("signing key has the wrong length".into()))?;
    raw.zeroize();
    Ok(SigningKey::from_bytes(&arr))
}

fn verifying_key(b64: &str) -> Result<VerifyingKey> {
    let raw = B64.decode(b64).map_err(|_| Error::Crypto("public key is not base64".into()))?;
    let arr: [u8; 32] =
        raw.as_slice().try_into().map_err(|_| Error::Crypto("public key has the wrong length".into()))?;
    VerifyingKey::from_bytes(&arr).map_err(|_| Error::Crypto("invalid public key".into()))
}

/// Human-checkable fingerprint of a public key, e.g. `3F9A 2B7C 11D0 …`.
pub fn fingerprint(public_b64: &str) -> String {
    let raw = B64.decode(public_b64).unwrap_or_default();
    let h = Sha256::digest(&raw);
    h[..10].chunks(2).map(|c| format!("{:02X}{:02X}", c[0], c[1])).collect::<Vec<_>>().join(" ")
}

/// What the holder signs for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPayload {
    pub v: u32,
    pub receipt_no: String,
    pub organization: String,
    pub project: String,
    pub issued_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_at: Option<String>,
    pub holder: String,
    pub holder_title: String,
    pub key_symbol: String,
    pub key_name: String,
    pub copy_stamp: String,
    pub doors: Vec<String>,
    pub terms: String,
    pub signer: String,
}

/// Payload plus signature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedReceipt {
    pub payload: ReceiptPayload,
    /// Exact signed bytes (base64 JSON).
    pub payload_b64: String,
    pub signature: String,
    pub public_key: String,
}

/// Outcome of verifying a receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Verification {
    pub valid: bool,
    /// Signed by the expected organisation key (when one was given).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trusted: Option<bool>,
    pub fingerprint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<ReceiptPayload>,
    pub message: String,
}

fn terms(org: &str) -> String {
    let org = if org.trim().is_empty() { "the organization" } else { org.trim() };
    format!(
        "This key remains the property of {org}. I will not copy, lend or leave it unattended. \
I will report a lost or stolen key immediately, and return it when I leave my position or when asked. \
I understand that a lost key may require locks to be rekeyed."
    )
}

/// Create (but do not store) a signed receipt for an issuance.
pub fn build(p: &Project, issuance_id: &str, receipt_no: &str) -> Result<SignedReceipt> {
    let keys = p.signing.as_ref().ok_or_else(|| Error::invalid("this register has no signing key"))?;
    let iss = p
        .issuances
        .iter()
        .find(|i| i.id == issuance_id)
        .ok_or_else(|| Error::not_found(format!("issuance {issuance_id}")))?;
    let copy = p.copy(&iss.copy_id).ok_or_else(|| Error::not_found("key copy"))?;
    let person = p.person(&iss.person_id).ok_or_else(|| Error::not_found("holder"))?;
    let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
    let node = sys.node(&copy.node_id).ok_or_else(|| Error::not_found("key"))?;
    let mut doors: Vec<String> = crate::check::doors_opened(p, &copy.bitting)
        .iter()
        .filter_map(|d| p.door(d))
        .map(|d| {
            let room = d.room_id.as_deref().and_then(|r| p.room(r)).map(|r| r.name.clone()).unwrap_or_default();
            if room.is_empty() || d.label().contains(&room) { d.label() } else { format!("{} ({room})", d.label()) }
        })
        .collect();
    doors.sort();
    let payload = ReceiptPayload {
        v: 1,
        receipt_no: receipt_no.to_string(),
        organization: p.meta.organization.clone(),
        project: p.meta.name.clone(),
        issued_at: iss.issued_at.clone(),
        due_at: iss.due_at.clone(),
        holder: person.name.clone(),
        holder_title: person.title.clone(),
        key_symbol: node.symbol.clone(),
        key_name: node.name.clone(),
        copy_stamp: copy_stamp(p, copy),
        doors,
        terms: terms(&p.meta.organization),
        signer: fingerprint(&keys.public_key),
    };
    let bytes = serde_json::to_vec(&payload)?;
    let sig = signing_key(keys)?.sign(&bytes);
    Ok(SignedReceipt {
        payload,
        payload_b64: B64.encode(&bytes),
        signature: B64.encode(sig.to_bytes()),
        public_key: keys.public_key.clone(),
    })
}

/// Verify a signed receipt, optionally against the expected public key.
pub fn verify(r: &SignedReceipt, expected_key: Option<&str>) -> Verification {
    let fp = fingerprint(&r.public_key);
    let fail = |m: &str| Verification {
        valid: false,
        trusted: None,
        fingerprint: fp.clone(),
        payload: None,
        message: m.into(),
    };
    let Ok(vk) = verifying_key(&r.public_key) else { return fail("invalid public key") };
    let Ok(bytes) = B64.decode(&r.payload_b64) else { return fail("payload is not base64") };
    let Ok(sig_raw) = B64.decode(&r.signature) else { return fail("signature is not base64") };
    let Ok(sig) = Signature::from_slice(&sig_raw) else { return fail("malformed signature") };
    if vk.verify(&bytes, &sig).is_err() {
        return fail("signature does not match — the receipt was altered or not issued by this key");
    }
    let Ok(payload) = serde_json::from_slice::<ReceiptPayload>(&bytes) else { return fail("payload is not a receipt") };
    let trusted = expected_key.map(|k| k == r.public_key);
    let message = match trusted {
        Some(false) => "Valid signature, but from a different register's key.".to_string(),
        _ => format!("Valid receipt {} for {} ({}).", payload.receipt_no, payload.holder, payload.copy_stamp),
    };
    Verification { valid: trusted != Some(false), trusted, fingerprint: fp, payload: Some(payload), message }
}

/// Extract and verify a receipt from PDF bytes.
pub fn verify_pdf(pdf_bytes: &[u8], expected_key: Option<&str>) -> Verification {
    let get = |k| pdf::read_info(pdf_bytes, k);
    match (get("KeytierPayload"), get("KeytierSignature"), get("KeytierPublicKey")) {
        (Some(payload_b64), Some(signature), Some(public_key)) => {
            let payload = B64.decode(&payload_b64).ok().and_then(|b| serde_json::from_slice::<ReceiptPayload>(&b).ok());
            match payload {
                Some(payload) => verify(&SignedReceipt { payload, payload_b64, signature, public_key }, expected_key),
                None => Verification {
                    valid: false,
                    trusted: None,
                    fingerprint: String::new(),
                    payload: None,
                    message: "embedded payload is unreadable".into(),
                },
            }
        }
        _ => Verification {
            valid: false,
            trusted: None,
            fingerprint: String::new(),
            payload: None,
            message: "no Keytier signature found in this PDF".into(),
        },
    }
}

const INK: Rgb = (0.07, 0.10, 0.17);
const MUTED: Rgb = (0.38, 0.42, 0.50);
const BRASS: Rgb = (0.79, 0.58, 0.20);
const NAVY: Rgb = (0.06, 0.11, 0.22);
const PAPER: Rgb = (0.96, 0.97, 0.98);

/// Render a signed receipt as PDF.
pub fn render(r: &SignedReceipt) -> Vec<u8> {
    let p = &r.payload;
    let mut doc = Document::new();
    doc.info("Title", &format!("Key receipt {} — {}", p.receipt_no, p.holder));
    doc.info("Subject", "Keytier key receipt");
    doc.info("KeytierPayload", &r.payload_b64);
    doc.info("KeytierSignature", &r.signature);
    doc.info("KeytierPublicKey", &r.public_key);
    let pg = doc.page();
    let (l, rgt) = (54.0, pdf::LETTER_W - 54.0);

    pg.fill_rect(0.0, 0.0, pdf::LETTER_W, 96.0, NAVY);
    pg.fill_rect(0.0, 96.0, pdf::LETTER_W, 4.0, BRASS);
    pg.text(l, 44.0, 11.0, Font::Bold, BRASS, "KEYTIER");
    pg.text(l, 72.0, 22.0, Font::Bold, (1.0, 1.0, 1.0), "Key receipt");
    let org = if p.organization.is_empty() { p.project.clone() } else { p.organization.clone() };
    pg.text_right(rgt, 44.0, 10.0, Font::Regular, (0.8, 0.84, 0.9), &org);
    pg.text_right(rgt, 72.0, 12.0, Font::Bold, (1.0, 1.0, 1.0), &format!("No. {}", p.receipt_no));

    let mut y = 140.0;
    let field = |pg: &mut pdf::Page, x: f64, y: f64, label: &str, value: &str| {
        pg.text(x, y, 8.0, Font::Bold, MUTED, &label.to_uppercase());
        pg.text(x, y + 16.0, 13.0, Font::Regular, INK, value);
    };
    field(pg, l, y, "Issued to", &p.holder);
    field(pg, 330.0, y, "Date issued", date_part(&p.issued_at));
    y += 44.0;
    field(pg, l, y, "Title / role", if p.holder_title.is_empty() { "—" } else { &p.holder_title });
    field(pg, 330.0, y, "Return by", p.due_at.as_deref().map(date_part).unwrap_or("When leaving the position"));

    y += 52.0;
    pg.fill_rect(l, y, rgt - l, 78.0, PAPER);
    pg.fill_rect(l, y, 5.0, 78.0, BRASS);
    pg.text(l + 22.0, y + 22.0, 8.0, Font::Bold, MUTED, "KEY");
    pg.text(l + 22.0, y + 56.0, 30.0, Font::Bold, INK, &p.copy_stamp);
    pg.text(250.0, y + 22.0, 8.0, Font::Bold, MUTED, "DESCRIPTION");
    let mut ky = y + 40.0;
    for line in pdf::wrap(&p.key_name, Font::Regular, 12.0, rgt - 270.0).into_iter().take(2) {
        pg.text(250.0, ky, 12.0, Font::Regular, INK, &line);
        ky += 15.0;
    }
    pg.text(
        250.0,
        y + 68.0,
        9.0,
        Font::Regular,
        MUTED,
        &format!("Key symbol {} · opens {} door(s)", p.key_symbol, p.doors.len()),
    );

    y += 106.0;
    pg.text(l, y, 8.0, Font::Bold, MUTED, "DOORS THIS KEY OPENS");
    y += 16.0;
    let col_w = (rgt - l) / 3.0;
    let max_rows = 14;
    let shown = p.doors.len().min(max_rows * 3 - usize::from(p.doors.len() > max_rows * 3));
    for (i, d) in p.doors.iter().take(shown).enumerate() {
        let (col, row) = (i / max_rows, i % max_rows);
        let mut t = d.clone();
        while pdf::text_width(&t, Font::Regular, 9.0) > col_w - 12.0 && t.len() > 4 {
            t.pop();
            t = format!("{}…", t.trim_end_matches('…'));
        }
        pg.text(l + col as f64 * col_w, y + row as f64 * 13.0, 9.0, Font::Regular, INK, &format!("• {t}"));
    }
    if shown < p.doors.len() {
        pg.text(
            l + 2.0 * col_w,
            y + (max_rows - 1) as f64 * 13.0,
            9.0,
            Font::Bold,
            INK,
            &format!("… and {} more", p.doors.len() - shown),
        );
    }
    let rows = shown.min(max_rows).max(1);
    y += rows as f64 * 13.0 + 18.0;

    pg.text(l, y, 8.0, Font::Bold, MUTED, "TERMS");
    y += 14.0;
    for line in pdf::wrap(&p.terms, Font::Regular, 9.5, rgt - l) {
        pg.text(l, y, 9.5, Font::Regular, INK, &line);
        y += 13.0;
    }

    y = y.max(560.0) + 30.0;
    pg.line(l, y, 300.0, y, 0.7, INK);
    pg.line(330.0, y, rgt, y, 0.7, INK);
    pg.text(l, y + 12.0, 8.0, Font::Regular, MUTED, "Holder signature");
    pg.text(330.0, y + 12.0, 8.0, Font::Regular, MUTED, "Issued by (name and signature)");

    let fy = 690.0;
    pg.fill_rect(l, fy, rgt - l, 62.0, PAPER);
    pg.text(l + 12.0, fy + 18.0, 8.0, Font::Bold, MUTED, "DIGITALLY SIGNED · ED25519");
    pg.text(l + 12.0, fy + 33.0, 9.0, Font::Regular, INK, &format!("Signer key fingerprint  {}", p.signer));
    let sig_short: String = r.signature.chars().take(44).collect();
    pg.text(l + 12.0, fy + 47.0, 8.0, Font::Mono, MUTED, &format!("sig {sig_short}…"));
    pg.text_right(rgt - 12.0, fy + 47.0, 8.0, Font::Regular, MUTED, "Verify: keytier verify-receipt <file.pdf>");
    pg.text(l, 772.0, 7.0, Font::Regular, MUTED, "This receipt never shows key cuts. Keep it with the key register.");
    doc.finish()
}

/// Sign a receipt for an issuance, record it, and return it with its PDF.
pub fn issue_receipt(p: &mut Project, issuance_id: &str, now: &str) -> Result<(SignedReceipt, Vec<u8>)> {
    let existing = p.issuances.iter().find(|i| i.id == issuance_id).and_then(|i| i.receipt_no.clone());
    let receipt_no = match existing {
        Some(n) => n,
        None => {
            let seq = p.issuances.iter().filter(|i| i.receipt_no.is_some()).count() + 1;
            format!("KT-{}-{seq:04}", date_part(now).replace('-', ""))
        }
    };
    let signed = build(p, issuance_id, &receipt_no)?;
    let pdf = render(&signed);
    if let Some(i) = p.issuances.iter_mut().find(|i| i.id == issuance_id) {
        i.receipt_no = Some(receipt_no.clone());
        i.receipt_sig = Some(signed.signature.clone());
    }
    audit::append(
        p,
        now,
        "receipt",
        &signed.payload.copy_stamp,
        &format!("receipt {receipt_no} signed for {}", signed.payload.holder),
    );
    Ok((signed, pdf))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::propose;
    use crate::model::GenParams;
    use crate::{register, sample};

    fn issued() -> (Project, String) {
        let mut p = sample::building("2026-12-17T10:00:00Z");
        p.signing = Some(generate_keys().unwrap());
        let prop = propose(&p, &GenParams { seed: 2, ..Default::default() }, None, "t").unwrap();
        register::adopt(&mut p, prop, "t").unwrap();
        let node = p.system.as_ref().unwrap().nodes[2].id.clone();
        let c = register::cut(&mut p, &node, 1, "t").unwrap();
        let person = p.people[0].id.clone();
        let i = register::issue(&mut p, &c[0], &person, "2026-12-17T10:00:00Z", None).unwrap();
        (p, i)
    }

    #[test]
    fn sign_render_verify() {
        let (mut p, i) = issued();
        let (signed, pdf) = issue_receipt(&mut p, &i, "2026-12-17T10:00:00Z").unwrap();
        assert!(signed.payload.receipt_no.starts_with("KT-20261217-"));
        assert!(!signed.payload.doors.is_empty());
        let key = p.signing.as_ref().unwrap().public_key.clone();
        let v = verify_pdf(&pdf, Some(&key));
        assert!(v.valid, "{}", v.message);
        assert_eq!(v.trusted, Some(true));
        assert_eq!(v.payload.unwrap().holder, p.people[0].name);
        // bitting never appears
        let bitting = p.copies[0].bitting.to_string();
        assert!(!String::from_utf8_lossy(&pdf).contains(&format!("({bitting})")));
        assert!(serde_json::to_string(&signed.payload).unwrap().find(&bitting).is_none());
    }

    #[test]
    fn tampering_and_foreign_keys_detected() {
        let (mut p, i) = issued();
        let (mut signed, _) = issue_receipt(&mut p, &i, "t").unwrap();
        let other = generate_keys().unwrap();
        assert_eq!(verify(&signed, Some(&other.public_key)).trusted, Some(false));
        let mut forged = signed.payload.clone();
        forged.holder = "Mallory".into();
        signed.payload_b64 = B64.encode(serde_json::to_vec(&forged).unwrap());
        assert!(!verify(&signed, None).valid);
        assert!(!verify_pdf(b"%PDF-1.7 nothing", None).valid);
    }

    #[test]
    fn fingerprint_format() {
        let k = generate_keys().unwrap();
        let f = fingerprint(&k.public_key);
        assert_eq!(f.len(), 24);
        assert_eq!(f.split(' ').count(), 5);
    }
}
