//! *Use this design* (ADR 0014): a station document from calib-light (`calib-light
//! station-design --export`) through `etendue station import` into the open project's folder,
//! where the studio finds its photometric documents (`photometric_<rig>.json`). The import runs
//! in a scratch folder first, so nothing in the project is overwritten unless the caller says
//! so, and a refused document writes nothing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use etendue_cli::station_import::{self, ImportReport};
use serde::Serialize;

use crate::tools::Scratch;

/// How an import ended.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ImportOutcome {
    /// Written into the project: what the import reports, its paths in the project.
    Imported {
        report: ImportReport,
        /// The files written, by name.
        files: Vec<String>,
    },
    /// Nothing written: these files of the project would be replaced.
    WouldReplace { files: Vec<String> },
}

/// `path`, a file of `from`, as the same file in `to`.
fn moved(path: &Path, from: &Path, to: &Path) -> PathBuf {
    path.strip_prefix(from)
        .map_or_else(|_| path.to_owned(), |rest| to.join(rest))
}

/// Import the station document `document` into the folder `project`; files already there are
/// replaced only with `replace`.
///
/// # Errors
///
/// A document the import refuses (another version, a light no scene light describes), or a file
/// that cannot be written.
pub fn import(document: &Path, project: &Path, replace: bool) -> Result<ImportOutcome> {
    let scratch = Scratch::new("etendue-station")?;
    let mut report = station_import::import(document, &scratch.0, &BTreeMap::new())?;
    let mut names: Vec<String> = std::fs::read_dir(&scratch.0)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let taken: Vec<String> = names
        .iter()
        .filter(|n| project.join(n).exists())
        .cloned()
        .collect();
    if !replace && !taken.is_empty() {
        return Ok(ImportOutcome::WouldReplace { files: taken });
    }
    for name in &names {
        let to = project.join(name);
        std::fs::copy(scratch.0.join(name), &to)
            .with_context(|| format!("writing {}", to.display()))?;
    }
    let (from, to) = (scratch.0.as_path(), project);
    report.lights = moved(&report.lights, from, to);
    report.levels = report.levels.map(|p| moved(&p, from, to));
    for rig in &mut report.rigs {
        rig.photometric = moved(&rig.photometric, from, to);
    }
    Ok(ImportOutcome::Imported {
        report,
        files: names,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A station document with one flat table and one rig of two cameras, as `calib-light
    /// station-design --export` writes it (etendue-cli's own test document, trimmed).
    fn document(dir: &Path) -> PathBuf {
        let sourced = |v: serde_json::Value| json!({"value": v, "provenance": "datasheet"});
        let camera = |id: &str| {
            json!({
                "id": id, "width_px": 720, "height_px": 540,
                "pixel_pitch_um": sourced(json!(6.9)), "f_number": sourced(json!(4.0)),
                "lens_transmission": sourced(json!({"points": [[400.0, 0.85], [525.0, 0.9]]})),
                "qe": sourced(json!({"points": [[400.0, 0.5], [450.0, 0.63]]})),
                "full_well_e": sourced(json!(33000.0)), "read_noise_e": sourced(json!(3.1)),
                "dark_current_e_s": {"value": 2.0}, "bit_depth": 12,
                "gain_dn_per_e": sourced(json!(0.124)), "black_level_dn": 32.0
            })
        };
        let doc = json!({
            "version": 1,
            "station": {
                "id": "table_soft", "wavelength_nm": 405.0, "drive": 1.0,
                "emitters": [{"kind": "revolved", "id": "table", "start_rz_m": [0.09, 0.0],
                    "end_rz_m": [0.35, 0.0], "radiance_w_m2_sr": 9.87,
                    "edge_taper_m": [0.1, 0.1], "optical_efficiency": 0.5}]
            },
            "power": {"emitted_flux_w": 6.86},
            "rigs": [{"id": "rig6", "rig": {"cameras": [camera("cam_0"), camera("cam_1")]}}],
            "exposures": [{"rig": "rig6", "frame": "target", "exposure_ms": 20.0, "gain": 1.0}],
            "assumptions": ["f/4 lenses"]
        });
        let path = dir.join("station.json");
        std::fs::write(&path, doc.to_string()).unwrap();
        path
    }

    #[test]
    fn an_import_lands_in_the_project_and_replaces_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let doc = document(dir.path());
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        let ImportOutcome::Imported { report, files } = import(&doc, &project, false).unwrap()
        else {
            panic!("a fresh project takes the import");
        };
        assert!(files.contains(&"lights.json".to_owned()), "{files:?}");
        assert!(
            files.iter().any(|f| f.starts_with("photometric_")),
            "{files:?}"
        );
        assert_eq!(report.lights, project.join("lights.json"));
        assert!(
            report
                .rigs
                .iter()
                .all(|r| r.photometric.starts_with(&project) && r.photometric.is_file())
        );
        // Again: nothing is written without leave, then everything is.
        let ImportOutcome::WouldReplace { files: taken } = import(&doc, &project, false).unwrap()
        else {
            panic!("the second import would replace the first");
        };
        assert_eq!(taken, files);
        assert!(matches!(
            import(&doc, &project, true).unwrap(),
            ImportOutcome::Imported { .. }
        ));
    }

    #[test]
    fn a_refused_document_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("station.json");
        std::fs::write(&bad, r#"{"version": 99}"#).unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        assert!(import(&bad, &project, false).is_err());
        assert_eq!(std::fs::read_dir(&project).unwrap().count(), 0);
    }
}
