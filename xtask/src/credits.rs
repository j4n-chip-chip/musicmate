//! `cargo xtask credits`: the licence list shown on the app's About screen,
//! made from `cargo metadata` so it always matches what the app is built from.

use std::collections::{BTreeSet, HashMap};
use std::process::Command;

use serde_json::Value;

/// Where the list lives (the app includes it with `include_str!`).
pub const FILE: &str = "apps/app/src/credits.txt";

/// Parts of the app that are not Rust crates.
const NOT_CRATES: &[&str] = &[
    "Verovio 6.4.1 (sheet music drawing) — LGPL-3.0-or-later",
    "Liberation Serif 2.1.5 (letters in PDFs) — OFL-1.1",
    "Leipzig 5.2.86 (music signs in PDFs) — OFL-1.1",
    "pdf.js 6.5.438 (PDF viewer) — Apache-2.0",
];

/// Write the list, or with `check` fail if the saved one is out of date.
pub fn run(check: bool) -> Result<(), String> {
    let out = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let meta: Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let text = list(&meta)?;
    if check {
        let saved = std::fs::read_to_string(FILE).unwrap_or_default();
        if saved != text {
            return Err(format!("{FILE} is out of date: run `cargo xtask credits`"));
        }
        println!("credits list is up to date");
        return Ok(());
    }
    std::fs::write(FILE, text).map_err(|e| format!("{FILE}: {e}"))
}

/// Every crate the app uses at run time (not build or test tools), with its
/// version and licence, sorted, then the parts that are not crates.
fn list(meta: &Value) -> Result<String, String> {
    let packages = meta["packages"].as_array().ok_or("no packages")?;
    let by_id: HashMap<&str, &Value> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let members: BTreeSet<&str> = meta["workspace_members"]
        .as_array()
        .ok_or("no members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let nodes: HashMap<&str, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("no resolve")?
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let root = packages
        .iter()
        .find(|p| p["name"] == "musicmate-app")
        .and_then(|p| p["id"].as_str())
        .ok_or("musicmate-app not found")?;
    let mut seen = BTreeSet::new();
    let mut todo = vec![root];
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        for dep in nodes
            .get(id)
            .and_then(|n| n["deps"].as_array())
            .into_iter()
            .flatten()
        {
            let normal = dep["dep_kinds"]
                .as_array()
                .is_some_and(|k| k.iter().any(|k| k["kind"].is_null()));
            if let (true, Some(pkg)) = (normal, dep["pkg"].as_str()) {
                todo.push(pkg);
            }
        }
    }
    let mut lines: BTreeSet<String> = BTreeSet::new();
    for id in seen.iter().filter(|id| !members.contains(*id)) {
        let p = by_id.get(id).ok_or("unknown package")?;
        let licence = p["license"]
            .as_str()
            .unwrap_or("see the crate's licence file");
        lines.insert(format!(
            "{} {} — {licence}",
            p["name"].as_str().unwrap_or("?"),
            p["version"].as_str().unwrap_or("?")
        ));
    }
    let mut text = String::new();
    for l in NOT_CRATES.iter().map(|s| s.to_string()).chain(lines) {
        text.push_str(&l);
        text.push('\n');
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_run_time_crates_but_not_ours_or_test_tools() {
        let meta = serde_json::json!({
            "packages": [
                {"id": "app", "name": "musicmate-app", "version": "0.1.0", "license": "MIT"},
                {"id": "core", "name": "mm-core", "version": "0.1.0", "license": "MIT"},
                {"id": "a", "name": "alpha", "version": "1.0.0", "license": "MIT OR Apache-2.0"},
                {"id": "b", "name": "beta", "version": "2.0.0", "license": null},
                {"id": "t", "name": "testy", "version": "3.0.0", "license": "MIT"}
            ],
            "workspace_members": ["app", "core"],
            "resolve": {"nodes": [
                {"id": "app", "deps": [
                    {"pkg": "core", "dep_kinds": [{"kind": null}]},
                    {"pkg": "t", "dep_kinds": [{"kind": "dev"}]}
                ]},
                {"id": "core", "deps": [{"pkg": "a", "dep_kinds": [{"kind": null}]}]},
                {"id": "a", "deps": [{"pkg": "b", "dep_kinds": [{"kind": null}]}]},
                {"id": "b", "deps": []},
                {"id": "t", "deps": []}
            ]}
        });
        let text = list(&meta).unwrap_or_default();
        assert!(text.contains("alpha 1.0.0 — MIT OR Apache-2.0\n"), "{text}");
        assert!(text.contains("beta 2.0.0 — see the crate's licence file\n"));
        assert!(!text.contains("testy") && !text.contains("mm-core"));
        assert!(text.starts_with("Verovio"));
    }
}
