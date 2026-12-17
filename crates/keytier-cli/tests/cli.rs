//! End-to-end tests of the `keytier` binary.

use std::path::PathBuf;
use std::process::{Command, Output};

const PASS: &str = "correct horse battery staple";

fn keytier(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_keytier"))
        .args(args)
        .env("KEYTIER_PASSPHRASE", PASS)
        .env("KEYTIER_INSECURE_FAST_KDF", "1")
        .output()
        .expect("run keytier")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("keytier-cli-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn version_has_build_metadata() {
    let o = keytier(&["--version"]);
    assert!(o.status.success());
    let s = stdout(&o);
    assert!(s.starts_with(&format!("keytier {}", env!("CARGO_PKG_VERSION"))), "{s}");
    assert!(s.contains("(build "), "{s}");
}

#[test]
fn sample_check_lost_receipt_audit() {
    let dir = tmp("flow");
    let file = dir.join("demo.keytier");
    let f = file.to_str().unwrap();
    assert!(keytier(&["sample", f]).status.success());
    assert!(!keytier(&["sample", f]).status.success(), "refuses to overwrite");

    let check = keytier(&["check", f]);
    assert!(check.status.success(), "{}", stdout(&check));
    assert!(stdout(&check).contains("0 unintended"));

    let lost = keytier(&["lost", f, "A-1", "--apply", "1"]);
    assert!(lost.status.success(), "{}", stdout(&lost));
    assert!(stdout(&lost).contains("Applied:"));
    let again = keytier(&["lost", f, "A-1"]);
    assert!(stdout(&again).contains("Gap closed"), "{}", stdout(&again));

    let pdf = dir.join("receipt.pdf");
    let r = keytier(&["receipt", f, "B-1", "-o", pdf.to_str().unwrap()]);
    assert!(r.status.success(), "{}{}", stdout(&r), String::from_utf8_lossy(&r.stderr));
    let v = keytier(&["verify-receipt", pdf.to_str().unwrap(), "--register", f]);
    assert!(v.status.success(), "{}", stdout(&v));
    assert!(stdout(&v).contains("Valid receipt"));

    let mut bytes = std::fs::read(&pdf).unwrap();
    let at = bytes.windows(14).position(|w| w == b"KeytierPayload").unwrap() + 20;
    bytes[at] = if bytes[at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&pdf, bytes).unwrap();
    assert!(!keytier(&["verify-receipt", pdf.to_str().unwrap()]).status.success(), "tampered receipt rejected");

    let a = keytier(&["audit", f, "--verify"]);
    assert!(stdout(&a).contains("Audit chain intact"));

    let chart = dir.join("chart.pdf");
    assert!(keytier(&["chart", f, "--pdf", chart.to_str().unwrap()]).status.success());
    assert!(std::fs::read(&chart).unwrap().starts_with(b"%PDF"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn wrong_passphrase_fails_cleanly() {
    let dir = tmp("pass");
    let file = dir.join("x.keytier");
    let f = file.to_str().unwrap();
    assert!(keytier(&["sample", f]).status.success());
    let o = Command::new(env!("CARGO_BIN_EXE_keytier"))
        .args(["info", f])
        .env("KEYTIER_PASSPHRASE", "not the passphrase")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("wrong passphrase"));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn export_import_roundtrip() {
    let dir = tmp("json");
    let file = dir.join("a.keytier");
    let json = dir.join("a.json");
    let back = dir.join("b.keytier");
    assert!(keytier(&["sample", file.to_str().unwrap()]).status.success());
    assert!(keytier(&["export", file.to_str().unwrap(), "-o", json.to_str().unwrap(), "--redact"]).status.success());
    let text = std::fs::read_to_string(&json).unwrap();
    assert!(!text.contains("secretKey"));
    assert!(keytier(&["import", json.to_str().unwrap(), "-o", back.to_str().unwrap()]).status.success());
    assert!(stdout(&keytier(&["info", back.to_str().unwrap()])).contains("Cedar Hollow"));
    std::fs::remove_dir_all(dir).ok();
}
