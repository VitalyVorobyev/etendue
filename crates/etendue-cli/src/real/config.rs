//! A real calibration's configuration: changes to calibration-rs's default for the manifest's
//! workflow (`vcal run --config`'s file), checked at the boundary with calibration-rs.

use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;
use vision_calibration_dataset::ProblemKind;
use vision_calibration_pipeline::dataset_runner::CalibrationConfig;
use vision_calibration_pipeline::{
    laserline_device as ld, planar_intrinsics as pi, rig_extrinsics as re, rig_handeye as rh,
    rig_handeye_laserline as rl, rig_laserline_device as rd, single_cam_handeye as sh,
};

use crate::calibrate::config;

/// Read a configuration file: TOML, or JSON by its `.json` extension, as `vcal run --config`
/// reads one. The changes are calibration-rs's config keys (`handeye_init.handeye_mode`,
/// `camera.model.sensor`, `target.cover`, …), not wrapped in the topology.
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

/// calibration-rs's configuration of a `topology` calibration: its default with `patch` merged in.
/// Every key of the patch must be one calibration-rs reads (`strict`). A key set to a default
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
