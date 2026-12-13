//! A real calibration's configuration: changes to calibration-rs's default for the manifest's
//! workflow (`vcal run --config`'s file), checked at the boundary with calibration-rs, and, under
//! [`DETECTOR`], changes to the manifest's detector settings.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use vision_calibration_dataset::{DatasetSpec, ProblemKind, TargetSpec};
use vision_calibration_pipeline::dataset_runner::CalibrationConfig;
use vision_calibration_pipeline::{
    laserline_device as ld, planar_intrinsics as pi, rig_extrinsics as re, rig_handeye as rh,
    rig_handeye_laserline as rl, rig_laserline_device as rd, single_cam_handeye as sh,
};

use crate::calibrate::config;

/// The key of a configuration that holds changes to the manifest's detector settings
/// (calibration-rs's `[detector]` table, `DetectorSpec`), such as
/// `detector.ringgrid.distortion_aware = {}`; `vcal run --config` has no such key (calibration-rs
/// reads the detector settings from the manifest only), so etendue lays it over the manifest's.
pub const DETECTOR: &str = "detector";

/// Read a configuration file: TOML, or JSON by its `.json` extension, as `vcal run --config`
/// reads one. The changes are calibration-rs's config keys (`handeye_init.handeye_mode`,
/// `camera.model.sensor`, `target.cover`, …), not wrapped in the topology, and under [`DETECTOR`]
/// changes to the manifest's detector settings.
///
/// # Errors
///
/// If the file does not read or parse, or is not a table.
pub fn read_config(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading calibration config {}", path.display()))?;
    let value: Value = if path.extension().is_some_and(|e| e == "json") {
        serde_json::from_str(&text)
    } else {
        toml::from_str(&text).map_err(serde::de::Error::custom)
    }
    .with_context(|| format!("parsing calibration config {}", path.display()))?;
    if !value.is_object() {
        bail!("{}: a calibration config is a table", path.display());
    }
    Ok(value)
}

/// calibration-rs's configuration of a `topology` calibration: its default with `patch` merged in
/// (but its [`DETECTOR`] part, which [`detector_spec`] reads). Every key of the patch must be one
/// calibration-rs reads (`strict`). A key set to a default
/// that calibration-rs leaves out when it writes the config back (calibration-rs 1.1.0's
/// `rig.pose_averaging = {kind = "mean"}`, `intrinsics_init.hold_fixed_k1_k2 = false`) is
/// refused too: give only what differs from the default.
///
/// # Errors
///
/// A key calibration-rs does not read, a value of the wrong type, or a topology etendue does not
/// calibrate.
pub fn calibration_config(topology: ProblemKind, patch: &Value) -> Result<CalibrationConfig> {
    let what = || format!("the {topology:?} calibration config");
    let mut patch = patch.clone();
    if let Some(p) = patch.as_object_mut() {
        p.remove(DETECTOR);
    }
    let patch = &patch;
    anyhow::Ok(match topology {
        ProblemKind::PlanarIntrinsics => {
            CalibrationConfig::PlanarIntrinsics(config::<pi::PlanarIntrinsicsConfig>(patch)?)
        }
        ProblemKind::SingleCamHandeye => {
            CalibrationConfig::SingleCamHandeye(config::<sh::SingleCamHandeyeConfig>(patch)?)
        }
        ProblemKind::LaserlineDevice => {
            CalibrationConfig::LaserlineDevice(config::<ld::LaserlineDeviceConfig>(patch)?)
        }
        ProblemKind::RigExtrinsics => {
            CalibrationConfig::RigExtrinsics(config::<re::RigExtrinsicsConfig>(patch)?)
        }
        ProblemKind::RigHandeye => {
            CalibrationConfig::RigHandeye(config::<rh::RigHandeyeConfig>(patch)?)
        }
        ProblemKind::RigLaserlineDevice => {
            CalibrationConfig::RigLaserlineDevice(config::<rd::RigLaserlineDeviceConfig>(patch)?)
        }
        ProblemKind::RigHandeyeLaserline => {
            CalibrationConfig::RigHandeyeLaserline(config::<rl::RigHandeyeLaserlineConfig>(patch)?)
        }
        other => bail!("a {other:?} dataset, which etendue does not calibrate"),
    })
    .with_context(what)
}

/// The manifest `spec` with the [`DETECTOR`] part of a configuration `patch` laid over its
/// detector settings; `spec` itself without one.
///
/// # Errors
///
/// A detector key calibration-rs does not read, or the distortion-aware ring-grid pass
/// (`detector.ringgrid.distortion_aware`) for a target that is not a ring grid, where
/// calibration-rs would ignore it.
pub fn detector_spec(spec: &DatasetSpec, patch: Option<&Value>) -> Result<DatasetSpec> {
    let Some(detector) = patch.and_then(|p| p.get(DETECTOR)) else {
        return Ok(spec.clone());
    };
    let mut spec = spec.clone();
    spec.detector = Some(crate::calibrate::detector(
        spec.detector.as_ref(),
        detector,
    )?);
    if distortion_aware(&spec) && !matches!(spec.target, TargetSpec::Ringgrid { .. }) {
        bail!(
            "`detector.ringgrid.distortion_aware` re-detects ring grids through the calibrated \
             lens; this dataset's target is not a ring grid"
        );
    }
    Ok(spec)
}

/// Whether the manifest `spec` asks for calibration-rs's distortion-aware ring-grid pass
/// (`detector.ringgrid.distortion_aware`).
#[must_use]
pub fn distortion_aware(spec: &DatasetSpec) -> bool {
    spec.detector
        .as_ref()
        .and_then(|d| d.ringgrid.as_ref())
        .is_some_and(|r| r.distortion_aware.is_some())
}

/// `spec` without the distortion-aware pass: the plain detections a distortion-aware run made
/// first, which calibration-rs's input builders read (they refuse the pass).
#[must_use]
pub(crate) fn plain(spec: &DatasetSpec) -> DatasetSpec {
    let mut spec = spec.clone();
    if let Some(r) = spec.detector.as_mut().and_then(|d| d.ringgrid.as_mut()) {
        r.distortion_aware = None;
    }
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_patch_reaches_the_workflows_config_and_an_unknown_key_is_refused() {
        let patch = json!({
            "handeye_init": {"handeye_mode": "eye_to_hand"},
            "camera": {"model": {"projection": "pinhole", "distortion": "brown_conrady5",
                                 "sensor": "scheimpflug"}},
        });
        let CalibrationConfig::RigHandeye(c) =
            calibration_config(ProblemKind::RigHandeye, &patch).unwrap()
        else {
            panic!("a rig hand-eye config");
        };
        let back = serde_json::to_value(&c).unwrap();
        assert_eq!(back["handeye_init"]["handeye_mode"], "eye_to_hand");
        assert_eq!(back["camera"]["model"]["sensor"], "scheimpflug");
        let e = calibration_config(ProblemKind::RigHandeye, &json!({"handeye": {"mode": 1}}))
            .unwrap_err();
        assert!(format!("{e:#}").contains("`handeye`"), "{e:#}");
    }

    /// A configuration's `detector` part goes to the manifest's detector settings, not to the
    /// workflow's config; on a target that is not a ring grid the distortion-aware pass is refused.
    #[test]
    fn the_detector_part_goes_to_the_manifest() {
        let patch = json!({
            "handeye_init": {"handeye_mode": "eye_to_hand"},
            "detector": {"ringgrid": {"distortion_aware": {}}},
        });
        calibration_config(ProblemKind::RigHandeye, &patch).unwrap();
        let manifest = |target: Value| -> DatasetSpec {
            serde_json::from_value(json!({
                "version": 1,
                "topology": "planar_intrinsics",
                "cameras": [{"id": "cam0", "images": {"kind": "list", "paths": ["0.png"]}}],
                "target": target,
                "detector": {"ringgrid": {"center_method": "photometric"}},
            }))
            .unwrap()
        };
        let ring = manifest(json!({
            "kind": "ringgrid", "pitch_m": 0.008, "rows": 16, "long_row_cols": 10,
            "marker_outer_radius_m": 0.0048, "marker_inner_radius_m": 0.0032,
            "marker_ring_width_m": 0.0011,
        }));
        assert!(!distortion_aware(&ring));
        let on = detector_spec(&ring, Some(&patch)).unwrap();
        assert!(distortion_aware(&on));
        assert!(!distortion_aware(&plain(&on)));
        assert!(!distortion_aware(&detector_spec(&ring, None).unwrap()));
        let typo = json!({"detector": {"ringgrid": {"distortion_awre": {}}}});
        assert!(detector_spec(&ring, Some(&typo)).is_err());
        let board = manifest(json!({
            "kind": "chessboard", "rows": 7, "cols": 9, "square_size_m": 0.02,
        }));
        let e = detector_spec(&board, Some(&patch)).unwrap_err();
        assert!(format!("{e:#}").contains("not a ring grid"), "{e:#}");
    }

    #[test]
    fn toml_and_json_files_read_alike() {
        let dir = std::env::temp_dir().join(format!("etendue-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let toml = dir.join("c.toml");
        std::fs::write(&toml, "[handeye_init]\nhandeye_mode = \"eye_to_hand\"\n").unwrap();
        let json = dir.join("c.json");
        std::fs::write(
            &json,
            r#"{"handeye_init": {"handeye_mode": "eye_to_hand"}}"#,
        )
        .unwrap();
        assert_eq!(read_config(&toml).unwrap(), read_config(&json).unwrap());
        std::fs::write(&json, "[1]").unwrap();
        assert!(read_config(&json).is_err());
    }
}
