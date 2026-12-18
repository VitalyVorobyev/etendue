//! Project folders (ADR 0009): checking one as a whole.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Result, anyhow, bail};
use etendue_kinematics::compile;
use etendue_scene::{
    Layer, PROJECT_FILE, ProjectManifest, RobotManifest, ScenarioSpec, library_file,
};

use crate::library;
use crate::load::{load, read_json};
use crate::render::photometric;

/// A cell's own photometric document, in the cell's folder: the studio renders the cell with it
/// (over the project's `photometric*.json`), and [`check`] checks it against the cell's cameras.
pub const CELL_PHOTOMETRIC: &str = "photometric.json";

/// What a project holds, as checked.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct ProjectSummary {
    /// The project's name.
    pub name: String,
    /// Cells checked.
    pub cells: usize,
    /// Library items, by folder (`lenses`).
    pub library: BTreeMap<&'static str, usize>,
    /// Robots the project carries.
    pub robots: usize,
    /// What is worth saying and is not a problem: what each rig's lasers draw (stripes against
    /// the image rows, the polygon around the axis), and with a bank the copies whose source
    /// there has changed or gone (ADR 0010 §3; the project is self-contained).
    pub notes: Vec<String>,
}

/// Check the project folder `dir`:
/// - its manifest;
/// - every cell (the scene with its robots and optics, the scenario compiled in full, and its
///   own photometric document, [`CELL_PHOTOMETRIC`], against its cameras);
/// - every library item (its version, its id against its file name, its kind against its
///   folder, a camera design's params against its optics);
/// - the defaults (they name existing items of the right kind);
/// - the project's robots.
///
/// With `bank`, also note the items copied from it whose source has changed since.
///
/// # Errors
///
/// Every problem found, one per line.
pub fn check(dir: &Path, bank: Option<&Path>) -> Result<ProjectSummary> {
    let (summary, problems) = inspect(dir, bank)?;
    if !problems.is_empty() {
        bail!(
            "project {}: {} problem(s)\n  {}",
            dir.display(),
            problems.len(),
            problems.join("\n  ")
        );
    }
    Ok(summary)
}

/// [`check`]'s findings without failing on them: what the project holds and every problem
/// found, one per entry (the studio lists them).
///
/// # Errors
///
/// If the project manifest does not read.
pub fn inspect(dir: &Path, bank: Option<&Path>) -> Result<(ProjectSummary, Vec<String>)> {
    let manifest: ProjectManifest = read_json(&dir.join(PROJECT_FILE), "project manifest")?;
    let mut problems: Vec<String> = Vec::new();
    if let Err(e) = manifest.validate() {
        problems.extend(
            e.issues
                .iter()
                .map(|i| format!("{PROJECT_FILE}: {}: {}", i.path, i.message)),
        );
    }
    let mut summary = ProjectSummary {
        name: manifest.name.clone(),
        ..ProjectSummary::default()
    };

    for cell in &manifest.cells {
        let scene = dir.join(cell).join("scene.json");
        let loaded = match load(&scene) {
            Ok(l) => l,
            Err(e) => {
                problems.push(format!("{cell}: {e:#}"));
                continue;
            }
        };
        let scenario = dir.join(cell).join("scenario.json");
        if scenario.is_file() {
            let checked = read_json::<ScenarioSpec>(&scenario, "scenario").and_then(|s| {
                compile(&loaded.scene, &s, &loaded.models).map_err(|e| anyhow!("{e}"))
            });
            if let Err(e) = checked {
                problems.push(format!("{cell}/scenario.json: {e:#}"));
            }
        }
        let document = dir.join(cell).join(CELL_PHOTOMETRIC);
        if document.is_file()
            && let Err(e) =
                photometric::read(&document).and_then(|d| photometric::check(&loaded, &d))
        {
            problems.push(format!("{cell}/{CELL_PHOTOMETRIC}: {e:#}"));
        }
        summary.cells += 1;
    }

    let (contents, found) = library::scan(dir);
    problems.extend(found);
    summary.library = contents.counts();
    if let Some(bank) = bank {
        let (banked, _) = library::scan(bank);
        for (reference, item) in &contents.items {
            let Some(origin) = item.origin.as_ref().filter(|o| o.layer == Layer::Bank) else {
                continue;
            };
            match banked.items.get(&origin.reference) {
                Some(source) if etendue_core::library::content_hash(source) != origin.sha256 => {
                    summary.notes.push(format!(
                        "library/{reference}.json: the bank's {} has changed since it was copied",
                        origin.reference
                    ))
                }
                None => summary.notes.push(format!(
                    "library/{reference}.json: the bank no longer has {}",
                    origin.reference
                )),
                Some(_) => {}
            }
        }
    }

    // What each rig's lasers draw (`etendue-core`'s `assembly`), from half its working distance
    // to a fifth beyond it.
    for (reference, item) in &contents.items {
        let Some(rig) = item.rig.as_ref().filter(|r| {
            r.as_built
                .as_ref()
                .map_or(r.layout.lasers.is_some(), |b| !b.lasers.is_empty())
        }) else {
            continue;
        };
        let d = rig.layout.working_distance_m;
        if let Ok(Some(a)) = crate::real::assembly_summary(rig, [0.5 * d, 1.2 * d]) {
            let polygon = match (a.side_spread, a.inradius_mm) {
                (Some(s), Some(r)) => format!(
                    "; polygon of inradius {:.1} mm (sides within {:.1} %) to {:.1} mm ({:.1} %)",
                    r[0],
                    s[0] * 100.0,
                    r[1],
                    s[1] * 100.0
                ),
                _ => String::new(),
            };
            summary.notes.push(format!(
                "library/{reference}.json: lasers from {:.0} to {:.0} mm: stripes within {:.2}° of \
                 the image rows{polygon}",
                0.5 * d * 1e3,
                1.2 * d * 1e3,
                a.max_stripe_angle_deg
            ));
        }
    }

    let defaults = &manifest.defaults;
    for (field, reference, folder) in [
        ("camera", &defaults.camera, "cameras"),
        ("laser", &defaults.laser, "lasers"),
        ("target", &defaults.target, "targets"),
    ] {
        if let Some(r) = reference
            && let Some(file) = library_file(r, &[folder])
            && !dir.join(&file).is_file()
        {
            problems.push(format!("{PROJECT_FILE}: defaults.{field}: no {file}"));
        }
    }

    for robot in &manifest.robots {
        let path = dir.join(robot).join("robot.json");
        match read_json::<RobotManifest>(&path, "robot manifest") {
            Ok(m) => {
                if let Err(e) = m.validate() {
                    problems.push(format!("{robot}/robot.json: {e}"));
                }
                summary.robots += 1;
            }
            Err(e) => problems.push(format!("{robot}: {e:#}")),
        }
    }

    Ok((summary, problems))
}
