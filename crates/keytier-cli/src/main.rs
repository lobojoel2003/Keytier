//! `keytier` — master key planning and key register on the command line.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use keytier_core::check::{Severity, copy_stamp};
use keytier_core::model::{GenParams, Project};
use keytier_core::vault::{self, KdfParams, VaultKey};
use keytier_core::{Error, audit, chart, check, generate, lost, profile, receipt, register, sample};

const LONG_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (build ",
    env!("KEYTIER_BUILD_NUMBER"),
    ", ",
    env!("KEYTIER_COMMIT"),
    ", ",
    env!("KEYTIER_BUILD_DATE"),
    ")"
);

#[derive(Parser)]
#[command(name = "keytier", version = LONG_VERSION, about = "Plan master key systems and keep the key register", long_about = None)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create the fictional sample school as an encrypted register
    Sample { out: PathBuf },
    /// Create an empty encrypted register
    New {
        out: PathBuf,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "")]
        org: String,
    },
    /// Summarise a register
    Info { file: PathBuf },
    /// List built-in depth profiles
    Profiles,
    /// Propose key tiers and bittings from the building and roles
    Propose {
        file: PathBuf,
        #[arg(long, default_value = "schlage-classic")]
        profile: String,
        #[arg(long)]
        pins: Option<u8>,
        /// Generator seed (0 = random)
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// Spare slots per tier, 0.5 = 50 %
        #[arg(long, default_value_t = 0.5)]
        headroom: f64,
        /// Adopt the proposal and save the register
        #[arg(long)]
        write: bool,
    },
    /// Check depth rules, cross-keying, coverage and register hygiene (exit 1 on errors)
    Check {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Export the pinning chart (confidential)
    Chart {
        file: PathBuf,
        #[arg(long)]
        pdf: Option<PathBuf>,
        #[arg(long)]
        csv: Option<PathBuf>,
        #[arg(long)]
        keys_csv: Option<PathBuf>,
    },
    /// Report a key copy lost and show the smallest rekey that closes the gap
    Lost {
        file: PathBuf,
        /// Copy stamp, e.g. AA1-2
        stamp: String,
        #[arg(long)]
        stolen: bool,
        /// Apply plan number N from the list
        #[arg(long)]
        apply: Option<usize>,
    },
    /// Sign a PDF receipt for the open issuance of a copy
    Receipt {
        file: PathBuf,
        stamp: String,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Verify a signed receipt PDF
    VerifyReceipt {
        pdf: PathBuf,
        /// Expected signer: a register file (prompts for its passphrase)
        #[arg(long)]
        register: Option<PathBuf>,
        /// Expected signer public key (base64)
        #[arg(long)]
        key: Option<String>,
    },
    /// Print or verify the hash-chained audit log
    Audit {
        file: PathBuf,
        #[arg(long)]
        verify: bool,
    },
    /// Decrypt a register to JSON (keep the output safe)
    Export {
        file: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        /// Drop the receipt signing key
        #[arg(long)]
        redact: bool,
    },
    /// Encrypt a JSON project into a register
    Import {
        json: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
    },
}

fn now() -> String {
    let secs =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    keytier_core::time::rfc3339(secs)
}

type Res<T> = std::result::Result<T, String>;

fn e(err: Error) -> String {
    err.to_string()
}

fn passphrase(prompt: &str, confirm: bool) -> Res<String> {
    if let Ok(p) = std::env::var("KEYTIER_PASSPHRASE") {
        return Ok(p);
    }
    if !std::io::stdin().is_terminal() {
        return Err("set KEYTIER_PASSPHRASE or run in a terminal".into());
    }
    let p = rpassword::prompt_password(prompt).map_err(|x| x.to_string())?;
    if confirm && rpassword::prompt_password("Repeat passphrase: ").map_err(|x| x.to_string())? != p {
        return Err("passphrases do not match".into());
    }
    Ok(p)
}

fn kdf() -> KdfParams {
    // Tests can opt into cheap derivation; never use in production.
    if std::env::var("KEYTIER_INSECURE_FAST_KDF").as_deref() == Ok("1") {
        KdfParams::insecure_for_tests()
    } else {
        KdfParams::default()
    }
}

fn open(path: &Path) -> Res<(Project, VaultKey)> {
    let data = std::fs::read(path).map_err(|x| format!("{}: {x}", path.display()))?;
    let pass = passphrase(&format!("Passphrase for {}: ", path.display()), false)?;
    let (json, key) = vault::open(&pass, &data).map_err(e)?;
    let p: Project = serde_json::from_slice(&json).map_err(|x| x.to_string())?;
    Ok((keytier_core::api::migrate(p).map_err(e)?, key))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Res<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|x| format!("{}: {x}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|x| format!("{}: {x}", path.display()))
}

fn save(path: &Path, p: &Project, key: &VaultKey) -> Res<()> {
    let json = serde_json::to_vec(p).map_err(|x| x.to_string())?;
    write_atomic(path, &vault::seal_with(key, &json).map_err(e)?)
}

fn create(path: &Path, p: &Project) -> Res<()> {
    if path.exists() {
        return Err(format!("{} already exists", path.display()));
    }
    let pass = passphrase("New passphrase (10+ characters): ", true)?;
    let json = serde_json::to_vec(p).map_err(|x| x.to_string())?;
    let (blob, _) = vault::seal(&pass, &json, kdf()).map_err(e)?;
    write_atomic(path, &blob)
}

fn find_copy(p: &Project, stamp: &str) -> Res<String> {
    p.copies
        .iter()
        .find(|c| copy_stamp(p, c).eq_ignore_ascii_case(stamp))
        .map(|c| c.id.clone())
        .ok_or_else(|| format!("no key copy stamped {stamp}"))
}

fn door_name(p: &Project, id: &str) -> String {
    p.door(id).map(|d| d.label()).unwrap_or_else(|| id.to_string())
}

fn run(cli: Cli) -> Res<ExitCode> {
    match cli.cmd {
        Cmd::Sample { out } => {
            create(&out, &sample::demo(&now()).map_err(e)?)?;
            println!("Created {} (fictional sample school).", out.display());
        }
        Cmd::New { out, name, org } => {
            let v = keytier_core::api::dispatch(
                "new",
                serde_json::json!({ "name": name, "organization": org, "now": now() }),
            )
            .map_err(e)?;
            let p: Project = serde_json::from_value(v).map_err(|x| x.to_string())?;
            create(&out, &p)?;
            println!("Created {}.", out.display());
        }
        Cmd::Profiles => {
            for p in profile::builtin_profiles() {
                println!(
                    "{:<16} {:<38} pins {}–{}  depths {}–{}  MACS {}  step {}",
                    p.id, p.name, p.min_pins, p.max_pins, p.min_depth, p.max_depth, p.macs, p.step
                );
            }
        }
        Cmd::Info { file } => {
            let (p, _) = open(&file)?;
            println!("{} — {}", p.meta.name, p.meta.organization);
            println!(
                "{} floors · {} rooms · {} doors · {} roles · {} people",
                p.floors.len(),
                p.rooms.len(),
                p.doors.len(),
                p.roles.len(),
                p.people.len()
            );
            match &p.system {
                Some(s) => println!(
                    "Key system: {} · {} chambers · {} keys · {} cylinders · {} tiers · revision {}",
                    s.profile.name,
                    s.params.pins,
                    s.nodes.len(),
                    s.cylinders.len(),
                    s.levels.len() + 1,
                    s.revision
                ),
                None => println!("Key system: none yet (run `keytier propose --write`)"),
            }
            let r = check::check(&p, &now());
            println!(
                "{} copies issued · {} missing · {} audit entries",
                r.stats.copies_out,
                r.stats.copies_missing,
                p.audit.len()
            );
            if let Some(k) = &p.signing {
                println!("Receipt signer fingerprint: {}", receipt::fingerprint(&k.public_key));
            }
        }
        Cmd::Propose { file, profile, pins, seed, headroom, write } => {
            let (mut p, key) = open(&file)?;
            let prof = profile::builtin(&profile)
                .ok_or_else(|| format!("unknown profile {profile}; see `keytier profiles`"))?;
            let params =
                GenParams { profile_id: profile, pins: pins.unwrap_or(prof.pins), headroom, seed, max_levels: 4 };
            let prop = generate::propose(&p, &params, None, &now()).map_err(e)?;
            let sys = &prop.system;
            println!("{} · {} chambers · seed {}", sys.profile.name, sys.params.pins, sys.params.seed);
            for (i, l) in sys.levels.iter().enumerate() {
                let chambers: Vec<String> = l.positions.iter().map(|c| (c + 1).to_string()).collect();
                println!(
                    "  tier {}  {:<32} chambers {:<8} uses {}/{}",
                    i + 2,
                    l.name,
                    chambers.join(","),
                    l.used,
                    l.capacity
                );
            }
            for n in &sys.nodes {
                println!("{}{:<8} {}", "  ".repeat(n.level as usize), n.symbol, n.name);
            }
            for note in &prop.notes {
                println!("• {note}");
            }
            if write {
                register::adopt(&mut p, prop, &now()).map_err(e)?;
                save(&file, &p, &key)?;
                println!("Adopted and saved.");
            } else {
                println!("(dry run — add --write to adopt)");
            }
        }
        Cmd::Check { file, json } => {
            let (p, _) = open(&file)?;
            let r = check::check(&p, &now());
            if json {
                println!("{}", serde_json::to_string_pretty(&r).map_err(|x| x.to_string())?);
            } else {
                println!(
                    "{} keys × {} cylinders: {} pairs checked, {} unintended",
                    r.stats.keys, r.stats.cylinders, r.stats.pairs_checked, r.stats.unintended
                );
                for i in &r.issues {
                    let tag = match i.severity {
                        Severity::Error => "ERROR",
                        Severity::Warning => "WARN ",
                        Severity::Info => "info ",
                    };
                    println!("{tag} {} — {}", i.title, i.detail);
                }
                if r.issues.is_empty() {
                    println!("No issues.");
                }
            }
            if r.count(Severity::Error) > 0 {
                return Ok(ExitCode::from(1));
            }
        }
        Cmd::Chart { file, pdf, csv, keys_csv } => {
            let (p, _) = open(&file)?;
            if pdf.is_none() && csv.is_none() && keys_csv.is_none() {
                print!("{}", chart::pinning_csv(&p).map_err(e)?);
            }
            if let Some(out) = pdf {
                write_atomic(&out, &chart::chart_pdf(&p, &now()).map_err(e)?)?;
                eprintln!("Wrote {} — confidential: it contains bittings.", out.display());
            }
            if let Some(out) = csv {
                write_atomic(&out, chart::pinning_csv(&p).map_err(e)?.as_bytes())?;
                eprintln!("Wrote {}.", out.display());
            }
            if let Some(out) = keys_csv {
                write_atomic(&out, chart::keys_csv(&p).map_err(e)?.as_bytes())?;
                eprintln!("Wrote {}.", out.display());
            }
        }
        Cmd::Lost { file, stamp, stolen, apply } => {
            let (mut p, key) = open(&file)?;
            let copy = find_copy(&p, &stamp)?;
            let missing = p.copy(&copy).is_some_and(|c| c.status.is_missing());
            if !missing {
                register::mark_missing(&mut p, &copy, stolen, "", &now()).map_err(e)?;
                save(&file, &p, &key)?;
                println!("{stamp} recorded as {}.", if stolen { "stolen" } else { "lost" });
            }
            let exp = lost::exposure(&p, &copy).map_err(e)?;
            if exp.doors.is_empty() {
                println!("{stamp} opens no door any more. Gap closed.");
                return Ok(ExitCode::SUCCESS);
            }
            let names: Vec<String> = exp.doors.iter().map(|d| door_name(&p, d)).collect();
            println!("{stamp} opens {} door(s): {}", exp.doors.len(), names.join(", "));
            let plans = lost::plans(&p, &copy).map_err(e)?;
            for (i, plan) in plans.iter().enumerate() {
                println!("  [{}] {} — {} est. {} {:.2}", i + 1, plan.title, plan.summary, plan.currency, plan.cost);
            }
            if let Some(n) = apply {
                let plan = plans.get(n.wrapping_sub(1)).ok_or("no such plan")?;
                let applied = lost::apply(&mut p, &copy, &plan.id, &now()).map_err(e)?;
                save(&file, &p, &key)?;
                println!("Applied: {}", applied.title);
                for c in &applied.cylinders {
                    println!("  {} chamber {}: {:?} → {:?}", door_name(&p, &c.door_id), c.chamber, c.before, c.after);
                }
                for k in &applied.keys {
                    println!("  recut {} {} → {}", k.symbol, k.before, k.after);
                }
            }
        }
        Cmd::Receipt { file, stamp, out } => {
            let (mut p, key) = open(&file)?;
            let copy = find_copy(&p, &stamp)?;
            let iss = p
                .issuances
                .iter()
                .rev()
                .find(|i| i.copy_id == copy && i.returned_at.is_none())
                .map(|i| i.id.clone())
                .ok_or_else(|| format!("{stamp} is not currently issued"))?;
            let (signed, pdf) = receipt::issue_receipt(&mut p, &iss, &now()).map_err(e)?;
            write_atomic(&out, &pdf)?;
            save(&file, &p, &key)?;
            println!("Wrote receipt {} for {} to {}.", signed.payload.receipt_no, signed.payload.holder, out.display());
        }
        Cmd::VerifyReceipt { pdf, register, key } => {
            let bytes = std::fs::read(&pdf).map_err(|x| format!("{}: {x}", pdf.display()))?;
            let expected = match (register, key) {
                (Some(r), _) => open(&r)?.0.signing.map(|k| k.public_key),
                (None, Some(k)) => Some(k),
                _ => None,
            };
            let v = receipt::verify_pdf(&bytes, expected.as_deref());
            println!("{}", v.message);
            println!("Signer fingerprint: {}", v.fingerprint);
            if let Some(pl) = &v.payload {
                println!(
                    "Receipt {} · {} · {} · issued {} · {} door(s)",
                    pl.receipt_no,
                    pl.holder,
                    pl.copy_stamp,
                    pl.issued_at,
                    pl.doors.len()
                );
            }
            if !v.valid {
                return Ok(ExitCode::from(1));
            }
        }
        Cmd::Audit { file, verify } => {
            let (p, _) = open(&file)?;
            let v = audit::verify(&p.audit);
            if !verify {
                for a in &p.audit {
                    println!("{:>5}  {}  {:<16} {:<14} {}", a.seq, a.at, a.action, a.subject, a.detail);
                }
            }
            if v.ok {
                println!("Audit chain intact: {} entries, head {}", v.entries, &v.head[..16]);
            } else {
                println!("AUDIT CHAIN BROKEN at entry {}", v.broken_at.unwrap_or(0));
                return Ok(ExitCode::from(1));
            }
        }
        Cmd::Export { file, out, redact } => {
            let (mut p, _) = open(&file)?;
            if redact {
                p.signing = None;
            }
            write_atomic(&out, &serde_json::to_vec_pretty(&p).map_err(|x| x.to_string())?)?;
            eprintln!("Wrote {} UNENCRYPTED. Store it securely and delete it when done.", out.display());
        }
        Cmd::Import { json, out } => {
            let data = std::fs::read(&json).map_err(|x| format!("{}: {x}", json.display()))?;
            let mut p: Project = serde_json::from_slice(&data).map_err(|x| x.to_string())?;
            p = keytier_core::api::migrate(p).map_err(e)?;
            if p.signing.is_none() {
                p.signing = Some(receipt::generate_keys().map_err(e)?);
            }
            create(&out, &p)?;
            println!("Created {}.", out.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("keytier: {msg}");
            ExitCode::from(2)
        }
    }
}
