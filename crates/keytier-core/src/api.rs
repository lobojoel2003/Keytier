//! JSON command interface shared by the desktop app (Tauri), the WebAssembly
//! build and the CLI: `dispatch("method", {...})` → JSON.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::model::{GenParams, Project};
use crate::profile::Profile;
use crate::{Error, Result, audit, chart, check, generate, lost, receipt, register, sample, vault};

fn arg<T: DeserializeOwned>(v: &Value, key: &str) -> Result<T> {
    let field = v.get(key).cloned().unwrap_or(Value::Null);
    serde_json::from_value(field).map_err(|e| Error::invalid(format!("argument `{key}`: {e}")))
}

fn opt<T: DeserializeOwned>(v: &Value, key: &str) -> Result<Option<T>> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(x) => {
            serde_json::from_value(x.clone()).map(Some).map_err(|e| Error::invalid(format!("argument `{key}`: {e}")))
        }
    }
}

fn project(v: &Value) -> Result<Project> {
    arg(v, "project")
}

fn now(v: &Value) -> Result<String> {
    let n: String = arg(v, "now")?;
    if n.is_empty() {
        return Err(Error::invalid("argument `now` is empty"));
    }
    Ok(n)
}

fn with_project(p: &Project, extra: Value) -> Result<Value> {
    let mut out = json!({ "project": p });
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
    Ok(out)
}

/// Run a command. Every method takes and returns JSON.
pub fn dispatch(method: &str, input: Value) -> Result<Value> {
    let v = &input;
    let out = match method {
        "version" => json!({ "version": env!("CARGO_PKG_VERSION"), "format": crate::model::FORMAT_VERSION }),
        "profiles" => serde_json::to_value(crate::profile::builtin_profiles())?,
        "sample" => serde_json::to_value(sample::demo(&now(v)?)?)?,
        "sampleBuilding" => serde_json::to_value(sample::building(&now(v)?))?,
        "new" => {
            let name: String = arg(v, "name")?;
            let org: String = opt(v, "organization")?.unwrap_or_default();
            let mut p =
                Project::new(if name.trim().is_empty() { "Untitled site" } else { name.trim() }, org.trim(), &now(v)?);
            p.floors.push(crate::model::Floor {
                id: crate::rng::new_id("f")?,
                name: "Floor 1".into(),
                building: "Main".into(),
                level: 1,
                width: 120.0,
                height: 80.0,
            });
            p.signing = Some(receipt::generate_keys()?);
            let name = p.meta.name.clone();
            audit::append(&mut p, &now(v)?, "created", &name, "register created");
            serde_json::to_value(p)?
        }
        "propose" => {
            let p = project(v)?;
            let params: GenParams = opt(v, "params")?.unwrap_or_default();
            let custom: Option<Profile> = opt(v, "profile")?;
            serde_json::to_value(generate::propose(&p, &params, custom, &now(v)?)?)?
        }
        "adopt" => {
            let mut p = project(v)?;
            register::adopt(&mut p, arg(v, "proposal")?, &now(v)?)?;
            with_project(&p, json!({}))?
        }
        "check" => serde_json::to_value(check::check(&project(v)?, &now(v).unwrap_or_default()))?,
        "kba" => serde_json::to_value(chart::kba(&project(v)?)?)?,
        "pinning" => serde_json::to_value(chart::pinning(&project(v)?)?)?,
        "access" => {
            // Doors each key opens, from the real pinning.
            let p = project(v)?;
            let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
            let mut map = serde_json::Map::new();
            for n in &sys.nodes {
                map.insert(n.id.clone(), json!(lost::doors_for_bitting(sys, &n.bitting)));
            }
            Value::Object(map)
        }
        "doorAccess" => {
            let p = project(v)?;
            let door: String = arg(v, "doorId")?;
            let sys = p.system.as_ref().ok_or_else(|| Error::invalid("no key system"))?;
            let Some(cyl) = sys.cylinder(&door) else { return Ok(json!({ "keys": [], "people": [] })) };
            let masks = crate::shear::shear_masks(sys, cyl);
            let intended = sys.intended(cyl);
            let keys: Vec<Value> = sys
                .nodes
                .iter()
                .filter(|n| crate::shear::operates(&masks, &n.bitting))
                .map(|n| json!({ "nodeId": n.id, "symbol": n.symbol, "name": n.name, "intended": intended.contains(&n.id) }))
                .collect();
            let people: Vec<Value> = p
                .copies
                .iter()
                .filter(|c| c.status.exists() && crate::shear::operates(&masks, &c.bitting))
                .map(|c| {
                    let holder = c.holder_id.as_deref().and_then(|h| p.person(h)).map(|x| x.name.clone());
                    json!({ "copyId": c.id, "stamp": check::copy_stamp(&p, c), "status": c.status, "holder": holder })
                })
                .collect();
            json!({ "keys": keys, "people": people, "pins": crate::shear::pin_stacks(sys, cyl) })
        }
        "exposure" => serde_json::to_value(lost::exposure(&project(v)?, &arg::<String>(v, "copyId")?)?)?,
        "rekeyPlans" => serde_json::to_value(lost::plans(&project(v)?, &arg::<String>(v, "copyId")?)?)?,
        "applyRekey" => {
            let mut p = project(v)?;
            let plan = lost::apply(&mut p, &arg::<String>(v, "copyId")?, &arg::<String>(v, "planId")?, &now(v)?)?;
            with_project(&p, json!({ "plan": plan }))?
        }
        "cut" => {
            let mut p = project(v)?;
            let count: u32 = opt(v, "count")?.unwrap_or(1);
            let ids = register::cut(&mut p, &arg::<String>(v, "nodeId")?, count, &now(v)?)?;
            with_project(&p, json!({ "ids": ids }))?
        }
        "issue" => {
            let mut p = project(v)?;
            let id = register::issue(
                &mut p,
                &arg::<String>(v, "copyId")?,
                &arg::<String>(v, "personId")?,
                &now(v)?,
                opt(v, "due")?,
            )?;
            with_project(&p, json!({ "issuanceId": id }))?
        }
        "return" | "markFound" | "destroy" | "recut" => {
            let mut p = project(v)?;
            let copy: String = arg(v, "copyId")?;
            let n = now(v)?;
            match method {
                "return" => register::return_copy(&mut p, &copy, &n)?,
                "markFound" => register::mark_found(&mut p, &copy, &n)?,
                "destroy" => register::destroy(&mut p, &copy, &n)?,
                _ => register::recut(&mut p, &copy, &n)?,
            }
            with_project(&p, json!({}))?
        }
        "markMissing" => {
            let mut p = project(v)?;
            let stolen: bool = opt(v, "stolen")?.unwrap_or(false);
            let note: String = opt(v, "note")?.unwrap_or_default();
            register::mark_missing(&mut p, &arg::<String>(v, "copyId")?, stolen, &note, &now(v)?)?;
            with_project(&p, json!({}))?
        }
        "keyDoor" => {
            let mut p = project(v)?;
            register::key_door(&mut p, &arg::<String>(v, "doorId")?, &arg::<String>(v, "nodeId")?, &now(v)?)?;
            with_project(&p, json!({}))?
        }
        "addKey" => {
            let mut p = project(v)?;
            let name: String = opt(v, "name")?.unwrap_or_else(|| "New key".into());
            let id = register::add_key(&mut p, &arg::<String>(v, "parentId")?, &name, &now(v)?)?;
            with_project(&p, json!({ "id": id }))?
        }
        "prune" => {
            let mut p = project(v)?;
            register::prune(&mut p);
            with_project(&p, json!({}))?
        }
        "receipt" => {
            let mut p = project(v)?;
            let (signed, pdf) = receipt::issue_receipt(&mut p, &arg::<String>(v, "issuanceId")?, &now(v)?)?;
            with_project(&p, json!({ "receipt": signed, "pdf": B64.encode(pdf) }))?
        }
        "verifyReceipt" => {
            let data: String = arg(v, "pdf")?;
            let bytes = B64.decode(data.as_bytes()).map_err(|_| Error::invalid("pdf is not base64"))?;
            let expected: Option<String> = opt(v, "expectedKey")?;
            serde_json::to_value(receipt::verify_pdf(&bytes, expected.as_deref()))?
        }
        "fingerprint" => json!(receipt::fingerprint(&arg::<String>(v, "publicKey")?)),
        "chartPdf" => json!({ "pdf": B64.encode(chart::chart_pdf(&project(v)?, &now(v)?)?) }),
        "keysCsv" => json!({ "csv": chart::keys_csv(&project(v)?)? }),
        "pinningCsv" => json!({ "csv": chart::pinning_csv(&project(v)?)? }),
        "auditVerify" => serde_json::to_value(audit::verify(&project(v)?.audit))?,
        "auditAppend" => {
            let mut p = project(v)?;
            let action: String = arg(v, "action")?;
            let subject: String = opt(v, "subject")?.unwrap_or_default();
            let detail: String = opt(v, "detail")?.unwrap_or_default();
            audit::append(&mut p, &now(v)?, &action, &subject, &detail);
            with_project(&p, json!({}))?
        }
        "redact" => {
            let mut p = project(v)?;
            p.signing = None;
            serde_json::to_value(p)?
        }
        "vaultSeal" => {
            let p = project(v)?;
            let pass: String = arg(v, "passphrase")?;
            let json = serde_json::to_vec(&p)?;
            let (blob, _) = vault::seal(&pass, &json, vault::KdfParams::default())?;
            json!({ "data": B64.encode(blob) })
        }
        "vaultOpen" => {
            let data: String = arg(v, "data")?;
            let pass: String = arg(v, "passphrase")?;
            let bytes = B64.decode(data.as_bytes()).map_err(|_| Error::invalid("data is not base64"))?;
            let (json, _) = vault::open(&pass, &bytes)?;
            let p: Project = serde_json::from_slice(&json)?;
            serde_json::to_value(migrate(p)?)?
        }
        other => return Err(Error::invalid(format!("unknown method `{other}`"))),
    };
    Ok(out)
}

/// Upgrade older documents to the current schema.
pub fn migrate(p: Project) -> Result<Project> {
    if p.format > crate::model::FORMAT_VERSION {
        return Err(Error::Format(format!(
            "this file was written by a newer Keytier (format {}); please update",
            p.format
        )));
    }
    Ok(p)
}

/// Dispatch with string input/output, for FFI boundaries. Errors come back as
/// `{"error": "..."}`.
pub fn dispatch_str(method: &str, input: &str) -> String {
    let parsed = if input.trim().is_empty() { Ok(Value::Null) } else { serde_json::from_str(input) };
    let res = parsed.map_err(Error::from).and_then(|v| dispatch(method, v));
    match res {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "error": e.to_string() }).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-17T09:00:00Z";

    #[test]
    fn end_to_end_through_json() {
        let p = dispatch("sample", json!({ "now": NOW })).unwrap();
        let report = dispatch("check", json!({ "project": p, "now": NOW })).unwrap();
        assert_eq!(report["issues"].as_array().unwrap().iter().filter(|i| i["severity"] == "error").count(), 0);

        let proj: Project = serde_json::from_value(p.clone()).unwrap();
        let copy = proj.copies.iter().find(|c| c.holder_id.is_some()).unwrap().id.clone();
        let r = dispatch("markMissing", json!({ "project": p, "copyId": copy, "now": NOW, "stolen": false })).unwrap();
        let p2 = r["project"].clone();
        let plans = dispatch("rekeyPlans", json!({ "project": p2, "copyId": copy })).unwrap();
        let plan_id = plans[0]["id"].as_str().unwrap().to_string();
        let applied =
            dispatch("applyRekey", json!({ "project": p2, "copyId": copy, "planId": plan_id, "now": NOW })).unwrap();
        let exp = dispatch("exposure", json!({ "project": applied["project"], "copyId": copy })).unwrap();
        assert!(exp["doors"].as_array().unwrap().is_empty());
        let v = dispatch("auditVerify", json!({ "project": applied["project"] })).unwrap();
        assert_eq!(v["ok"], true);
    }

    #[test]
    fn receipts_and_vault_through_json() {
        let p = dispatch("sample", json!({ "now": NOW })).unwrap();
        let proj: Project = serde_json::from_value(p.clone()).unwrap();
        let iss = proj.issuances[0].id.clone();
        let r = dispatch("receipt", json!({ "project": p, "issuanceId": iss, "now": NOW })).unwrap();
        let v = dispatch("verifyReceipt", json!({ "pdf": r["pdf"], "expectedKey": proj.signing.unwrap().public_key }))
            .unwrap();
        assert_eq!(v["valid"], true);
        let redacted = dispatch("redact", json!({ "project": p })).unwrap();
        assert!(redacted.get("signing").is_none());
    }

    #[test]
    fn errors_are_reported() {
        let s = dispatch_str("nope", "{}");
        assert!(s.contains("unknown method"));
        let s = dispatch_str("check", "not json");
        assert!(s.contains("error"));
        let s = dispatch_str("version", "");
        assert!(s.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn new_project_has_floor_and_keys() {
        let p = dispatch("new", json!({ "name": "Annex", "now": NOW })).unwrap();
        assert_eq!(p["floors"].as_array().unwrap().len(), 1);
        assert!(p["signing"]["publicKey"].is_string());
        assert_eq!(p["audit"].as_array().unwrap().len(), 1);
    }
}
