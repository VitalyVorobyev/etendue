//! The twin of a real calibration (P20b): the same cell, robot poses and seen points, simulated.
//!
//! [`twin`] reads a run `etendue real calibrate` kept and builds its [`GroundTruth`] with
//! `etendue_synth::twin`:
//! - the truth is the run's result (calibration-rs's export): cameras, rig and hand-eye;
//! - the views are calibration-rs's dataset runner's input, rebuilt from the run's detection
//!   cache: the robot poses as the calibration took them, and each view's points as the real
//!   detector found them (the same views, cameras and feature order);
//! - the noise is the level the real run implies: calibration-rs's reprojection noise σ, and the
//!   robot's pose error it weighed the pose corrections with (estimated, by default).
//!
//! The twin is calibrated by the trial loop of [`crate::calibrate`] with `auto`'s procedure, which
//! for a hand-eye dataset is the workflow the runner picks for the manifest with its default
//! configuration: the real run's.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use etendue_synth::dataset::{GroundTruth, GtHandeye};
use etendue_synth::observe::{
    ObservationNoise, Observations, ObservedCapture, ObservedPoint, ObservedView,
};
use etendue_synth::twin::{TwinCamera, TwinView};
use nalgebra::Isometry3;
use vision_calibration_core::{CorrespondenceView, RunControl};
use vision_calibration_dataset::{DatasetSpec, ProblemKind};
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::common::HandeyeSolution;
use vision_calibration_pipeline::dataset_runner::{
    Detection, build_rig_handeye_input, build_single_cam_handeye_input, camera_image_sizes,
};
use vision_calibration_pipeline::rig_handeye::RigHandeyeExport;
use vision_calibration_pipeline::single_cam_handeye::{
    SingleCamHandeyeExport, SingleCamHandeyeSolution,
};

use super::{DETECTIONS, DatasetSource};
use crate::calibrate::{RUN_CONFIG, RUN_REPORT, RUN_RESULT, Report, Run, RunConfig, predicted};

/// A real run's twin: its truth, and the noise its observations get.
#[derive(Clone, Debug)]
pub struct Twin {
    /// The real dataset.
    pub source: DatasetSource,
    /// The real run's report (its first, and only, trial).
    pub real: Report,
    /// The twin's ground truth.
    pub gt: GroundTruth,
    /// The real run's noise: calibration-rs's reprojection σ and its robot pose error (`seed` 0).
    pub noise: ObservationNoise,
    /// calibration-rs's view scatter of the real run: how many times the variance of its
    /// parameters across views exceeds what its residual noise predicts (its σ is scaled by it);
    /// `None` when they agree.
    pub view_scatter: Option<f64>,
    /// The real detections as observations of the twin's truth: the same captures and points,
    /// the pixels the detector found, the robot poses as reported. Calibrating them is the real
    /// calibration (P20c calibrates subsets of them).
    pub observed: Observations,
}

/// The twin of the real run kept in `run` (`etendue real calibrate`'s output folder). The
/// manifest and its images must still be where the run found them: the runner's input is rebuilt
/// from the run's detection cache, which is keyed by the images.
///
/// # Errors
///
/// A folder that is not a real run, a topology without a robot (no hand-eye to twin), an
/// unreadable manifest or export, a detection the cache no longer matches, or views that differ
/// from the run's.
pub fn twin(run: &Path) -> Result<Twin> {
    let config: RunConfig = crate::read_json(&run.join(RUN_CONFIG), "run config")?;
    let Some(source) = config.real else {
        bail!(
            "{} is not a real dataset's run (`etendue real calibrate` keeps one)",
            run.display()
        );
    };
    let kept: Run = crate::read_json(&run.join(RUN_REPORT), "run report")?;
    let real = kept
        .reports
        .into_iter()
        .next()
        .context("the run has no report")?;
    let summary = real
        .real
        .as_ref()
        .context("the run's report is not a real one")?;
    let spec = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let base = source.base_dir();
    let sizes = camera_image_sizes(&spec, &base)
        .with_context(|| format!("reading the images of {}", source.name()))?;
    let cache = FsDetectionCache::new(run.join(DETECTIONS));
    let detection = Detection::Cached(&cache);
    let control = RunControl::default();
    let result = run.join(RUN_RESULT);
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let (cameras, handeye, views, uncertainty, robot) = match spec.topology {
        ProblemKind::SingleCamHandeye => {
            let e: SingleCamHandeyeExport = read_result(&result)?;
            let input = build_single_cam_handeye_input(&spec, &base, detection, &control)?.input;
            let views = input
                .views
                .iter()
                .map(|v| view(v.meta.base_se3_gripper, [Some(&v.obs)]))
                .collect::<Vec<_>>();
            let handeye = match e.handeye {
                SingleCamHandeyeSolution::EyeInHand {
                    gripper_se3_cam,
                    base_se3_target,
                } => eye_in_hand(gripper_se3_cam, base_se3_target),
                SingleCamHandeyeSolution::EyeToHand {
                    cam_se3_base,
                    gripper_se3_target,
                } => eye_to_hand(cam_se3_base, gripper_se3_target),
            };
            let cameras = vec![camera(&ids[0], e.camera, sizes[0], Isometry3::identity())];
            let robot = e.robot_refinement.map(|r| r.sigma);
            (cameras, handeye, views, e.uncertainty, robot)
        }
        ProblemKind::RigHandeye => {
            let e: RigHandeyeExport = read_result(&result)?;
            let input = build_rig_handeye_input(&spec, &base, detection, &control)?.input;
            let views = input
                .views
                .iter()
                .map(|v| {
                    view(
                        v.meta.base_se3_gripper,
                        v.obs.cameras.iter().map(Option::as_ref),
                    )
                })
                .collect::<Vec<_>>();
            let handeye = match e.handeye {
                HandeyeSolution::EyeInHand {
                    gripper_se3_rig,
                    base_se3_target,
                } => eye_in_hand(gripper_se3_rig, base_se3_target),
                HandeyeSolution::EyeToHand {
                    rig_se3_base,
                    gripper_se3_target,
                } => eye_to_hand(rig_se3_base, gripper_se3_target),
            };
            ensure!(
                e.cameras.len() == ids.len() && e.cam_se3_rig.len() == ids.len(),
                "the result has {} cameras for a manifest of {}",
                e.cameras.len(),
                ids.len()
            );
            let cameras = e
                .cameras
                .into_iter()
                .zip(e.cam_se3_rig)
                .enumerate()
                .map(|(i, (p, x))| camera(&ids[i], p, sizes[i], x))
                .collect();
            let robot = e.robot_refinement.map(|r| r.sigma);
            (cameras, handeye, views, e.uncertainty, robot)
        }
        other => bail!(
            "a {other:?} dataset has no twin: the twin is of a hand-eye calibration \
             (single_cam_handeye, rig_handeye); a laser stage's is not built yet"
        ),
    };
    ensure!(
        views.len() == summary.usable_views,
        "the detection cache gives {} views, the run calibrated {}: the images changed since",
        views.len(),
        summary.usable_views
    );
    let pixel = predicted(&uncertainty)
        .and_then(|p| p.noise_px)
        .context("the result states no reprojection noise σ (in pixels)")?;
    let noise = ObservationNoise {
        pixel_sigma_px: pixel,
        robot_rot_sigma_rad: robot.as_ref().map_or(0.0, |r| r.rot_sigma),
        robot_trans_sigma_m: robot.as_ref().map_or(0.0, |r| r.trans_sigma),
        ..ObservationNoise::default()
    };
    let (views, pixels): (Vec<TwinView>, Vec<_>) = views.into_iter().unzip();
    let gt = etendue_synth::twin::twin(spec.topology, &cameras, handeye, &views)?;
    let observed = observed(&gt, &pixels);
    Ok(Twin {
        source,
        real,
        gt,
        noise,
        view_scatter: uncertainty.covariance().and_then(|c| c.view_scatter),
        observed,
    })
}

/// Per camera, the pixels the detector found in a view, in its order (`None`: no detection).
type Found = Vec<Option<Vec<[f64; 2]>>>;

/// A view of the runner's input as the twin takes it (its robot pose and each camera's target
/// points), and the pixels the detector found there.
fn view<'a>(
    base_se3_tcp: Isometry3<f64>,
    cameras: impl IntoIterator<Item = Option<&'a CorrespondenceView>>,
) -> (TwinView, Found) {
    let (points, pixels) = cameras
        .into_iter()
        .map(|c| match c {
            Some(obs) => (
                Some(obs.points_3d.iter().map(|p| [p.x, p.y, p.z]).collect()),
                Some(obs.points_2d.iter().map(|p| [p.x, p.y]).collect()),
            ),
            None => (None, None),
        })
        .unzip();
    (
        TwinView {
            base_se3_tcp,
            points,
        },
        pixels,
    )
}

/// The real detections as observations of the twin's truth: its captures and points, the pixels
/// the detector found, and the robot poses as reported.
fn observed(gt: &GroundTruth, pixels: &[Found]) -> Observations {
    let captures = gt
        .captures
        .iter()
        .zip(pixels)
        .map(|(capture, found)| ObservedCapture {
            id: capture.id.clone(),
            base_se3_tcp: capture.base_se3_tcp,
            views: capture
                .views
                .iter()
                .zip(found)
                .map(|(v, px)| ObservedView {
                    camera: v.camera.clone(),
                    points: v
                        .points
                        .iter()
                        .zip(px.iter().flatten())
                        .map(|(p, px)| {
                            let b = &gt.target.points[p.point];
                            ObservedPoint {
                                point: p.point,
                                target_xyz: b.xyz().coords.into(),
                                pixel: *px,
                                outlier: false,
                            }
                        })
                        .collect(),
                    laser: Vec::new(),
                })
                .collect(),
        })
        .collect();
    Observations {
        noise: ObservationNoise::default(),
        captures,
    }
}

fn camera(
    id: &str,
    params: vision_calibration_core::CameraParams,
    resolution: [u32; 2],
    cam_se3_rig: Isometry3<f64>,
) -> TwinCamera {
    TwinCamera {
        id: id.to_owned(),
        params,
        resolution,
        cam_se3_rig,
    }
}

/// A real cell's robot is known by no model: the hand-eye names its link generically.
const ROBOT: &str = "real";
const TCP: &str = "tcp";

fn eye_in_hand(gripper_se3_rig: Isometry3<f64>, base_se3_target: Isometry3<f64>) -> GtHandeye {
    GtHandeye::EyeInHand {
        robot: ROBOT.into(),
        tcp_link: TCP.into(),
        gripper_se3_rig,
        base_se3_target,
    }
}

fn eye_to_hand(rig_se3_base: Isometry3<f64>, gripper_se3_target: Isometry3<f64>) -> GtHandeye {
    GtHandeye::EyeToHand {
        robot: ROBOT.into(),
        tcp_link: TCP.into(),
        rig_se3_base,
        gripper_se3_target,
    }
}

/// A run's `result.json`, calibration-rs's export. Exports carry a `schema_version` since
/// calibration-rs 1.0, so a run calibrated before it reads as an error that says so.
fn read_result<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    crate::read_json(path, "calibration result").map_err(|e| {
        if format!("{e:#}").contains("schema_version") {
            e.context(
                "the run was calibrated by a calibration-rs before 1.0: \
                 calibrate it again with `etendue real calibrate`",
            )
        } else {
            e
        }
    })
}
