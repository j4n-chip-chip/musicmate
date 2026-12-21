//! Helper commands for MusicMate.
//!
//! - `cargo xtask ci`: runs CI steps 1-8 (build plan Part D3) on your computer.
//! - `cargo xtask check-deps`: pure crates may not depend on I/O crates.
//! - `cargo xtask accuracy omr <answer-keys> <results>`: score sheet-music scanners (T0.6).
//! - `cargo xtask accuracy transcription <answer-keys> <audio>`: score audio-to-notes (T0.7).
#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::process::{Command, ExitCode};

mod credits;
mod omr;
mod transcription;

/// Brain crates that must stay free of screens, sound cards and network.
const PURE: &[&str] = &[
    "mm-theory",
    "mm-score",
    "mm-transpose",
    "mm-dsp",
    "mm-clock",
    "mm-quest",
];

/// I/O crates the pure crates may never reach (directly or through another crate).
const BANNED: &[&str] = &[
    "cpal", "tokio", "reqwest", "hyper", "axum", "sqlx", "rusqlite", "mm-audio", "mm-store",
    "mm-core",
];

fn is_banned(name: &str) -> bool {
    BANNED.contains(&name) || name.starts_with("dioxus")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["ci"] => ci(),
        ["check-deps"] => check_deps(),
        ["credits"] => credits::run(false),
        ["credits", "--check"] => credits::run(true),
        ["accuracy", "omr", keys, results] => omr::accuracy(keys.as_ref(), results.as_ref(), None),
        ["accuracy", "omr", keys, results, "--min-notes", min] => min
            .parse()
            .map_err(|_| "--min-notes needs a percent".to_string())
            .and_then(|m| omr::accuracy(keys.as_ref(), results.as_ref(), Some(m))),
        ["accuracy", "transcription", keys, audio] => {
            transcription::accuracy(keys.as_ref(), audio.as_ref())
        }
        _ => Err(
            "usage: cargo xtask <ci|check-deps|credits [--check]|accuracy omr <answer-keys> <results> [--min-notes <percent>]|accuracy transcription <answer-keys> <audio>>".to_string(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let shown = format!("{program} {}", args.join(" "));
    println!("\n==> {shown}");
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("could not start `{shown}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("`{shown}` failed"))
    }
}

fn ci() -> Result<(), String> {
    let hint =
        "missing a tool? run: cargo install --locked cargo-nextest cargo-llvm-cov cargo-deny";
    let with_hint = |r: Result<(), String>| r.map_err(|e| format!("{e}\n{hint}"));
    run("cargo", &["fmt", "--all", "--check"])?;
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    with_hint(run("cargo", &["nextest", "run", "--workspace"]))?;
    run("cargo", &["test", "--doc", "--workspace"])?;
    let mut cov = vec!["llvm-cov", "--fail-under-lines", "90"];
    for p in PURE {
        cov.extend(["--package", p]);
    }
    with_hint(run("cargo", &cov))?;
    with_hint(run("cargo", &["deny", "check"]))?;
    if Command::new("gitleaks").arg("version").output().is_ok() {
        run("gitleaks", &["git", "--redact", "--log-opts=HEAD", "."])?;
    } else {
        // shortcut: secret scan skipped locally when gitleaks is missing; CI always runs it.
        println!("\n==> gitleaks not installed: secret scan SKIPPED here (CI still runs it)");
    }
    check_deps()?;
    credits::run(true)?;
    if Command::new("node").arg("--version").output().is_ok() {
        run("node", &["scripts/check-scores.cjs"])?;
    } else {
        // shortcut: score check skipped locally when Node.js is missing; CI always runs it.
        println!("\n==> node not installed: score check SKIPPED here (CI still runs it)");
    }
    println!("\nAll CI checks passed.");
    Ok(())
}

/// Package id -> (name, ids of its normal and build dependencies).
type Graph = HashMap<String, (String, Vec<String>)>;

fn check_deps() -> Result<(), String> {
    println!("\n==> check-deps");
    let out = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .output()
        .map_err(|e| format!("could not run cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err("cargo metadata failed".to_string());
    }
    let meta: serde_json::Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("bad cargo metadata: {e}"))?;
    let graph = graph_from_metadata(&meta)?;
    let mut problems = Vec::new();
    for (id, (name, _)) in &graph {
        if PURE.contains(&name.as_str()) {
            problems.extend(banned_paths(&graph, id));
        }
    }
    if problems.is_empty() {
        println!("pure crates are free of I/O crates");
        Ok(())
    } else {
        problems.sort();
        Err(format!(
            "pure crates depend on I/O crates:\n  {}",
            problems.join("\n  ")
        ))
    }
}

fn graph_from_metadata(meta: &serde_json::Value) -> Result<Graph, String> {
    let missing = |what: &str| format!("cargo metadata has no {what}");
    let mut names = HashMap::new();
    for p in meta["packages"]
        .as_array()
        .ok_or_else(|| missing("packages"))?
    {
        if let (Some(id), Some(name)) = (p["id"].as_str(), p["name"].as_str()) {
            names.insert(id.to_string(), name.to_string());
        }
    }
    let mut graph = Graph::new();
    let nodes = meta["resolve"]["nodes"]
        .as_array()
        .ok_or_else(|| missing("resolve"))?;
    for node in nodes {
        let id = node["id"].as_str().ok_or_else(|| missing("node id"))?;
        let mut deps = Vec::new();
        for dep in node["deps"].as_array().into_iter().flatten() {
            // Dev-dependencies (tests only) are allowed; normal and build ones are not.
            let used_in_app = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].as_str() != Some("dev"));
            if let (true, Some(pkg)) = (used_in_app, dep["pkg"].as_str()) {
                deps.push(pkg.to_string());
            }
        }
        let name = names.get(id).cloned().unwrap_or_else(|| id.to_string());
        graph.insert(id.to_string(), (name, deps));
    }
    Ok(graph)
}

/// Every banned crate reachable from `start`, shown as a path like `a -> b -> cpal`.
fn banned_paths(graph: &Graph, start: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![(start.to_string(), Vec::<String>::new())];
    while let Some((id, mut path)) = stack.pop() {
        let Some((name, deps)) = graph.get(&id) else {
            continue;
        };
        path.push(name.clone());
        if path.len() > 1 && is_banned(name) {
            found.push(path.join(" -> "));
            continue;
        }
        if seen.insert(id) {
            stack.extend(deps.iter().map(|d| (d.clone(), path.clone())));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &[&str])]) -> Graph {
        edges
            .iter()
            .map(|(n, d)| {
                (
                    n.to_string(),
                    (n.to_string(), d.iter().map(|s| s.to_string()).collect()),
                )
            })
            .collect()
    }

    #[test]
    fn finds_banned_crate_through_another_crate() {
        let g = graph(&[
            ("mm-dsp", &["helper"]),
            ("helper", &["cpal"]),
            ("cpal", &[]),
        ]);
        assert_eq!(banned_paths(&g, "mm-dsp"), vec!["mm-dsp -> helper -> cpal"]);
    }

    #[test]
    fn clean_crate_has_no_problems() {
        let g = graph(&[("mm-theory", &["serde"]), ("serde", &[])]);
        assert!(banned_paths(&g, "mm-theory").is_empty());
    }

    #[test]
    fn any_dioxus_crate_is_banned() {
        assert!(is_banned("dioxus-core"));
        assert!(!is_banned("serde"));
    }
}
