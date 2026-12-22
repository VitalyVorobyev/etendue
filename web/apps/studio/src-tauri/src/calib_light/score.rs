//! *Score this cell* (ADR 0014): the open cell, as edited, written as the station files
//! calib-light's `POST /api/cell/score` reads, then posted to the server the shell started.
//!
//! The files say explicitly what etendue would otherwise take by default, because calib-light
//! reads only what is written and has defaults of its own:
//! - **the scene**, with its robot manifests and part meshes as absolute paths;
//! - **the scenario**, as the tool pose of the robot carrying the target at every capture (a
//!   `ptp_pose` and a `capture` each), from the bake: calib-light reads poses, not joints, and a
//!   joint move would otherwise be lost;
//! - **the photometric document** with the studio's blur overrides, its sensor inline, the bit
//!   depth and conversion gain etendue would use (12 bits; the full well at the top code), and a
//!   flat QE curve where the sensor gives only a peak QE. calib-light needs a fixed exposure.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use etendue_scene::ScenarioSpec;
use etendue_synth::photometry::{DEFAULT_BITS, Exposure, Photometric};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::docs;
use crate::photometric::PhotometricRequest;

/// What to score: the open cell as edited.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScoreRequest {
    /// The scene, as edited in the studio.
    pub scene: Value,
    /// The scene file it was read from, if any: its paths resolve relative to it.
    pub origin: Option<PathBuf>,
    /// The scenario, as edited.
    pub scenario: ScenarioSpec,
    /// The cell's photometric document and the studio's overrides of it.
    pub photometric: PhotometricRequest,
}

/// The files written for one score, in a scratch folder.
#[derive(Clone, Debug)]
pub struct StationFiles {
    pub scene: PathBuf,
    pub scenario: PathBuf,
    pub photometric: PathBuf,
}

impl StationFiles {
    /// The request body `POST /api/cell/score` takes: the station's files, scored in its own cell.
    pub fn body(&self) -> Value {
        json!({
            "station": {
                "scene": self.scene,
                "scenario": self.scenario,
                "photometric": self.photometric,
            }
        })
    }
}

/// A relative `path` of a scene in `dir`, made absolute.
fn absolute(dir: &Path, path: &str) -> String {
    let p = Path::new(path);
    if p.is_absolute() {
        path.to_owned()
    } else {
        dir.join(p).to_string_lossy().into_owned()
    }
}

/// Make the scene's paths (robot manifests, part meshes), written relative to `dir`, absolute.
fn absolutize(scene: &mut Value, dir: &Path) {
    for (list, key) in [("robots", "manifest"), ("parts", "mesh")] {
        for item in scene
            .get_mut(list)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if let Some(p) = item.get(key).and_then(Value::as_str) {
                item[key] = Value::String(absolute(dir, p));
            }
        }
    }
}

/// The photometric document as calib-light must read it (module docs).
///
/// # Errors
///
/// An automatic exposure, or a sensor without a full well.
pub fn explicit_photometric(settings: &Photometric) -> Result<Value> {
    if let Exposure::Auto { .. } = settings.exposure {
        bail!(
            "calib-light predicts at a fixed exposure, and this photometric document meters \
             automatically: give it a fixed exposure (Render this pose shows its value)"
        );
    }
    let well = settings
        .sensor
        .well_depth_e
        .ok_or_else(|| anyhow!("the photometric document's sensor has no full well"))?;
    let bits = settings.bits.unwrap_or(DEFAULT_BITS);
    let full_scale = f64::from((1u32 << bits) - 1) - settings.black_level_dn;
    let mut doc = serde_json::to_value(settings)?;
    doc["bits"] = json!(bits);
    doc["gain_dn_per_electron"] = json!(settings.gain_dn_per_electron.unwrap_or(full_scale / well));
    if settings.sensor.qe_curve.is_none()
        && let Some(qe) = settings.sensor.peak_qe
    {
        doc["sensor"]["qe_curve"] = json!([[300.0, qe], [1100.0, qe]]);
    }
    Ok(doc)
}

/// The robot the scene's first target hangs from, by id (`<robot>/<link>`).
fn target_robot(scene: &Value) -> Result<String> {
    let parent = scene["targets"][0]["parent"]
        .as_str()
        .ok_or_else(|| anyhow!("the cell has no target"))?;
    match parent.split_once('/') {
        Some((robot, _)) => Ok(robot.to_owned()),
        None => bail!(
            "calib-light scores a target carried by a robot; this cell's target hangs from `{parent}`"
        ),
    }
}

/// The scenario as calib-light reads it: the carrying robot's tool pose at every capture.
fn capture_scenario(
    loaded: &etendue_cli::Loaded,
    scenario: &ScenarioSpec,
    robot: &str,
) -> Result<Value> {
    let r = loaded
        .scene
        .robots
        .iter()
        .position(|x| x.id == robot)
        .ok_or_else(|| anyhow!("the target's robot `{robot}` is not in the scene"))?;
    let baked = etendue_kinematics::bake(&loaded.scene, scenario, &loaded.models)
        .map_err(|e| anyhow!("scenario: {e}"))?;
    let model = &loaded.models[r];
    let links = model.links();
    let rows = etendue_scene::export::captures(
        &baked,
        robot,
        &links[model.base_link()],
        &links[model.tcp_link()],
    )?;
    if rows.captures.is_empty() {
        bail!("the scenario has no captures");
    }
    let steps: Vec<Value> = rows
        .captures
        .iter()
        .flat_map(|c| {
            [
                json!({"type": "ptp_pose", "robot": robot, "base_se3_tool": c.base_se3_tool}),
                json!({"type": "capture", "id": c.capture}),
            ]
        })
        .collect();
    Ok(json!({
        "version": 1,
        "dt": scenario.dt,
        "description": format!("{} captures of `{robot}`, from the studio", rows.captures.len()),
        "steps": steps,
    }))
}

/// Write the station files of `request` into the folder `dir`. `library` is the robot library.
///
/// # Errors
///
/// A manifest found nowhere, a scenario that does not bake, a target not on a robot, or a
/// photometric document calib-light cannot read.
pub fn station_files(
    request: &ScoreRequest,
    dir: &Path,
    library: Option<&Path>,
) -> Result<StationFiles> {
    let settings = request
        .photometric
        .resolve()?
        .context("calib-light needs a photometric document of the cell")?;
    let photometric = explicit_photometric(&settings)?;
    let robot = target_robot(&request.scene)?;
    let mut scene = request.scene.clone();
    docs::rebase_paths(
        &mut scene,
        request.origin.as_deref().and_then(Path::parent),
        dir,
        library,
    )?;
    let dir = dunce::canonicalize(dir).with_context(|| dir.display().to_string())?;
    absolutize(&mut scene, &dir);
    let files = StationFiles {
        scene: dir.join("scene.json"),
        scenario: dir.join("scenario.json"),
        photometric: dir.join("photometric.json"),
    };
    docs::write_json(&files.scene, &scene)?;
    let loaded = etendue_cli::load(&files.scene)?;
    docs::write_json(
        &files.scenario,
        &capture_scenario(&loaded, &request.scenario, &robot)?,
    )?;
    docs::write_json(&files.photometric, &photometric)?;
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
    }

    fn sensor_doc(dir: &Path, exposure: Value) -> PathBuf {
        let path = dir.join("photometric.json");
        let doc = json!({
            "sensor": {"pixel_pitch_m": 4.8e-6, "resolution": [720, 540], "well_depth_e": 20000.0,
                       "read_noise_e": 7.0, "peak_qe": 0.5},
            "wavelength_nm": 405.0,
            "exposure": exposure,
        });
        std::fs::write(&path, doc.to_string()).unwrap();
        path
    }

    fn request(ex: &Path, document: PathBuf) -> ScoreRequest {
        let read = |f: &str| std::fs::read_to_string(ex.join(f)).unwrap();
        ScoreRequest {
            scene: serde_json::from_str(&read("scene.json")).unwrap(),
            origin: Some(ex.join("scene.json")),
            scenario: serde_json::from_str(&read("scenario.json")).unwrap(),
            photometric: serde_json::from_value(json!({"document": document})).unwrap(),
        }
    }

    #[test]
    fn the_photometric_document_states_what_etendue_would_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = sensor_doc(dir.path(), json!({"type": "fixed", "exposure_s": 0.002}));
        let settings = etendue_cli::render::photometric::read(&path).unwrap();
        let doc = explicit_photometric(&settings).unwrap();
        assert_eq!(doc["bits"], 12);
        assert!((doc["gain_dn_per_electron"].as_f64().unwrap() - 4095.0 / 20000.0).abs() < 1e-12);
        assert_eq!(
            doc["sensor"]["qe_curve"],
            json!([[300.0, 0.5], [1100.0, 0.5]])
        );
        assert_eq!(doc["exposure"]["exposure_s"], 0.002);
        let auto = sensor_doc(
            dir.path(),
            json!({"type": "auto", "min_s": 1e-5, "max_s": 0.1}),
        );
        let settings = etendue_cli::render::photometric::read(&auto).unwrap();
        let e = explicit_photometric(&settings).unwrap_err();
        assert!(format!("{e:#}").contains("fixed exposure"), "{e:#}");
    }

    #[test]
    fn a_ring_grid_cell_is_written_as_calib_light_reads_it() {
        let repo = repo();
        let ex = repo.join("examples/ringgrid_cover_ur5e");
        let docs_dir = tempfile::tempdir().unwrap();
        let doc = sensor_doc(
            docs_dir.path(),
            json!({"type": "fixed", "exposure_s": 0.002}),
        );
        let out = tempfile::tempdir().unwrap();
        let files = station_files(&request(&ex, doc), out.path(), Some(&repo)).unwrap();
        let scene: Value =
            serde_json::from_str(&std::fs::read_to_string(&files.scene).unwrap()).unwrap();
        let manifest = Path::new(scene["robots"][0]["manifest"].as_str().unwrap());
        assert!(
            manifest.is_absolute() && manifest.is_file(),
            "{}",
            manifest.display()
        );
        let scenario: Value =
            serde_json::from_str(&std::fs::read_to_string(&files.scenario).unwrap()).unwrap();
        let steps = scenario["steps"].as_array().unwrap();
        let source: Value =
            serde_json::from_str(&std::fs::read_to_string(ex.join("scenario.json")).unwrap())
                .unwrap();
        let captures = source["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["type"] == "capture")
            .count();
        assert_eq!(steps.len(), 2 * captures);
        assert_eq!(steps[0]["type"], "ptp_pose");
        assert!(steps[0]["base_se3_tool"]["translation"].is_array());
        assert_eq!(steps[1]["type"], "capture");
        assert_eq!(files.body()["station"]["scene"], json!(files.scene));
    }

    #[test]
    fn relative_paths_become_absolute_and_absolute_ones_stay() {
        let dir = std::env::temp_dir().join("cells").join("a");
        let abs = std::env::temp_dir().join("x.glb");
        let mut scene = json!({
            "robots": [{"manifest": "../robots/ur5e/robot.json"}],
            "parts": [{"mesh": "meshes/stand.glb"}, {"mesh": abs}, {"id": "no mesh"}],
        });
        absolutize(&mut scene, &dir);
        assert_eq!(
            scene["robots"][0]["manifest"],
            json!(dir.join("../robots/ur5e/robot.json"))
        );
        assert_eq!(
            scene["parts"][0]["mesh"],
            json!(dir.join("meshes/stand.glb"))
        );
        assert_eq!(scene["parts"][1]["mesh"], json!(abs));
        assert!(scene["parts"][2].get("mesh").is_none());
    }

    #[test]
    fn a_target_off_the_robot_is_refused() {
        let e = target_robot(&json!({"targets": [{"parent": "world"}]})).unwrap_err();
        assert!(format!("{e}").contains("carried by a robot"), "{e}");
        assert_eq!(
            target_robot(&json!({"targets": [{"parent": "ur5e/tool0"}]})).unwrap(),
            "ur5e"
        );
    }
}
