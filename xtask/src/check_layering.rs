//! Enforce the crate dependency rules of ADR 0001 §2 (`docs/adrs/0001-pivot.md`).
//!
//! Rules, checked on normal and build dependencies (dev-dependencies are
//! exempt):
//!
//! - Each workspace crate may depend only on the workspace crates listed for
//!   it in [`RULES`]. A workspace crate missing from [`RULES`] is an error —
//!   new crates must declare their layer.
//! - `etendue-scene` may depend only on the external crates in
//!   [`SCENE_EXTERNAL`], and the leaves other workspaces consume, `etendue-optics`
//!   (the lens and blur model, ADR 0012) and `etendue-radiometry` (light transport
//!   and readout, ADR 0013), only on those in [`LEAF_EXTERNAL`].
//! - No crate may depend on a binary-only workspace crate, or on a crate in
//!   [`TOP`] (the top of the stack, even though it has a library).
//! - The solvers' `nalgebra` (the one `vision-calibration-core` uses: the 0.34
//!   hard pin) is the one every crate uses, but for calibration-rs's detector
//!   stack ([`DETECTORS`]: calib-targets, its grid and ringgrid), which may use
//!   a second one; their points cross into etendue as plain arrays (ADR 0001,
//!   amendment of 2026-10-19). Never the `k` crate (it requires nalgebra ^0.30).
//!   With two nalgebras in the graph, no detector-stack crate may be on the
//!   solvers' one: calib-targets and projective-grid accept both, and a lock
//!   re-resolution can drag them back, where they no longer compile.
//! - One detection path ([`check_one_detector_stack`]): each crate of the
//!   detector stack ([`DETECTOR_STACK`]) is in the graph at one version, and
//!   every `calib-targets*` crate at the same one. etendue takes calib-targets,
//!   ringgrid and chess-corners directly only where calibration-rs's public API
//!   does not reach, at the versions `vision-calibration-detect` resolves, so a
//!   synthetic image and a real one are detected by the same release (ADR 0001,
//!   amendment of 2026-12-13).
//!   The calib-targets release `etendue-cli` records in `features.json` for the
//!   detectors it takes from calib-targets directly (`detect/mod.rs`'s
//!   `CALIB_TARGETS`) is the graph's ([`check_calib_targets_recorded`]).
//! - The check reads `Cargo.lock` as committed (`cargo metadata --locked`) and
//!   never rewrites it; a lock that needs updating is an error.
//! - calibration-rs comes from crates.io at one version: the
//!   `vision-calibration-*` requirements in `Cargo.toml` agree, the
//!   closed-loop wheel pin and `etendue-cli`'s `CALIBRATION_RS` (what a real
//!   run records) are the same release, and no workflow clones a
//!   calibration-rs checkout to build against ([`check_calibration_rs`]).
//!
//! `--manifest-path <Cargo.toml>` checks a crate outside the workspace (the
//! studio's Tauri shell), whose graph the workspace's `cargo metadata` does
//! not see, on the graph rules only ([`check_graph`]): its lock read as
//! committed, the solvers' nalgebra at the 0.34 pin, a second nalgebra for the
//! detector stack only and none of it dragged back, one version of each
//! detector-stack crate, no `k`. The layer, scene,
//! leaf and calibration-rs rules are the workspace's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

/// Allowed workspace dependencies per workspace crate. `"*lib"` means any
/// library crate of the workspace.
const RULES: &[(&str, &[&str])] = &[
    ("etendue-optics", &[]),
    ("etendue-radiometry", &[]),
    ("etendue-scene", &[]),
    (
        "etendue-core",
        &["etendue-scene", "etendue-optics", "etendue-radiometry"],
    ),
    ("etendue-kinematics", &["etendue-scene"]),
    (
        "etendue-synth",
        &["etendue-scene", "etendue-kinematics", "etendue-core"],
    ),
    (
        "etendue-light",
        &["etendue-scene", "etendue-core", "etendue-synth"],
    ),
    ("etendue-wasm", &["*lib"]),
    ("etendue-cli", &["*lib"]),
    ("xtask", &["*lib"]),
];

/// Crates with a library that nothing in the workspace may depend on: the
/// pipeline library behind the CLI is for the CLI and the studio shell only.
const TOP: &[&str] = &["etendue-cli"];

/// The only external crates `etendue-scene` may depend on.
const SCENE_EXTERNAL: &[&str] = &[
    "nalgebra",
    "serde",
    "thiserror",
    "schemars",
    "vision-calibration-core",
    "vision-calibration-dataset",
];

/// The graph `Cargo.lock` holds, read-only: `--locked` makes cargo fail rather than re-resolve a
/// lock that does not satisfy the manifests (one written under a `--config` patch this process
/// does not see, or a `Cargo.toml` edited since), which would rewrite `Cargo.lock` and check a
/// graph nobody committed.
fn metadata(root: &Path, manifest: Option<&Path>) -> Result<Value> {
    let mut command = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    command
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(root);
    if let Some(m) = manifest {
        command.arg("--manifest-path").arg(m);
    }
    let output = command.output().context("running cargo metadata")?;
    if !output.status.success() {
        bail!(
            "cargo metadata --locked failed (the check never updates Cargo.lock; if the lock is \
             stale, update it with cargo first): {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

/// Crates (by name prefix) that may use a nalgebra other than the solvers': calibration-rs's
/// detectors, which convert to plain arrays at their boundary.
const DETECTORS: &[&str] = &["calib-targets", "projective-grid", "ringgrid"];

/// Crates (by name prefix) of calibration-rs's detector stack, each of which the graph may hold at
/// one version only: the wrapped detection crates `vision-calibration-detect` names in its cache
/// key, and what they detect with.
const DETECTOR_STACK: &[&str] = &[
    "calib-targets",
    "projective-grid",
    "ringgrid",
    "chess-corners",
    "box-image-pyramid",
    "radsym",
];

/// One version of each detector-stack crate in the graph, and one for the whole calib-targets
/// family (the facade and its sub-crates move together): no second detection path.
fn check_one_detector_stack(packages: &[Value], errors: &mut Vec<String>) {
    let mut versions: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut family: BTreeSet<&str> = BTreeSet::new();
    for p in packages {
        let (Some(name), Some(version)) = (p["name"].as_str(), p["version"].as_str()) else {
            continue;
        };
        if DETECTOR_STACK.iter().any(|d| name.starts_with(d)) {
            versions.entry(name).or_default().insert(version);
        }
        if name.starts_with("calib-targets") {
            family.insert(version);
        }
    }
    for (name, v) in &versions {
        if v.len() > 1 {
            errors.push(format!(
                "{name} is in the graph at {v:?}: the detector stack is calibration-rs's, one \
                 version of each crate (etendue's direct requirements pin exactly the versions \
                 vision-calibration-detect resolves)"
            ));
        }
    }
    if family.len() > 1 {
        errors.push(format!(
            "the calib-targets crates are at {family:?}: the facade and its sub-crates move \
             together, at the release vision-calibration-detect resolves"
        ));
    }
}

/// The source that records the calib-targets release in `features.json`.
const CALIB_TARGETS_RECORDED: &str = "crates/etendue-cli/src/detect/mod.rs";

/// `CALIB_TARGETS` in `text` ([`CALIB_TARGETS_RECORDED`]) names the graph's calib-targets: what
/// `features.json` says detected a marker board or a PuzzlePole is what did.
fn check_calib_targets_recorded(text: &str, packages: &[Value], errors: &mut Vec<String>) {
    let recorded = pin(text, "const CALIB_TARGETS: &str = \"", '"');
    let graph = packages
        .iter()
        .find(|p| p["name"].as_str() == Some("calib-targets"))
        .and_then(|p| p["version"].as_str());
    if recorded.is_none() || recorded.as_deref() != graph {
        errors.push(format!(
            "{CALIB_TARGETS_RECORDED}: CALIB_TARGETS is {}, but the graph's calib-targets is {}",
            recorded.as_deref().unwrap_or("missing"),
            graph.unwrap_or("absent")
        ));
    }
}

/// The nalgebra, one-detector-stack and no-`k` rules on a `cargo metadata` graph; returns the
/// solvers' nalgebra.
fn check_graph(meta: &Value, errors: &mut Vec<String>) -> String {
    let packages = meta["packages"].as_array().map_or(&[][..], Vec::as_slice);
    check_one_detector_stack(packages, errors);
    let version_of: BTreeMap<&str, (&str, &str)> = packages
        .iter()
        .filter_map(|p| {
            Some((
                p["id"].as_str()?,
                (p["name"].as_str()?, p["version"].as_str()?),
            ))
        })
        .collect();
    if packages.iter().any(|p| p["name"] == "k") {
        errors.push("the `k` crate is banned (requires nalgebra ^0.30)".into());
    }
    // Who uses which nalgebra (normal and build dependencies).
    let mut users: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for node in meta["resolve"]["nodes"].as_array().into_iter().flatten() {
        let Some(&(name, _)) = node["id"].as_str().and_then(|id| version_of.get(id)) else {
            continue;
        };
        for dep in node["deps"].as_array().into_iter().flatten() {
            let only_dev = dep["dep_kinds"]
                .as_array()
                .is_some_and(|k| k.iter().all(|k| k["kind"].as_str() == Some("dev")));
            let Some(&(dep_name, version)) = dep["pkg"].as_str().and_then(|id| version_of.get(id))
            else {
                continue;
            };
            if dep_name == "nalgebra" && !only_dev {
                users.entry(version).or_default().insert(name);
            }
        }
    }
    let solvers = users
        .iter()
        .find(|(_, u)| u.contains("vision-calibration-core"))
        .map(|(v, _)| (*v).to_owned());
    let Some(solvers) = solvers else {
        if users.len() > 1 {
            errors.push(format!(
                "expected one nalgebra in the graph, found {:?}",
                users.keys().collect::<Vec<_>>()
            ));
        }
        return users
            .keys()
            .next()
            .map_or_else(String::new, |v| (*v).to_owned());
    };
    if !solvers.starts_with("0.34.") {
        errors.push(format!(
            "the solvers' nalgebra is {solvers}, the hard pin is 0.34"
        ));
    }
    for (version, crates) in &users {
        if *version == solvers {
            // A detector-stack crate on the solvers' nalgebra while the rest of the stack is on
            // the second one is a drag-back (calib-targets and projective-grid accept both;
            // ringgrid only the newer): the stack no longer compiles.
            let dragged: Vec<&&str> = crates
                .iter()
                .filter(|c| DETECTORS.iter().any(|d| c.starts_with(d)))
                .collect();
            if users.len() > 1 && !dragged.is_empty() {
                errors.push(format!(
                    "{dragged:?} resolve onto the solvers' nalgebra {solvers}, the rest of the \
                     detector stack {DETECTORS:?} onto another (a lock re-resolution dragged them \
                     back); re-resolve with `cargo update -p nalgebra@{solvers}` (CLAUDE.md, \
                     \"nalgebra HARD PIN\"), in the root and in web/apps/studio/src-tauri"
                ));
            }
            continue;
        }
        let strays: Vec<&&str> = crates
            .iter()
            .filter(|c| !DETECTORS.iter().any(|d| c.starts_with(d)))
            .collect();
        if !strays.is_empty() {
            errors.push(format!(
                "nalgebra {version} is used by {strays:?}; only the detector stack {DETECTORS:?} may \
                 differ from the solvers' {solvers}"
            ));
        }
    }
    if users.len() > 2 {
        errors.push(format!(
            "more than two nalgebras: {:?}",
            users.keys().collect::<Vec<_>>()
        ));
    }
    solvers
}

/// Check the graph of a crate outside the workspace.
pub fn run_manifest(root: &Path, manifest: &Path) -> Result<()> {
    let meta = metadata(root, Some(manifest))?;
    let mut errors = Vec::new();
    let nalgebra = check_graph(&meta, &mut errors);
    if errors.is_empty() {
        println!("{}: nalgebra {nalgebra}", manifest.display());
        Ok(())
    } else {
        bail!("{}:\n  {}", manifest.display(), errors.join("\n  "))
    }
}

/// The leaf crates other workspaces consume (ADR 0013): no workspace crate, and only the
/// external crates in [`LEAF_EXTERNAL`].
const LEAVES: &[&str] = &["etendue-optics", "etendue-radiometry"];

/// The only external crates a leaf in [`LEAVES`] may depend on: nalgebra and libm (serde behind
/// a feature).
const LEAF_EXTERNAL: &[&str] = &["libm", "nalgebra", "serde"];

pub fn run(root: &Path) -> Result<()> {
    let meta = metadata(root, None)?;
    let packages = meta["packages"].as_array().context("packages")?;
    let members: BTreeSet<&str> = meta["workspace_members"]
        .as_array()
        .context("workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();

    let workspace: Vec<&Value> = packages
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(id)))
        .collect();
    let is_lib: BTreeMap<&str, bool> = workspace
        .iter()
        .map(|p| {
            let has_lib = p["targets"].as_array().is_some_and(|ts| {
                ts.iter().any(|t| {
                    t["kind"].as_array().is_some_and(|k| {
                        k.iter()
                            .any(|k| k != "bin" && k != "example" && k != "test" && k != "bench")
                    })
                })
            });
            (p["name"].as_str().unwrap_or_default(), has_lib)
        })
        .collect();
    let rules: BTreeMap<&str, &[&str]> = RULES.iter().copied().collect();

    let mut errors = Vec::new();
    for p in &workspace {
        let name = p["name"].as_str().unwrap_or_default();
        let Some(allowed) = rules.get(name) else {
            errors.push(format!(
                "workspace crate `{name}` has no layering rule; add it to xtask/src/check_layering.rs"
            ));
            continue;
        };
        for dep in p["dependencies"].as_array().into_iter().flatten() {
            if dep["kind"].as_str() == Some("dev") {
                continue;
            }
            let dep_name = dep["name"].as_str().unwrap_or_default();
            if let Some(&dep_is_lib) = is_lib.get(dep_name) {
                if TOP.contains(&dep_name) {
                    errors.push(format!(
                        "`{name}` may not depend on `{dep_name}` (the top of the stack)"
                    ));
                } else if !dep_is_lib {
                    errors.push(format!("`{name}` depends on binary crate `{dep_name}`"));
                } else if !(allowed.contains(&dep_name) || allowed.contains(&"*lib")) {
                    errors.push(format!(
                        "`{name}` may not depend on `{dep_name}` (allowed: {allowed:?})"
                    ));
                }
            } else if name == "etendue-scene" && !SCENE_EXTERNAL.contains(&dep_name) {
                errors.push(format!(
                    "`etendue-scene` may not depend on `{dep_name}` (allowed: {SCENE_EXTERNAL:?})"
                ));
            } else if LEAVES.contains(&name) && !LEAF_EXTERNAL.contains(&dep_name) {
                errors.push(format!(
                    "`{name}` may not depend on `{dep_name}` (allowed: {LEAF_EXTERNAL:?})"
                ));
            }
        }
    }

    let nalgebra = check_graph(&meta, &mut errors);
    let calibration_rs = check_calibration_rs(root, &mut errors)?;
    let detect = std::fs::read_to_string(root.join(CALIB_TARGETS_RECORDED))
        .with_context(|| format!("reading {CALIB_TARGETS_RECORDED}"))?;
    check_calib_targets_recorded(&detect, packages, &mut errors);

    if errors.is_empty() {
        println!(
            "layering ok ({} workspace crates, nalgebra {nalgebra}, calibration-rs {calibration_rs})",
            workspace.len()
        );
        Ok(())
    } else {
        bail!("layering violations:\n  {}", errors.join("\n  "))
    }
}

/// The value of the first `key = "…"` / `key: …` / `"key==…"` occurrence on
/// a line of `text`, for the pins this check compares.
fn pin(text: &str, prefix: &str, end: char) -> Option<String> {
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(prefix)?;
        Some(rest.split(end).next()?.trim().to_owned())
    })
}

/// Check that calibration-rs is one crates.io release everywhere: the
/// `vision-calibration-*` requirements of `Cargo.toml` (the reference, an
/// exact `=` pin while it is a release candidate), and the
/// `vision-calibration` wheel of `tools/closed-loop` (the same release in
/// PEP 440 spelling). No workflow may clone a calibration-rs checkout to
/// build against: the build takes crates.io's. Returns the version.
fn check_calibration_rs(root: &Path, errors: &mut Vec<String>) -> Result<String> {
    let read = |rel: &str| {
        std::fs::read_to_string(root.join(rel)).with_context(|| format!("reading {rel}"))
    };
    let cargo = read("Cargo.toml")?;
    let requirement = |name: &str| {
        pin(&cargo, &format!("{name} = \""), '"').map(|v| v.trim_start_matches('=').to_owned())
    };
    let version = requirement("vision-calibration-core")
        .context("Cargo.toml: no vision-calibration-core requirement")?;
    for name in [
        "vision-calibration-dataset",
        "vision-calibration-pipeline",
        "vision-calibration-detect",
    ] {
        if requirement(name).as_deref() != Some(&version) {
            errors.push(format!(
                "Cargo.toml: {name} must require {version} like vision-calibration-core"
            ));
        }
    }
    if cargo
        .lines()
        .any(|l| l.trim_start().starts_with("[patch.crates-io]"))
    {
        errors
            .push("Cargo.toml: no `[patch.crates-io]`; calibration-rs comes from crates.io".into());
    }
    let workflows = root.join(".github/workflows");
    for entry in std::fs::read_dir(&workflows).context("reading .github/workflows")? {
        let path = entry?.path();
        let text = std::fs::read_to_string(&path)?;
        if text.contains("CALIBRATION_RS_REF") || text.contains("calibration-rs.git") {
            errors.push(format!(
                "{}: clones calibration-rs; the build takes crates.io's",
                path.strip_prefix(root).unwrap_or(&path).display()
            ));
        }
    }
    // The release a real run records, which its detection cache is keyed by.
    let recorded = "crates/etendue-cli/src/calibrate/upstream.rs";
    let constant = pin(&read(recorded)?, "pub const CALIBRATION_RS: &str = \"", '"');
    if constant.as_deref() != Some(&version) {
        errors.push(format!(
            "{recorded}: CALIBRATION_RS is {}, but Cargo.toml requires {version}",
            constant.unwrap_or_default()
        ));
    }
    let wheel = pin(
        &read("tools/closed-loop/pyproject.toml")?,
        "\"vision-calibration==",
        '"',
    );
    if wheel.as_deref() != Some(&pep440(&version)) {
        errors.push(format!(
            "tools/closed-loop/pyproject.toml: vision-calibration=={}, but Cargo.toml requires {version} ({})",
            wheel.unwrap_or_default(),
            pep440(&version)
        ));
    }
    Ok(version)
}

/// A Cargo (semver) version in PEP 440's normal form, as PyPI spells the
/// wheel: `1.0.0-rc.1` → `1.0.0rc1`, `1.0.0-beta.2` → `1.0.0b2`.
fn pep440(semver: &str) -> String {
    let Some((release, pre)) = semver.split_once('-') else {
        return semver.to_owned();
    };
    let pre = pre.replace('.', "");
    let pre = [("alpha", "a"), ("beta", "b"), ("rc", "rc")]
        .iter()
        .find_map(|(long, short)| pre.strip_prefix(long).map(|n| format!("{short}{n}")))
        .unwrap_or(pre);
    format!("{release}{pre}")
}

#[cfg(test)]
mod version_tests {
    use super::pep440;

    #[test]
    fn a_cargo_pre_release_is_spelled_as_pypi_spells_it() {
        assert_eq!(pep440("0.18.0"), "0.18.0");
        assert_eq!(pep440("1.0.0-rc.1"), "1.0.0rc1");
        assert_eq!(pep440("1.0.0-beta.2"), "1.0.0b2");
        assert_eq!(pep440("1.0.0-alpha.3"), "1.0.0a3");
    }
}

#[cfg(test)]
mod detector_stack_tests {
    use super::*;

    fn packages(list: &[(&str, &str)]) -> Vec<Value> {
        list.iter()
            .map(|(name, version)| serde_json::json!({"name": name, "version": version}))
            .collect()
    }

    #[test]
    fn a_second_detector_stack_version_is_refused() {
        let mut errors = Vec::new();
        let one = [
            ("calib-targets", "0.18.0"),
            ("calib-targets-core", "0.18.0"),
            ("projective-grid", "0.15.0"),
            ("ringgrid", "0.19.3"),
            ("nalgebra", "0.34.2"),
            ("nalgebra", "0.35.0"),
        ];
        check_one_detector_stack(&packages(&one), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let two = [
            ("calib-targets-core", "0.18.0"),
            ("calib-targets-core", "0.16.1"),
            ("projective-grid", "0.15.0"),
            ("projective-grid", "0.14.6"),
        ];
        check_one_detector_stack(&packages(&two), &mut errors);
        // Two calib-targets-core, two projective-grids, and a split family.
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert!(
            errors.iter().any(|e| e.contains("projective-grid")),
            "{errors:?}"
        );
    }

    #[test]
    fn the_recorded_calib_targets_is_the_graph_s() {
        let graph = packages(&[
            ("calib-targets", "0.18.0"),
            ("calib-targets-core", "0.18.0"),
        ]);
        let source = |v: &str| format!("/// doc\nconst CALIB_TARGETS: &str = \"{v}\";\n");
        let mut errors = Vec::new();
        check_calib_targets_recorded(&source("0.18.0"), &graph, &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        check_calib_targets_recorded(&source("0.17.0"), &graph, &mut errors);
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains("0.17.0") && errors[0].contains("0.18.0"),
            "{}",
            errors[0]
        );
        errors.clear();
        check_calib_targets_recorded("no constant", &graph, &mut errors);
        assert!(errors[0].contains("missing"), "{}", errors[0]);
    }

    #[test]
    fn the_calib_targets_family_moves_together() {
        let mut errors = Vec::new();
        let split = [
            ("calib-targets", "0.18.0"),
            ("calib-targets-print", "0.16.3"),
        ];
        check_one_detector_stack(&packages(&split), &mut errors);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("move"), "{}", errors[0]);
    }
}

#[cfg(test)]
mod nalgebra_tests {
    use super::*;

    /// A graph where `user` depends on nalgebra `v`, vision-calibration-core on 0.34.2.
    fn graph(user: &str, v: &str) -> Value {
        let pkg = |name: &str, version: &str| serde_json::json!({"id": format!("{name}@{version}"), "name": name, "version": version});
        let dep = |name: &str, version: &str| serde_json::json!({"pkg": format!("{name}@{version}"), "dep_kinds": [{"kind": null}]});
        serde_json::json!({
            "packages": [pkg("nalgebra", "0.34.2"), pkg("nalgebra", v), pkg("vision-calibration-core", "0.9.0"), pkg(user, "1.0.0")],
            "resolve": {"nodes": [
                {"id": "vision-calibration-core@0.9.0", "deps": [dep("nalgebra", "0.34.2")]},
                {"id": format!("{user}@1.0.0"), "deps": [dep("nalgebra", v)]},
            ]}
        })
    }

    #[test]
    fn only_the_detector_stack_may_use_a_second_nalgebra() {
        let mut errors = Vec::new();
        assert_eq!(
            check_graph(&graph("ringgrid", "0.35.0"), &mut errors),
            "0.34.2"
        );
        assert!(errors.is_empty(), "{errors:?}");
        check_graph(&graph("etendue-core", "0.35.0"), &mut errors);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let mut errors = Vec::new();
        check_graph(&graph("etendue-core", "0.34.2"), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
    }

    /// The solvers on 0.34.2, `users` each on its nalgebra.
    fn stack(users: &[(&str, &str)]) -> Value {
        let mut packages = vec![
            serde_json::json!({"id": "nalgebra@0.34.2", "name": "nalgebra", "version": "0.34.2"}),
            serde_json::json!({"id": "nalgebra@0.35.0", "name": "nalgebra", "version": "0.35.0"}),
            serde_json::json!({"id": "vision-calibration-core@1.2.0", "name": "vision-calibration-core", "version": "1.2.0"}),
        ];
        let dep = |v: &str| serde_json::json!({"pkg": format!("nalgebra@{v}"), "dep_kinds": [{"kind": null}]});
        let mut nodes = vec![
            serde_json::json!({"id": "vision-calibration-core@1.2.0", "deps": [dep("0.34.2")]}),
        ];
        for (name, v) in users {
            packages.push(serde_json::json!({"id": format!("{name}@1.0.0"), "name": name, "version": "1.0.0"}));
            nodes.push(serde_json::json!({"id": format!("{name}@1.0.0"), "deps": [dep(v)]}));
        }
        serde_json::json!({"packages": packages, "resolve": {"nodes": nodes}})
    }

    #[test]
    fn a_detector_crate_dragged_back_onto_the_solvers_nalgebra_fails_with_the_recipe() {
        let mut errors = Vec::new();
        let good = [
            ("ringgrid", "0.35.0"),
            ("calib-targets-core", "0.35.0"),
            ("projective-grid", "0.35.0"),
        ];
        check_graph(&stack(&good), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
        let dragged = [
            ("ringgrid", "0.35.0"),
            ("calib-targets-core", "0.34.2"),
            ("projective-grid", "0.34.2"),
        ];
        check_graph(&stack(&dragged), &mut errors);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("calib-targets-core"), "{}", errors[0]);
        assert!(errors[0].contains("projective-grid"), "{}", errors[0]);
        assert!(
            errors[0].contains("cargo update -p nalgebra@0.34.2"),
            "{}",
            errors[0]
        );
        // One nalgebra for everything is no drag-back.
        let mut errors = Vec::new();
        check_graph(&stack(&[("calib-targets-core", "0.34.2")]), &mut errors);
        assert!(errors.is_empty(), "{errors:?}");
    }
}
