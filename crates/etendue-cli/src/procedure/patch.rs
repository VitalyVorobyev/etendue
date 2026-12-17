//! A stage's options as calibration-rs's config: a patch over the workflow's defaults, every
//! option routed to where calibration-rs reads it (and checked to be read).
//!
//! calibration-rs 1.0 groups its configs by stage, and each stage has its own reprojection loss.
//! A stage's robust loss here is the loss of every reprojection residual its workflow has.

use anyhow::Result;
use etendue_scene::{Loss, Problem, Stage};
use serde_json::{Value, json};
use vision_calibration_dataset::TargetCoverSpec;

use crate::calibrate::handeye_mode;
#[cfg(doc)]
use crate::calibrate::workflow_cover;

fn loss_json(l: Loss) -> Value {
    match l {
        Loss::None => json!({"kind": "none"}),
        Loss::Huber { scale } => json!({"kind": "huber", "scale": scale}),
        Loss::Cauchy { scale } => json!({"kind": "cauchy", "scale": scale}),
        Loss::Arctan { scale } => json!({"kind": "arctan", "scale": scale}),
    }
}

/// Set `value` at `path` in `v` (creating objects), when there is a value.
fn put(v: &mut Value, path: &[&str], value: Option<Value>) {
    let Some(value) = value else { return };
    let mut at = v;
    for key in &path[..path.len() - 1] {
        at = at
            .as_object_mut()
            .expect("an object")
            .entry(*key)
            .or_insert_with(|| json!({}));
    }
    at[path[path.len() - 1]] = value;
}

/// calibration-rs's config patch for `s` (see [`Freedoms`] for where each option goes).
pub(super) fn patch(s: &Stage, eye_in_hand: bool, scheimpflug: bool) -> Value {
    let mut camera = json!({});
    if scheimpflug {
        camera["model"] = json!({"sensor": "scheimpflug"});
    }
    if let Some(m) = &s.model {
        // An untilted model has no tilt to hold: its sensor list is moot, and calibration-rs
        // refuses one.
        let sensor = if scheimpflug { &m.fix.sensor } else { &None };
        for (slot, list) in [
            ("intrinsics", &m.fix.intrinsics),
            ("distortion", &m.fix.distortion),
            ("sensor", sensor),
        ] {
            put(&mut camera, &["fix", slot], list.as_ref().map(|l| json!(l)));
        }
    }
    let camera = (camera != json!({})).then_some(camera);
    let f = &s.free;
    // calibration-rs's `RobotPoseConfig`: held exactly, or refined (with its prior's sigmas).
    let robot = if f.refine_robot_poses == Some(false) {
        Some(json!({"kind": "exact"}))
    } else {
        let mut robot = json!({});
        put(
            &mut robot,
            &["rot_sigma"],
            f.robot_rot_sigma_rad.map(Value::from),
        );
        put(
            &mut robot,
            &["trans_sigma"],
            f.robot_trans_sigma_m.map(Value::from),
        );
        (robot != json!({}) || f.refine_robot_poses.is_some()).then(|| {
            robot["kind"] = json!("refine");
            robot
        })
    };
    let solver = s
        .solver
        .as_ref()
        .and_then(|c| c.max_iters)
        .map(|n| json!({"max_iters": n}));
    let loss = s.solver.as_ref().and_then(|c| c.robust_loss).map(loss_json);
    // The loss at each of the workflow's stages.
    let losses = |v: &mut Value, stages: &[&str]| {
        for stage in stages {
            put(v, &[stage, "reprojection_loss"], loss.clone());
        }
    };
    let mut handeye_init = json!({"handeye_mode": handeye_mode(eye_in_hand)});
    put(
        &mut handeye_init,
        &["min_motion_angle_deg"],
        f.min_motion_angle_deg.map(Value::from),
    );
    let rig_handeye = |v: &mut Value| {
        put(v, &["handeye_init"], Some(handeye_init.clone()));
        put(v, &["camera"], camera.clone());
        put(
            v,
            &["rig", "refine_intrinsics"],
            f.refine_intrinsics.map(Value::from),
        );
        put(
            v,
            &["rig", "refine_sensor"],
            f.refine_sensor.map(Value::from),
        );
        if s.problem == Problem::RigHandeye {
            put(
                v,
                &["handeye_optimize", "refine_cam_se3_rig"],
                f.refine_rig.map(Value::from),
            );
        }
        put(v, &["handeye_optimize", "robot_poses"], robot.clone());
        put(v, &["solver"], solver.clone());
        losses(v, &["intrinsics_optimize", "rig", "handeye_optimize"]);
    };
    let mut v = json!({});
    match s.problem {
        Problem::SingleCamHandeye => {
            put(&mut v, &["handeye_init"], Some(handeye_init.clone()));
            put(&mut v, &["camera"], camera);
            put(&mut v, &["handeye_optimize", "robot_poses"], robot);
            put(&mut v, &["solver"], solver);
            losses(&mut v, &["intrinsics_optimize", "handeye_optimize"]);
        }
        Problem::RigHandeye => rig_handeye(&mut v),
        Problem::RigHandeyeLaserline => {
            let mut he = json!({});
            rig_handeye(&mut he);
            v["handeye"] = he;
            put(
                &mut v,
                &["joint_optimize", "fix_handeye"],
                f.fix_handeye.map(Value::from),
            );
            put(
                &mut v,
                &["joint_optimize", "fix_target_pose"],
                f.fix_target.map(Value::from),
            );
            put(&mut v, &["joint_optimize", "robot_poses"], robot);
            put(&mut v, &["solver"], solver);
            losses(&mut v, &["joint_optimize"]);
        }
        Problem::LaserlineDevice => {
            put(&mut v, &["camera"], camera);
            put(
                &mut v,
                &["optimize", "fix_poses"],
                f.fix_poses.as_ref().map(|p| json!(p)),
            );
            put(
                &mut v,
                &["optimize", "fix_plane"],
                f.fix_plane.map(Value::from),
            );
            put(&mut v, &["solver"], solver);
            losses(&mut v, &["optimize"]);
        }
        Problem::PlanarIntrinsics => {
            put(&mut v, &["camera"], camera);
            put(
                &mut v,
                &["optimize", "fix_poses"],
                f.fix_poses.as_ref().map(|p| json!(p)),
            );
            put(&mut v, &["solver"], solver);
            losses(&mut v, &["optimize"]);
        }
        Problem::RigExtrinsics => {
            put(&mut v, &["camera"], camera);
            put(
                &mut v,
                &["rig", "refine_intrinsics"],
                f.refine_intrinsics.map(Value::from),
            );
            put(
                &mut v,
                &["rig", "refine_sensor"],
                f.refine_sensor.map(Value::from),
            );
            put(&mut v, &["solver"], solver);
            losses(&mut v, &["intrinsics_optimize", "rig"]);
        }
    }
    v
}

/// `v` with the cover `spec` its workflow is given ([`workflow_cover`]), where calibration-rs
/// reads it: `target.cover`, or `handeye.target.cover` in the joint laser workflow; and, for a
/// laser line read on the pattern under it, each camera's laser apex (`apexes`, in the
/// workflow's camera order, [`crate::calibrate::pattern_apexes`]): `laser_apex` of the laserline
/// device, `laserline.laser_apexes_cam` of the joint laser workflow.
pub(super) fn apply_cover(
    mut v: Value,
    problem: Problem,
    spec: Option<&TargetCoverSpec>,
    apexes: Option<&[[f64; 3]]>,
) -> Result<Value> {
    let path: &[&str] = if problem == Problem::RigHandeyeLaserline {
        &["handeye", "target", "cover"]
    } else {
        &["target", "cover"]
    };
    put(&mut v, path, spec.map(serde_json::to_value).transpose()?);
    match (problem, apexes) {
        (Problem::LaserlineDevice, Some(apexes)) => {
            put(&mut v, &["laser_apex"], apexes.first().map(|a| json!(a)));
        }
        (Problem::RigHandeyeLaserline, Some(apexes)) => {
            put(
                &mut v,
                &["laserline", "laser_apexes_cam"],
                Some(json!(apexes)),
            );
        }
        _ => {}
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procedure::stage;
    use etendue_scene::Problem;
    use serde_json::json;

    /// `patch` routes every option a workflow takes (`Problem::takes`, the table validation and
    /// the studio read) into calibration-rs's config, where calibration-rs reads it, and no
    /// option the workflow does not take.
    #[test]
    fn every_option_a_workflow_takes_reaches_its_config_and_no_other() {
        let value = |key: &str| match key {
            "fix_poses" => json!([0]),
            "robot_rot_sigma_rad" | "robot_trans_sigma_m" | "min_motion_angle_deg" => json!(0.5),
            _ => json!(true),
        };
        for problem in Problem::ALL {
            let bare = stage("s", problem);
            let base = patch(&bare, true, true);
            crate::calibrate::check_config(problem, &base).unwrap();
            for key in etendue_scene::FREEDOM_KEYS {
                let mut s = bare.clone();
                s.free = serde_json::from_value(json!({ key: value(key) })).unwrap();
                let with = patch(&s, true, true);
                if problem.takes(key) {
                    assert_ne!(with, base, "{key} does not reach {problem:?}'s config");
                    crate::calibrate::check_config(problem, &with)
                        .unwrap_or_else(|e| panic!("{key} on {problem:?}: {e:#}"));
                } else {
                    assert_eq!(
                        with, base,
                        "{key} changes {problem:?}'s config, which does not take it"
                    );
                }
            }
        }
    }

    /// A stage's solver options reach every workflow's config, a robust loss at each stage of it
    /// (over the default's own, which can be another kind: Huber over `none`, `none` over Huber).
    #[test]
    fn a_stages_solver_options_reach_every_workflows_config() {
        for loss in [Loss::None, Loss::Cauchy { scale: 2.0 }] {
            for problem in Problem::ALL {
                let mut s = stage("s", problem);
                s.solver = Some(etendue_scene::SolverChoice {
                    max_iters: Some(7),
                    robust_loss: Some(loss),
                });
                let v = patch(&s, false, false);
                let text = v.to_string();
                assert!(text.contains(r#""max_iters":7"#), "{problem:?}: {text}");
                assert!(
                    text.contains(r#""reprojection_loss""#),
                    "{problem:?}: {text}"
                );
                crate::calibrate::check_config(problem, &v)
                    .unwrap_or_else(|e| panic!("{loss:?} on {problem:?}: {e:#}"));
            }
        }
    }

    /// The cover each workflow is given passes calibration-rs's config check, wherever it goes,
    /// with the laser apexes of a line read on the pattern under it.
    #[test]
    fn a_workflow_s_cover_is_read_by_calibration_rs() {
        use crate::calibrate::{CoverModel, workflow_cover};
        use etendue_scene::LaserScatter;
        let cover = vision_calibration_core::TargetCover::new(0.0015, 1.52).unwrap();
        let apexes = [[0.03, -0.01, 0.002]; 3];
        for problem in Problem::ALL {
            let laser = matches!(
                problem,
                Problem::LaserlineDevice | Problem::RigHandeyeLaserline
            );
            for model in [None, Some(CoverModel::Stated), Some(CoverModel::Estimate)] {
                for scatter in [LaserScatter::CoverTop, LaserScatter::Pattern] {
                    let plain = patch(&stage("s", problem), false, false);
                    let spec = workflow_cover(problem, Some(&cover), Some(scatter), model)
                        .unwrap()
                        .unwrap();
                    let pattern = laser && scatter == LaserScatter::Pattern;
                    let v = apply_cover(
                        plain.clone(),
                        problem,
                        Some(&spec),
                        pattern.then_some(&apexes[..]),
                    )
                    .unwrap();
                    assert_ne!(v, plain, "{model:?} on {problem:?}");
                    let text = v.to_string();
                    assert_eq!(text.contains("apex"), pattern, "{problem:?}: {text}");
                    crate::calibrate::check_config(problem, &v)
                        .unwrap_or_else(|e| panic!("{model:?} on {problem:?}: {e:#} ({v})"));
                }
            }
        }
    }
}
