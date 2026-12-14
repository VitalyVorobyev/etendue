//! What a twin takes from a calibration's export (calibration-rs's, typed by its topology): the
//! cameras with their laser planes, the hand-eye or the frozen target poses, the covariance and
//! the noise levels the residuals imply.

use anyhow::{Context, Result, bail, ensure};
use etendue_synth::dataset::GtHandeye;
use etendue_synth::laser::{GtPlane, PlaneConvention};
use etendue_synth::observe::ObservationNoise;
use etendue_synth::twin::TwinCamera;
use nalgebra::Isometry3;
use serde::de::DeserializeOwned;
use serde_json::Value;
use vision_calibration_core::{CameraParams, LaserPlane, NoiseLevel, ResidualKind, Uncertainty};
use vision_calibration_dataset::ProblemKind;
use vision_calibration_pipeline::common::{
    ExportDiagnostics, HandeyeSolution, RobotPoseSigma, RobotRefinement,
};
use vision_calibration_pipeline::rig_handeye::RigHandeyeExport;
use vision_calibration_pipeline::rig_handeye_laserline::RigHandeyeLaserlineExport;
use vision_calibration_pipeline::rig_laserline_device::RigLaserlineDeviceExport;
use vision_calibration_pipeline::single_cam_handeye::{
    SingleCamHandeyeExport, SingleCamHandeyeSolution,
};

use crate::calibrate::{Report, predicted};

/// A calibration's result as a twin's truth.
pub(crate) struct Calibrated {
    pub(crate) cameras: Vec<TwinCamera>,
    /// `None` for a laser stage on a frozen rig calibration, whose views are placed by
    /// [`Self::rig_se3_target`].
    pub(crate) handeye: Option<GtHandeye>,
    /// The frozen target poses, per view (a laser stage on a frozen rig calibration only).
    pub(crate) rig_se3_target: Vec<Isometry3<f64>>,
    pub(crate) uncertainty: Uncertainty,
    /// The robot's pose error the calibration weighed its pose corrections with.
    pub(crate) robot: Option<RobotPoseSigma>,
    /// calibration-rs's per-view robot-pose corrections `[rx, ry, rz, tx, ty, tz]` (empty when it
    /// refined none): the view's corrected pose is `base_se3_gripper · exp(δ)`
    /// ([`super::robot::corrected`]).
    pub(crate) robot_deltas: Vec<[f64; 6]>,
    /// Its residuals (the laser pixels' line distances among them).
    pub(crate) diagnostics: ExportDiagnostics,
}

/// The export `export` of a `topology` calibration of cameras `ids` with images of `sizes`.
///
/// # Errors
///
/// A topology the twin does not build, an export that does not read as its topology's (or was
/// written by a calibration-rs before 1.0), or camera counts that differ from `ids`.
pub(crate) fn calibrated(
    topology: ProblemKind,
    ids: &[String],
    sizes: &[[u32; 2]],
    export: &Value,
) -> Result<Calibrated> {
    let n = ids.len();
    let rig = |cameras: Vec<CameraParams>, cam_se3_rig: Vec<Isometry3<f64>>, planes: &[_]| {
        ensure!(
            cameras.len() == n && cam_se3_rig.len() == n && sizes.len() == n,
            "the result has {} cameras for a manifest of {n}",
            cameras.len()
        );
        Ok(cameras
            .into_iter()
            .zip(cam_se3_rig)
            .enumerate()
            .map(|(i, (p, x))| camera(&ids[i], p, sizes[i], x, planes.get(i)))
            .collect::<Vec<_>>())
    };
    Ok(match topology {
        ProblemKind::SingleCamHandeye => {
            let e: SingleCamHandeyeExport = typed(export)?;
            ensure!(
                n == 1 && sizes.len() == 1,
                "a single camera's result, {n} cameras"
            );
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
            Calibrated {
                cameras: vec![camera(
                    &ids[0],
                    e.camera,
                    sizes[0],
                    Isometry3::identity(),
                    None,
                )],
                handeye: Some(handeye),
                rig_se3_target: Vec::new(),
                uncertainty: e.uncertainty,
                robot_deltas: deltas(e.robot_refinement.as_ref()),
                robot: e.robot_refinement.map(|r| r.sigma),
                diagnostics: e.diagnostics,
            }
        }
        ProblemKind::RigHandeye => {
            let e: RigHandeyeExport = typed(export)?;
            Calibrated {
                cameras: rig(e.cameras, e.cam_se3_rig, &[])?,
                handeye: Some(rig_handeye(e.handeye)),
                rig_se3_target: Vec::new(),
                uncertainty: e.uncertainty,
                robot_deltas: deltas(e.robot_refinement.as_ref()),
                robot: e.robot_refinement.map(|r| r.sigma),
                diagnostics: e.diagnostics,
            }
        }
        ProblemKind::RigHandeyeLaserline => {
            let e: RigHandeyeLaserlineExport = typed(export)?;
            Calibrated {
                cameras: rig(e.cameras, e.cam_se3_rig, &e.laser_planes_cam)?,
                handeye: Some(rig_handeye(e.handeye)),
                rig_se3_target: Vec::new(),
                uncertainty: e.uncertainty,
                robot_deltas: deltas(e.robot_refinement.as_ref()),
                robot: e.robot_refinement.map(|r| r.sigma),
                diagnostics: e.diagnostics,
            }
        }
        ProblemKind::RigLaserlineDevice => {
            let e: RigLaserlineDeviceExport = typed(export)?;
            Calibrated {
                cameras: rig(e.cameras, e.cam_se3_rig, &e.laser_planes_cam)?,
                handeye: None,
                rig_se3_target: e.rig_se3_target,
                uncertainty: e.uncertainty,
                robot: None,
                robot_deltas: Vec::new(),
                diagnostics: e.diagnostics,
            }
        }
        other => bail!(
            "a {other:?} calibration has no twin: the twin is of a hand-eye calibration \
             (single_cam_handeye, rig_handeye) or a rig's laser stage (rig_handeye_laserline, \
             rig_laserline_device)"
        ),
    })
}

fn deltas(r: Option<&RobotRefinement>) -> Vec<[f64; 6]> {
    r.map_or_else(Vec::new, |r| r.deltas.clone())
}

/// The noise the twin's observations get: calibration-rs's reprojection σ (for a laser stage on
/// a frozen rig, which solves nothing the target constrains and states none, the real target
/// residuals' RMS per axis), the laser pixels' σ across the stripe, and the robot's pose error.
///
/// The laser σ is calibration-rs's laser line σ when its solve minimised the line distance in
/// pixels (cameras pooled by residual count). A solve on the point-to-plane distance (the joint
/// rig hand-eye laserline's default) states its σ in metres, which no one pixel σ matches: the
/// laser σ is then the same estimator on its laser pixels' line distances, `1.4826 · median |r|`
/// over every camera's.
///
/// # Errors
///
/// No reprojection σ for a workflow that states one, or no laser residual for a laser workflow.
pub(super) fn noise(
    c: &Calibrated,
    topology: ProblemKind,
    real: &Report,
) -> Result<ObservationNoise> {
    let frozen = topology == ProblemKind::RigLaserlineDevice;
    let pixel = predicted(&c.uncertainty).and_then(|p| p.noise_px);
    let pixel = match pixel {
        Some(p) => p,
        None if frozen => real.residuals.rms_axis_px,
        None => bail!("the result states no reprojection noise σ (in pixels)"),
    };
    let laser = if c.cameras.iter().any(|c| c.laser_plane.is_some()) {
        laser_sigma(&c.uncertainty)
            .or_else(|| line_distance_sigma(&c.diagnostics))
            .context("the result has no laser residual in pixels")?
    } else {
        0.0
    };
    Ok(ObservationNoise {
        pixel_sigma_px: pixel,
        laser_sigma_px: laser,
        robot_rot_sigma_rad: c.robot.as_ref().map_or(0.0, |r| r.rot_sigma),
        robot_trans_sigma_m: c.robot.as_ref().map_or(0.0, |r| r.trans_sigma),
        ..ObservationNoise::default()
    })
}

/// calibration-rs's laser line σ (px), every camera's pooled by its residual count:
/// `√(Σ nᵢ σᵢ² / Σ nᵢ)`.
fn laser_sigma(u: &Uncertainty) -> Option<f64> {
    let (sq, n) = u
        .covariance()?
        .noise
        .iter()
        .filter(|r| r.kind == ResidualKind::LaserLine)
        .filter_map(|r| match r.level {
            NoiseLevel::Sigma(s) => Some((s * s * r.count as f64, r.count)),
            _ => None,
        })
        .fold((0.0, 0usize), |(a, m), (s, c)| (a + s, m + c));
    (n > 0).then(|| (sq / n as f64).sqrt())
}

/// `1.4826 · median |r|` of the laser pixels' line distances `r` (px) in `diagnostics`.
fn line_distance_sigma(diagnostics: &ExportDiagnostics) -> Option<f64> {
    let mut r: Vec<f64> = diagnostics
        .per_feature_residuals
        .laser
        .iter()
        .filter_map(|l| l.residual_px)
        .map(f64::abs)
        .collect();
    if r.is_empty() {
        return None;
    }
    r.sort_by(f64::total_cmp);
    let m = r.len() / 2;
    let median = if r.len().is_multiple_of(2) {
        0.5 * (r[m - 1] + r[m])
    } else {
        r[m]
    };
    Some(1.4826 * median)
}

/// An export of type `T`. Exports carry a `schema_version` since calibration-rs 1.0, so a run
/// calibrated before it reads as an error that says so.
fn typed<T: DeserializeOwned>(export: &Value) -> Result<T> {
    serde_json::from_value(export.clone()).map_err(|e| {
        let e = anyhow::Error::from(e).context("reading the calibration result");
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

fn camera(
    id: &str,
    params: CameraParams,
    resolution: [u32; 2],
    cam_se3_rig: Isometry3<f64>,
    plane: Option<&LaserPlane>,
) -> TwinCamera {
    TwinCamera {
        id: id.to_owned(),
        params,
        resolution,
        cam_se3_rig,
        laser_plane: plane.map(|p| GtPlane {
            frame: id.to_owned(),
            convention: PlaneConvention::UnitNormalOffsetM,
            normal: p.normal().into_inner().into(),
            distance: p.distance(),
        }),
    }
}

/// A real cell's robot is known by no model: the hand-eye names its link generically.
const ROBOT: &str = "real";
const TCP: &str = "tcp";

fn rig_handeye(h: HandeyeSolution) -> GtHandeye {
    match h {
        HandeyeSolution::EyeInHand {
            gripper_se3_rig,
            base_se3_target,
        } => eye_in_hand(gripper_se3_rig, base_se3_target),
        HandeyeSolution::EyeToHand {
            rig_se3_base,
            gripper_se3_target,
        } => eye_to_hand(rig_se3_base, gripper_se3_target),
    }
}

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
