//! The replay's scene reproduces the calibration it is built from: every ground-truth pixel is
//! the real calibration's projection of calibration-rs's own target point (no rendering), for
//! every board kind a replay draws and both hand-eye topologies; and the photometric sensor
//! takes a calibrated camera (`fx ≠ fy`, a Scheimpflug tilt) with its thin lens.

use etendue_core::optics::thin_lens_optics;
use etendue_scene::{SensorPart, SurfaceSpec};
use etendue_synth::PixelCentre;
use etendue_synth::dataset::{EmitOptions, GtHandeye, RecordedRobot, emit_scene_with};
use etendue_synth::gt::Occlusion;
use etendue_synth::occlusion::Occluders;
use etendue_synth::photometry::{CameraPhotometry, Exposure, Photometric};
use etendue_synth::twin::TwinCamera;
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::CameraParams;
use vision_calibration_dataset::TargetSpec;

use super::cell::{BASE, RIG, TABLE, TCP, replay_scene, station_se3_rig};
use super::document::{LightTable, Noise, Placement, PlacementFrame, TableKind};
use super::poses::{bake, pose_at};
use super::report::{
    Closure, CoverModel, ReplayCalibration, ResidualStats, handeye_errors, invariant_handeye,
};
use super::target::replay_target;

fn params(fx: f64, aspect: f64, tilt: [f64; 2]) -> CameraParams {
    serde_json::from_value(serde_json::json!({
        "projection": {"type": "pinhole"},
        "distortion": {
            "type": "brown_conrady5", "k1": -0.12, "k2": 0.05, "k3": 0.0, "p1": 2e-4, "p2": -1e-4,
            "iters": 8
        },
        "sensor": {"type": "scheimpflug", "tilt_x": tilt[0], "tilt_y": tilt[1]},
        "intrinsics": {"fx": fx, "fy": fx * (1.0 + aspect), "cx": 322.3, "cy": 238.9}
    }))
    .unwrap()
}

fn pose(rx: f64, ry: f64, rz: f64, t: [f64; 3]) -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(t[0], t[1], t[2]),
        UnitQuaternion::from_euler_angles(rx, ry, rz),
    )
}

fn cameras() -> Vec<TwinCamera> {
    let camera = |id: &str, cam_se3_rig: Isometry3<f64>, tilt| TwinCamera {
        id: id.to_owned(),
        params: params(1200.0, 3e-4, tilt),
        resolution: [640, 480],
        cam_se3_rig,
        laser_plane: None,
    };
    vec![
        camera("cam0", Isometry3::identity(), [0.02, -0.01]),
        camera(
            "cam1",
            pose(0.01, -0.08, 0.02, [-0.03, 0.002, 0.004]),
            [-0.015, 0.0],
        ),
    ]
}

/// The robot poses: about the first, turned and moved a little.
fn robot_poses() -> Vec<Isometry3<f64>> {
    let first = pose(0.3, -0.2, 1.1, [0.6, -0.1, 0.4]);
    (0..5)
        .map(|k| {
            let k = f64::from(k);
            first
                * pose(
                    0.03 * k,
                    -0.02 * k,
                    0.05 * k,
                    [0.004 * k, -0.003 * k, 0.002 * k],
                )
        })
        .collect()
}

/// For each board: the hand-eye that puts calibration-rs's target frame 0.4 m in front of the
/// first camera at the first pose, its +Z along the camera's (into the print), as a real
/// calibration has it.
fn closure(board: &TargetSpec, eye_in_hand: bool) {
    let cams = cameras();
    let target = replay_target(board).unwrap();
    let poses = robot_poses();
    // Centre the board: its first point at the top left of the view.
    let c = target
        .calibration_xyz
        .iter()
        .fold(Vector3::zeros(), |a, p| a + p.coords)
        / target.calibration_xyz.len() as f64;
    let rig_se3_target0 = Isometry3::from_parts(
        Translation3::from(Vector3::new(-c.x, -c.y, 0.4)),
        UnitQuaternion::from_euler_angles(0.1, -0.15, 0.05),
    );
    let rig_se3_base = pose(-0.4, 0.2, 2.0, [0.1, 0.3, 1.2]);
    let handeye = if eye_in_hand {
        let gripper_se3_rig = pose(0.05, 0.02, -0.3, [0.01, 0.02, 0.15]);
        GtHandeye::EyeInHand {
            robot: "real".into(),
            tcp_link: TCP.into(),
            gripper_se3_rig,
            base_se3_target: poses[0] * gripper_se3_rig * rig_se3_target0,
        }
    } else {
        GtHandeye::EyeToHand {
            robot: "real".into(),
            tcp_link: TCP.into(),
            rig_se3_base,
            gripper_se3_target: (rig_se3_base * poses[0]).inverse() * rig_se3_target0,
        }
    };
    let table = LightTable {
        inner_radius_m: 0.125,
        outer_radius_m: 0.35,
        power_w: 1.0,
        placement: if eye_in_hand {
            Placement::Fixed {
                frame: PlacementFrame::Rig,
                pose: Isometry3::identity(),
            }
        } else {
            Placement::default()
        },
        kind: TableKind::default(),
    };
    let surface: SurfaceSpec = serde_json::from_value(serde_json::json!({
        "white_reflectance": 0.8, "black_reflectance": 0.04
    }))
    .unwrap();
    let built = replay_scene(
        &cams,
        Some(&handeye),
        &target,
        &target,
        &surface,
        &table,
        &poses[0],
    )
    .unwrap();
    assert_eq!(built.station, !eye_in_hand);
    let baked = bake(&built.scene, &poses).unwrap();
    let prints = crate::prints::of_scene(&built.scene).unwrap();
    let recorded = RecordedRobot {
        robot: "real".into(),
        base: BASE.into(),
        tcp: TCP.into(),
    };
    let bundle = emit_scene_with(
        &built.scene,
        &baked,
        &[],
        &prints,
        &EmitOptions::STANDARD,
        &Occluders::none(),
        Some(&recorded),
    )
    .unwrap();
    assert_eq!(EmitOptions::STANDARD.pixel_centre, PixelCentre::Integer);
    let models: Vec<_> = cams.iter().map(|c| c.params.build().unwrap()).collect();
    let (mut worst, mut seen, mut back) = (0.0f64, 0usize, 0usize);
    for (k, capture) in bundle.gt.captures.iter().enumerate() {
        let rig_se3_target = match &handeye {
            GtHandeye::EyeInHand {
                gripper_se3_rig,
                base_se3_target,
                ..
            } => (poses[k] * gripper_se3_rig).inverse() * base_se3_target,
            GtHandeye::EyeToHand {
                rig_se3_base,
                gripper_se3_target,
                ..
            } => rig_se3_base * poses[k] * gripper_se3_target,
        };
        for (c, view) in capture.views.iter().enumerate() {
            let cam_se3_target = cams[c].cam_se3_rig * rig_se3_target;
            back += view
                .points
                .iter()
                .filter(|p| p.occluded == Some(Occlusion::BackFacing))
                .count();
            for p in view.points.iter().filter(|p| p.visible()) {
                let q = cam_se3_target * target.calibration_xyz[p.point];
                let real = models[c].project_point_c(&q.coords).unwrap();
                let [u, v] = p.pixel.unwrap();
                worst = worst.max((real.x - u).hypot(real.y - v));
                seen += 1;
            }
        }
    }
    let total = target.points.len() * cams.len() * poses.len();
    // The target faces the cameras: no point is back-facing, most are in view.
    assert_eq!(back, 0);
    assert!(seen * 2 >= total, "{seen} of {total} points seen");
    assert!(worst < 1e-6, "{worst} px from the calibration's projection");
}

#[test]
fn the_ground_truth_is_the_calibrations_projection_for_every_kind() {
    let plain: TargetSpec = serde_json::from_value(serde_json::json!({
        "kind": "ringgrid", "pitch_m": 0.004, "rows": 11, "long_row_cols": 9,
        "marker_outer_radius_m": 0.0016, "marker_inner_radius_m": 0.0008,
        "lattice": "rect", "coding": {"plain": {"origin_dots": true}}
    }))
    .unwrap();
    for board in [
        TargetSpec::chessboard(6, 9, 0.01),
        TargetSpec::charuco(5, 7, 0.012, 0.009, "DICT_4X4_50"),
        TargetSpec::ringgrid(0.005, 9, 7, 0.003, 0.002, 0.0007),
        plain,
    ] {
        closure(&board, false);
        closure(&board, true);
    }
}

#[test]
fn auto_puts_an_eye_in_hand_rigs_table_at_its_station() {
    let cams = cameras();
    let target = replay_target(&TargetSpec::chessboard(6, 9, 0.01)).unwrap();
    let poses = robot_poses();
    let handeye = GtHandeye::EyeInHand {
        robot: "real".into(),
        tcp_link: TCP.into(),
        gripper_se3_rig: pose(0.05, 0.02, -0.3, [0.01, 0.02, 0.15]),
        base_se3_target: pose(0.0, 0.0, 0.0, [0.6, -0.1, 0.0]),
    };
    let table = LightTable {
        inner_radius_m: 0.125,
        outer_radius_m: 0.35,
        power_w: 1.0,
        placement: Placement::default(),
        kind: TableKind::default(),
    };
    let surface: SurfaceSpec = serde_json::from_value(serde_json::json!({
        "white_reflectance": 0.8, "black_reflectance": 0.04
    }))
    .unwrap();
    let built = replay_scene(
        &cams,
        Some(&handeye),
        &target,
        &target,
        &surface,
        &table,
        &poses[0],
    )
    .unwrap();
    assert!(built.station);
    let light = &built.scene.lights[0];
    assert_eq!(light.parent, etendue_scene::FrameRef::from(RIG));
    assert_eq!(light.parent_se3_self, station_se3_rig(&cams).inverse());
    // The world is the base: the station rides on the rig, the table stays under the cameras.
    let baked = bake(&built.scene, &poses).unwrap();
    for k in 0..poses.len() {
        let table = pose_at(&baked, TABLE, k).unwrap();
        let rig = pose_at(&baked, RIG, k).unwrap();
        let station = rig * station_se3_rig(&cams).inverse();
        assert!((table.to_homogeneous() - station.to_homogeneous()).norm() < 1e-12);
    }
}

#[test]
fn the_photometric_sensor_takes_a_calibrated_camera() {
    // kuka_1's aspect, a tilted rig's Scheimpflug angles.
    let calibrated = params(1200.0, 3e-4, [0.02, -0.01]);
    let optics = thin_lens_optics(&calibrated, 5e-6, 4.0, 0.45).unwrap();
    let sensor: SensorPart = serde_json::from_value(serde_json::json!({
        "pixel_pitch_m": 5e-6, "resolution": [640, 480], "well_depth_e": 20000,
        "read_noise_e": 7, "peak_qe": 0.6
    }))
    .unwrap();
    let settings = Photometric {
        sensor,
        wavelength_nm: 405.0,
        lens_transmission: 1.0,
        exposure: Exposure::Fixed { exposure_s: 0.01 },
        bits: Some(8),
        gain_dn_per_electron: None,
        black_level_dn: 0.0,
        prnu: 0.0,
        rgb_weights: [0.2126, 0.7152, 0.0722],
        seed: 0,
        noiseless: true,
        optics: Default::default(),
        blur: Default::default(),
        laser_frame: None,
    };
    let photometry = CameraPhotometry::new(&settings, &optics, &calibrated).unwrap();
    // The camera equation's camera keeps the calibration's tilt and principal point.
    let pinhole = photometry.camera().pinhole();
    assert_eq!(
        serde_json::to_value(&pinhole.sensor).unwrap(),
        serde_json::to_value(&calibrated.sensor).unwrap()
    );
    assert_eq!(
        photometry.camera().optics().principal_point(),
        [322.3, 238.9]
    );
    let falloff = photometry.falloff_map([640, 480], PixelCentre::Integer);
    let (lo, hi) = falloff
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), &f| {
            (lo.min(f), hi.max(f))
        });
    // A tilted sensor is lit more on one side of the principal point than at it.
    assert!(
        lo.is_finite() && hi.is_finite() && lo > 0.5 && hi < 1.1,
        "{lo} … {hi}"
    );
}

fn handeye(eye_to_hand: bool, pose: Isometry3<f64>) -> GtHandeye {
    let (robot, tcp_link) = ("real".to_owned(), "tcp".to_owned());
    if eye_to_hand {
        GtHandeye::EyeToHand {
            robot,
            tcp_link,
            rig_se3_base: pose,
            gripper_se3_target: Isometry3::identity(),
        }
    } else {
        GtHandeye::EyeInHand {
            robot,
            tcp_link,
            gripper_se3_rig: pose,
            base_se3_target: Isometry3::identity(),
        }
    }
}

/// Eye-to-hand, `rig_se3_base`'s distance carries the rotation error times the base-to-rig
/// distance; the rig's position in the base does not. Hand-eyes of different kinds are refused.
#[test]
fn a_hand_eye_error_and_its_lever_arm() {
    let truth = pose(0.1, -0.2, 0.3, [0.4, -0.3, 1.2]);
    // The rig turned 0.01° about its own origin: `base_se3_rig`'s translation does not move.
    let turn = Isometry3::rotation(Vector3::new(0.0, 0.0, 0.01_f64.to_radians()));
    let estimate = turn * truth;
    let e = handeye_errors(
        Some(&handeye(true, estimate)),
        Some(&handeye(true, truth)),
        false,
    )
    .unwrap();
    let lever = truth.translation.vector.norm();
    assert!((e.handeye[0] - 0.01).abs() < 1e-9);
    // The base moves in the rig by the turn of its distance from the Z axis.
    let t = truth.translation.vector;
    let arm = t.x.hypot(t.y) * 2.0 * (0.005_f64.to_radians()).sin() * 1e3;
    assert!((e.handeye[1] - arm).abs() < 1e-9, "{} {arm}", e.handeye[1]);
    assert!(e.position_mm < 1e-9, "{}", e.position_mm);
    assert_eq!(e.lever_m, Some(lever));
    // Eye-in-hand, the distance is the rig's position in the gripper already.
    let e = handeye_errors(
        Some(&handeye(false, estimate)),
        Some(&handeye(false, truth)),
        false,
    )
    .unwrap();
    assert_eq!(e.position_mm, e.handeye[1]);
    assert_eq!(e.lever_m, None);
    for (a, b) in [(true, false), (false, true)] {
        let error =
            handeye_errors(Some(&handeye(a, truth)), Some(&handeye(b, truth)), false).unwrap_err();
        assert!(error.to_string().contains("do not compare"), "{error}");
    }
    assert!(handeye_errors(Some(&handeye(true, truth)), None, false).is_err());
}

/// G24.4's check is made only for a cell without a cover, calibrated without one, rendered
/// without noise.
#[test]
fn the_closure_is_checked_without_a_cover_and_noise_only() {
    let calibration = ReplayCalibration {
        residuals: ResidualStats {
            count: 1,
            mean_px: 0.0,
            rms_px: 0.01,
            rms_axis_px: 0.01 / std::f64::consts::SQRT_2,
        },
        cameras: Vec::new(),
        handeye: [0.001, 0.01],
        handeye_position_mm: 0.01,
        handeye_lever_m: None,
        reference_camera: None,
        principal_point_rotation_deg: None,
        handeye_invariant: None,
        target: None,
        cover_thickness_m: None,
    };
    let c = Some(&calibration);
    assert!(Closure::of_cell(c, CoverModel::None, false, Noise::Off).is_some_and(|c| c.pass));
    assert!(Closure::of_cell(c, CoverModel::None, true, Noise::Off).is_none());
    assert!(Closure::of_cell(c, CoverModel::Stated, true, Noise::Off).is_none());
    assert!(Closure::of_cell(c, CoverModel::None, false, Noise::On).is_none());
    assert!(Closure::of_cell(None, CoverModel::None, false, Noise::Off).is_none());
}

/// The closure judges the hand-eye rotation with the turn the reference camera's principal-point
/// error implies removed: a calibration whose reference camera's `cx`, `cy` are off, its rig turned
/// by the matching δc/f and a little more, is judged on the little more. The reference camera is
/// the one at the rig's frame (here the second), a single camera itself.
#[test]
fn the_closure_judges_the_principal_point_invariant_handeye() {
    let truth: Vec<TwinCamera> = cameras().into_iter().rev().collect();
    assert_eq!(truth[1].id, "cam0");
    let (dcx, dcy) = (0.4, -0.3);
    let mut estimate = truth.clone();
    estimate[1].params.intrinsics.cx += dcx;
    estimate[1].params.intrinsics.cy += dcy;
    // A principal-point error on the other camera turns nothing.
    estimate[0].params.intrinsics.cx += 2.0;
    let k = &truth[1].params.intrinsics;
    let omega = Vector3::new(dcy / k.fy, -dcx / k.fx, 0.0);
    assert!(omega.norm().to_degrees() > CLOSURE_DEG);
    let eta = Vector3::new(0.0, 0.0, 0.004_f64.to_radians());
    let truth_pose = pose(0.1, -0.2, 0.3, [0.4, -0.3, 1.2]);
    let turn = |w: Vector3<f64>| Isometry3::rotation(w);
    for eye_to_hand in [true, false] {
        let estimate_pose = if eye_to_hand {
            turn(omega) * turn(eta) * truth_pose
        } else {
            truth_pose * (turn(omega) * turn(eta)).inverse()
        };
        let (e, t) = (
            handeye(eye_to_hand, estimate_pose),
            handeye(eye_to_hand, truth_pose),
        );
        let (reference, rotation_deg, [deg, mm]) =
            invariant_handeye(&estimate, Some(&e), &truth, Some(&t))
                .unwrap()
                .unwrap();
        assert_eq!(reference, "cam0");
        assert!((rotation_deg - omega.norm().to_degrees()).abs() < 1e-12);
        assert!((deg - 0.004).abs() < 1e-9, "{deg}");
        assert!(mm < CLOSURE_MM, "{mm}");
        let raw = handeye_errors(Some(&e), Some(&t), false).unwrap();
        assert!(raw.handeye[0] > CLOSURE_DEG);
        let calibration = |invariant: [f64; 2]| ReplayCalibration {
            residuals: ResidualStats {
                count: 1,
                mean_px: 0.0,
                rms_px: 0.01,
                rms_axis_px: 0.01 / std::f64::consts::SQRT_2,
            },
            cameras: Vec::new(),
            // The raw translation over the limit: judged only without a reference camera.
            handeye: [raw.handeye[0], 2.0 * CLOSURE_MM],
            handeye_position_mm: raw.position_mm,
            handeye_lever_m: raw.lever_m,
            reference_camera: Some(reference.clone()),
            principal_point_rotation_deg: Some(rotation_deg),
            handeye_invariant: Some(invariant),
            target: None,
            cover_thickness_m: None,
        };
        let c = Closure::of(&calibration([deg, mm]));
        assert!(c.pass, "{c:?}");
        assert_eq!(c.handeye_invariant_deg, Some(deg));
        assert_eq!(c.handeye_invariant_mm, Some(mm));
        assert!(!Closure::of(&calibration([0.011, mm])).pass);
        assert!(!Closure::of(&calibration([deg, 1.1 * CLOSURE_MM])).pass);
        // Without a reference camera the raw rotation and translation are judged.
        let mut none = calibration([deg, mm]);
        none.handeye_invariant = None;
        assert!(!Closure::of(&none).pass);
    }
    // A single camera is its own reference camera; no camera at the rig's frame, none.
    let one = &truth[1..];
    let h = handeye(true, truth_pose);
    let single = invariant_handeye(one, Some(&h), one, Some(&h))
        .unwrap()
        .unwrap();
    assert_eq!(single.0, "cam0");
    assert!(single.1 == 0.0 && single.2[0] < 1e-12, "{single:?}");
    assert!(
        invariant_handeye(&truth[..1], Some(&h), &truth[..1], Some(&h))
            .unwrap()
            .is_none()
    );
}

const CLOSURE_DEG: f64 = super::report::CLOSURE_HANDEYE_DEG;
const CLOSURE_MM: f64 = super::report::CLOSURE_HANDEYE_MM;
