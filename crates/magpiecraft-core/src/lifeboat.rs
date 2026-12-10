//! 3-2-1 backup planner via LifeboatCraft (Tier 5 chunk 22 glue).
//!
//! Pure plan builder: validates its inputs and emits the ordered LifeboatCraft
//! MCP calls that realise a 3-2-1 layout (local repo, NAS repo, cloud repo).
//! It never executes anything, never touches the network, and never writes:
//! the only filesystem contact is checking that the library directory exists.
//! Execution belongs to the caller (an agent driving LifeboatCraft's MCP
//! server), which must confirm every mutating step per LifeboatCraft's
//! own safety model. Contract: lifeboatcraft/docs/MCP_CONTRACT.md.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

fn hostile(what: &str) -> String {
    std::format!("lifeboat321: hostile input ({what})")
}

/// Split `KEY=value` backend options. Mirrors the shape LifeboatCraft accepts
/// as `opts`; rejected here so a typo fails at plan time, not mid-restore.
pub fn parse_opts(raw: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    if raw.len() > 32 {
        return Err(hostile("more than 32 backend options"));
    }
    for r in raw {
        let Some((k, v)) = r.split_once('=') else {
            return Err(hostile("backend opt must be KEY=value"));
        };
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() || k.len() > 128 || v.len() > 1024 {
            return Err(hostile("backend opt key/value out of range"));
        }
        out.insert(k.to_string(), v.to_string());
    }
    Ok(out)
}

fn check_repo(label: &str, repo: &str) -> Result<(), String> {
    let t = repo.trim();
    if t.is_empty() || t.len() > 1024 {
        return Err(hostile("repository location must be 1..=1024 chars"));
    }
    if t.chars().any(|c| c.is_control()) {
        return Err(hostile("repository location contains control chars"));
    }
    let _ = label;
    Ok(())
}

fn is_url(repo: &str) -> bool {
    repo.starts_with("opendal:") || repo.starts_with("rclone:") || repo.starts_with("rest:")
}

fn check_cloud(repo: &str) -> Result<(), String> {
    check_repo("cloud", repo)?;
    if !is_url(repo) {
        return Err(hostile(
            "cloud copy must be a backend URL (opendal:|rclone:|rest:); local paths and UNC are copy 1/2, not copy 3",
        ));
    }
    Ok(())
}

fn call(tool: &str, args: serde_json::Value) -> Value {
    json!({"tool": tool, "args": args, "confirm": true})
}

fn check_call(
    tool: &str,
    repo: &str,
    password_env: &str,
    opts: &BTreeMap<String, String>,
) -> Value {
    let mut args = serde_json::Map::new();
    args.insert("repo".to_string(), Value::String(repo.to_string()));
    args.insert(
        "password_env".to_string(),
        Value::String(password_env.to_string()),
    );
    if !opts.is_empty() {
        args.insert(
            "opts".to_string(),
            serde_json::to_value(opts).unwrap_or(Value::Null),
        );
    }
    json!({"tool": tool, "args": Value::Object(args), "confirm": false})
}

/// Build the 3-2-1 plan for `library`: copy 1 local, copy 2 NAS/UNC, copy 3
/// cloud URL. `password_env` names the env var holding the repo password.
/// Returns the ordered LifeboatCraft MCP calls plus a verify tail.
pub fn plan_321(
    library: &str,
    local: &str,
    nas: &str,
    cloud: &str,
    cloud_opts: &BTreeMap<String, String>,
    password_env: &str,
) -> Result<Value, String> {
    if !Path::new(library).is_dir() {
        return Err(hostile("library must be an existing directory"));
    }
    check_repo("local", local)?;
    check_repo("nas", nas)?;
    check_cloud(cloud)?;
    if password_env.trim().is_empty() || password_env.len() > 128 {
        return Err(hostile("password_env must name an env var (1..=128 chars)"));
    }
    let mut steps = Vec::new();
    for repo in [local, nas] {
        steps.push(call(
            "repo_init",
            json!({"repo": repo, "password_env": password_env, "confirm": true}),
        ));
    }
    steps.push(call(
        "repo_init",
        json!({"repo": cloud, "password_env": password_env, "opts": cloud_opts, "confirm": true}),
    ));
    for (kind, repo, opts) in [
        ("local", local, None),
        ("nas", nas, None),
        ("cloud", cloud, Some(cloud_opts)),
    ] {
        let mut args = serde_json::Map::new();
        args.insert("bundle".to_string(), json!("dev-repo-farm"));
        args.insert("path".to_string(), json!(library));
        args.insert("repo".to_string(), json!(repo));
        args.insert("password_env".to_string(), json!(password_env));
        if let Some(o) = opts {
            if !o.is_empty() {
                args.insert(
                    "opts".to_string(),
                    serde_json::to_value(o).unwrap_or(Value::Null),
                );
            }
        }
        args.insert("confirm".to_string(), json!(true));
        let mut step =
            json!({"tool": "backup_files", "args": Value::Object(args), "confirm": true});
        step["copy"] = json!(kind);
        steps.push(step);
    }
    let mut verify = Vec::new();
    for (repo, opts) in [(local, None), (nas, None), (cloud, Some(cloud_opts))] {
        verify.push(check_call(
            "repo_check",
            repo,
            password_env,
            opts.unwrap_or(&BTreeMap::new()),
        ));
    }
    Ok(json!({
        "plan": "lifeboat-321",
        "library": library,
        "copies": [
            {"kind": "local", "repo": local},
            {"kind": "nas", "repo": nas},
            {"kind": "cloud", "repo": cloud, "opts": cloud_opts},
        ],
        "setup_note": "run each repo_init once; it errors if the repo already exists, which means setup is done",
        "steps": steps,
        "verify": verify,
        "contract": "lifeboatcraft/docs/MCP_CONTRACT.md",
    }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "magpie-lifeboat-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn plan_orders_three_copies_then_verify() {
        let lib = tmpdir("lib");
        let p = plan_321(
            lib.to_str().unwrap(),
            "D:/backups/site",
            "//nas/backups/site",
            "opendal:s3",
            &BTreeMap::from([("bucket".to_string(), "site".to_string())]),
            "LB_PW",
        )
        .unwrap();
        assert_eq!(p["plan"], json!("lifeboat-321"));
        let steps = p["steps"].as_array().unwrap();
        assert_eq!(steps.len(), 6);
        assert_eq!(steps[0]["tool"], json!("repo_init"));
        assert_eq!(steps[3]["tool"], json!("backup_files"));
        assert_eq!(steps[3]["copy"], json!("local"));
        assert_eq!(steps[5]["copy"], json!("cloud"));
        assert_eq!(steps[5]["args"]["opts"]["bucket"], json!("site"));
        assert_eq!(p["verify"].as_array().unwrap().len(), 3);
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn local_paths_rejected_as_cloud() {
        let lib = tmpdir("lib2");
        let e = plan_321(
            lib.to_str().unwrap(),
            "D:/b",
            "//nas/b",
            "D:/oops-not-a-url",
            &BTreeMap::new(),
            "LB_PW",
        )
        .unwrap_err();
        assert!(e.contains("opendal:"), "{e}");
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn hostile_inputs_rejected_before_any_plan() {
        let lib = tmpdir("lib3");
        let good = lib.to_str().unwrap().to_string();
        assert!(plan_321(
            "Z:/definitely-not-here",
            "D:/b",
            "//n/b",
            "opendal:s3",
            &BTreeMap::new(),
            "P"
        )
        .is_err());
        assert!(plan_321(&good, "", "//n/b", "opendal:s3", &BTreeMap::new(), "P").is_err());
        assert!(plan_321(&good, "D:/b", "//n/b", "opendal:s3", &BTreeMap::new(), "").is_err());
        let _ = std::fs::remove_dir_all(&lib);
    }

    #[test]
    fn opts_must_be_key_equals_value() {
        assert!(parse_opts(&["root=C:\\r".to_string()]).is_ok());
        assert!(parse_opts(&["no-equals".to_string()]).is_err());
        assert!(parse_opts(&["=v".to_string()]).is_err());
    }
}
