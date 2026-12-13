//! The configuration changes a replay calibrates with: the real run's (`real calibrate
//! --config`), for the workflow the replay runs, without the run's cover setting.
//!
//! A hand-eye run's changes are its workflow's, which the replay runs. A laser hand-eye run
//! (`rig_handeye_laserline`) is replayed as a rig hand-eye by its target images; its changes'
//! `handeye` part is exactly calibration-rs's `rig_handeye` configuration (the hand-eye mode, the
//! camera model, the reference camera), and is what the replay takes, with the run's detector
//! settings (`detector`, which the target images were detected with). The cover setting
//! (`target.cover`) is the replay's own ([`super::CoverModel`]): it is taken out and reported.

use serde_json::{Value, json};
use vision_calibration_dataset::ProblemKind;

use crate::real::DETECTOR;

/// What [`replay_patch`] gives: the changes the replay calibrates with, and the run's cover
/// setting it took out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplayPatch {
    pub patch: Option<Value>,
    pub run_cover: Option<Value>,
}

/// The changes a replay of a `topology` run calibrated with `config` takes (module docs).
#[must_use]
pub fn replay_patch(topology: ProblemKind, config: Option<&Value>) -> ReplayPatch {
    let Some(config) = config else {
        return ReplayPatch::default();
    };
    let mut patch = match topology {
        ProblemKind::RigHandeyeLaserline => {
            let mut patch = config.get("handeye").cloned().unwrap_or_else(|| json!({}));
            if let (Some(p), Some(d)) = (patch.as_object_mut(), config.get(DETECTOR)) {
                p.insert(DETECTOR.to_owned(), d.clone());
            }
            patch
        }
        _ => config.clone(),
    };
    let run_cover = patch
        .get_mut("target")
        .and_then(Value::as_object_mut)
        .and_then(|t| t.remove("cover"));
    let empty = patch.as_object().is_some_and(serde_json::Map::is_empty);
    ReplayPatch {
        patch: (!empty).then_some(patch),
        run_cover,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::real::calibration_config;

    #[test]
    fn a_hand_eye_run_keeps_its_changes_without_its_cover() {
        let config = json!({
            "handeye_init": {"handeye_mode": "eye_to_hand"},
            "target": {"cover": {"thickness_m": 0.002}}
        });
        let p = replay_patch(ProblemKind::RigHandeye, Some(&config));
        assert_eq!(
            p.patch,
            Some(json!({"handeye_init": {"handeye_mode": "eye_to_hand"}, "target": {}}))
        );
        assert_eq!(p.run_cover, Some(json!({"thickness_m": 0.002})));
        assert_eq!(
            replay_patch(ProblemKind::RigHandeye, None),
            ReplayPatch::default()
        );
    }

    /// A laser run's `handeye` part is the rig hand-eye's configuration: an eye-to-hand
    /// Scheimpflug run is replayed eye-to-hand with its camera model.
    #[test]
    fn a_laser_run_is_replayed_with_its_hand_eye_part() {
        let handeye = json!({
            "handeye_init": {"handeye_mode": "eye_to_hand"},
            "camera": {"model": {"sensor": "scheimpflug"}},
            "rig": {"reference_camera_idx": 1}
        });
        let config = json!({"handeye": handeye, "laserline": {}});
        // The laser workflow reads it whole.
        calibration_config(ProblemKind::RigHandeyeLaserline, &config).unwrap();
        let p = replay_patch(ProblemKind::RigHandeyeLaserline, Some(&config));
        assert_eq!(p.patch.as_ref(), Some(&handeye));
        // And the replay's workflow reads its part.
        calibration_config(ProblemKind::RigHandeye, p.patch.as_ref().unwrap()).unwrap();
        let none = replay_patch(
            ProblemKind::RigHandeyeLaserline,
            Some(&json!({"laserline": {}})),
        );
        assert_eq!(none, ReplayPatch::default());
        // The run's detector settings come along: its target images were detected with them.
        let detector = json!({"ringgrid": {"distortion_aware": {}}});
        let p = replay_patch(
            ProblemKind::RigHandeyeLaserline,
            Some(&json!({"handeye": handeye, "detector": detector})),
        );
        let mut expected = handeye.clone();
        expected["detector"] = detector.clone();
        assert_eq!(p.patch, Some(expected));
        let p = replay_patch(
            ProblemKind::RigHandeye,
            Some(&json!({"detector": detector})),
        );
        assert_eq!(p.patch, Some(json!({"detector": detector})));
    }
}
