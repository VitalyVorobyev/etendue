//! `etendue export` and `etendue project check` for the studio, on the
//! `etendue_cli` library: the same code, so the files and the findings are the
//! CLI's. Plain functions, so the Tauri commands stay thin and both are
//! testable without a window.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use etendue_cli::export::{self, ExportOptions};
use etendue_cli::project::{self, ProjectSummary};
use etendue_scene::ScenarioSpec;
use serde::{Deserialize, Serialize};

use crate::docs;

/// The files an export writes into its folder, as `etendue export --captures captures.csv
/// --trajectory trajectory.csv --report motion_report.json --resolved scenario_resolved.json`.
pub const EXPORT_FILES: [&str; 4] = [
    "captures.csv",
    "trajectory.csv",
    "motion_report.json",
    "scenario_resolved.json",
];

/// What to export: the open cell as edited.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportRequest {
    /// The scene, as edited in the studio.
    pub scene: serde_json::Value,
    /// The scene file it was read from, if any: its robot manifests resolve
    /// relative to it, else in the robot library.
    pub origin: Option<PathBuf>,
    /// The scenario, as edited.
    pub scenario: ScenarioSpec,
    /// The robot whose motion is exported (default: the scene's only robot).
    pub robot: Option<String>,
    /// The folder the files go to.
    pub folder: PathBuf,
}

/// Export `request` into its folder; one line per file written (the CLI's).
/// `library` is the robot library (the data root). The scene is loaded from a
/// scratch folder, its paths rebased there, which is removed afterwards:
/// nothing but the export lands in the chosen folder.
///
/// # Errors
///
/// If a robot manifest is found nowhere, the scenario does not compile, the
/// robot is unknown or ambiguous, or a file cannot be written.
pub fn export_motion(request: &ExportRequest, library: Option<&Path>) -> Result<Vec<String>> {
    let scratch = Scratch::new("etendue-export")?;
    let mut scene = request.scene.clone();
    docs::rebase_paths(
        &mut scene,
        request.origin.as_deref().and_then(Path::parent),
        &scratch.0,
        library,
    )?;
    let scene_path = scratch.0.join("scene.json");
    docs::write_json(&scene_path, &scene)?;
    let loaded = etendue_cli::load(&scene_path)?;
    let out = &request.folder;
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    let [captures, trajectory, report, resolved] = EXPORT_FILES.map(|f| Some(out.join(f)));
    let options = ExportOptions {
        robot: request.robot.clone(),
        captures,
        trajectory,
        report,
        resolved,
    };
    export::run(&loaded, &request.scenario, &options)
}

/// A scratch folder under the system's temporary folder, removed on drop.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    /// A new folder named `<prefix>-<pid>-<nanos>`.
    pub(crate) fn new(prefix: &str) -> Result<Self> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `etendue project check`'s findings: what the project holds and every
/// problem found (none: the project checks).
#[derive(Clone, Debug, Serialize)]
pub struct ProjectCheck {
    /// Cells, library items by folder, robots; and, with a bank, the copies
    /// whose source has changed or gone.
    pub summary: ProjectSummary,
    /// One line per problem.
    pub problems: Vec<String>,
}

/// Check the project folder `dir`, noting the copies from `bank` whose source
/// has changed (if `bank` is a bank folder).
///
/// # Errors
///
/// If the project manifest does not read.
pub fn check_project(dir: &Path, bank: Option<&Path>) -> Result<ProjectCheck> {
    let bank = bank.filter(|b| b.join(etendue_scene::BANK_FILE).is_file());
    let (summary, problems) = project::inspect(dir, bank)?;
    Ok(ProjectCheck { summary, problems })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
    }

    #[test]
    fn an_export_writes_what_the_cli_writes() {
        let repo = repo();
        let ex = repo.join("examples/closed_loop_ur5e");
        let read = |f: &str| std::fs::read_to_string(ex.join(f)).unwrap();
        let out = tempfile::tempdir().unwrap();
        let request = ExportRequest {
            scene: serde_json::from_str(&read("scene.json")).unwrap(),
            origin: Some(ex.join("scene.json")),
            scenario: serde_json::from_str(&read("scenario.json")).unwrap(),
            robot: None,
            folder: out.path().join("motion"),
        };
        let lines = export_motion(&request, Some(&repo)).unwrap();
        assert_eq!(lines.len(), 4, "{lines:?}");
        // The CLI's own run of the same files, byte for byte.
        let cli = tempfile::tempdir().unwrap();
        let loaded = etendue_cli::load(&ex.join("scene.json")).unwrap();
        let options = ExportOptions {
            robot: None,
            captures: Some(cli.path().join(EXPORT_FILES[0])),
            trajectory: Some(cli.path().join(EXPORT_FILES[1])),
            report: Some(cli.path().join(EXPORT_FILES[2])),
            resolved: Some(cli.path().join(EXPORT_FILES[3])),
        };
        export::run(&loaded, &request.scenario, &options).unwrap();
        for f in EXPORT_FILES {
            let a = std::fs::read(out.path().join("motion").join(f)).unwrap();
            let b = std::fs::read(cli.path().join(f)).unwrap();
            assert!(a == b, "{f} differs from the CLI's");
        }
        // Nothing else lands in the folder.
        assert_eq!(
            std::fs::read_dir(out.path().join("motion"))
                .unwrap()
                .count(),
            4
        );
    }

    #[test]
    fn an_export_without_a_robot_fails_with_the_cli_error() {
        let repo = repo();
        let ex = repo.join("examples/closed_loop_ur5e");
        let read = |f: &str| std::fs::read_to_string(ex.join(f)).unwrap();
        let out = tempfile::tempdir().unwrap();
        let request = ExportRequest {
            scene: serde_json::from_str(&read("scene.json")).unwrap(),
            origin: Some(ex.join("scene.json")),
            scenario: serde_json::from_str(&read("scenario.json")).unwrap(),
            robot: Some("nope".into()),
            folder: out.path().to_owned(),
        };
        let e = export_motion(&request, Some(&repo)).unwrap_err();
        assert!(format!("{e:#}").contains("no robot `nope`"), "{e:#}");
    }

    #[test]
    fn the_examples_project_checks_and_a_broken_one_lists_its_problems() {
        let repo = repo();
        let ok = check_project(&repo.join("examples"), None).unwrap();
        assert!(ok.problems.is_empty(), "{:?}", ok.problems);
        assert!(ok.summary.cells > 0);

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(etendue_scene::PROJECT_FILE),
            r#"{"version": 1, "name": "broken", "cells": ["missing"]}"#,
        )
        .unwrap();
        let broken = check_project(dir.path(), None).unwrap();
        assert_eq!(broken.problems.len(), 1, "{:?}", broken.problems);
        assert!(
            broken.problems[0].starts_with("missing:"),
            "{:?}",
            broken.problems
        );
        assert!(check_project(&dir.path().join("nope"), None).is_err());
    }
}
