//! `replay_report.json`: what a replay was set up with, what its images show, and how its
//! calibration compares with its truth (the real calibration) and with the real run.
//!
//! The replay's calibration and its truth are both calibration-rs exports of the same cell, in
//! the same frames (calibration-rs's rig and target frames), so they are compared directly:
//! - per camera: `fx`, `fy`, `cx`, `cy` (estimate − truth, px), `k1 … p2` (estimate − truth),
//!   the Scheimpflug tilt (estimate − truth, degrees), and the camera in its rig
//!   (`cam_se3_rig`: rotation angle in degrees, translation distance in mm);
//! - the hand-eye (`gripper_se3_rig` eye-in-hand, `rig_se3_base` eye-to-hand) and the target
//!   (`base_se3_target`, `gripper_se3_target`; not with a cell's own print), as angle and
//!   distance. Eye-to-hand, `rig_se3_base`'s distance carries the rotation error times the
//!   base-to-rig distance (its lever arm), so the rig's position in the base (`base_se3_rig`'s
//!   translation) is reported too, with that lever arm. A hand-eye of another kind than the
//!   truth's is an error, never compared;
//! - an estimated cover's thickness against the cell's.
//!
//! [`Closure`] is gate G24.4's check, made when the replay has neither a cover nor sensor noise
//! ([`Closure::of_cell`]); it judges the principal-point-invariant hand-eye error
//! (`handeye_invariant`'s: the hand-eye error, rotation and distance, with the turn the reference
//! camera's principal-point error implies removed, [`super::principal_point`]); `handeye`'s as
//! calibrated (`rig_se3_base`'s eye-to-hand) is judged only when the rig has no reference camera.

use anyhow::{Result, bail};
use etendue_scene::OpticsSpec;
use etendue_synth::dataset::GtHandeye;
use etendue_synth::photometry::ResolvedExposure;
use etendue_synth::twin::TwinCamera;
use nalgebra::Isometry3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::document::{Noise, PhotometricCell};
use super::poses::StationGeometry;
use super::principal_point;
use crate::calibrate::{Residuals, Workflow, difference};
use crate::real::twin::Calibrated;

/// The file the replay writes its report to.
pub const REPLAY_REPORT: &str = "replay_report.json";
/// [`ReplayReport::version`].
pub const REPLAY_REPORT_VERSION: u32 = 1;

/// Gate G24.4's limits (`docs/measurements/g24_4_replay_closure.md`): never relaxed.
pub const CLOSURE_REPROJECTION_RMS_PX: f64 = 0.1;
pub const CLOSURE_HANDEYE_MM: f64 = 0.1;
pub const CLOSURE_HANDEYE_DEG: f64 = 0.01;

/// How the replay models a cover over the target (`--cover-model`).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, clap::ValueEnum,
)]
#[serde(rename_all = "snake_case")]
pub enum CoverModel {
    /// No cover in the calibration.
    None,
    /// The cell's cover, its thickness given.
    Stated,
    /// The cell's cover, its thickness estimated (from the cell's as the start).
    Estimate,
}

/// The robot poses a replay poses its views by (`--robot-poses`).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, clap::ValueEnum,
)]
#[serde(rename_all = "snake_case")]
pub enum RobotPoses {
    /// The poses the robot recorded (the dataset's).
    #[default]
    Recorded,
    /// The poses as the real calibration corrected them (calibration-rs refines each view's
    /// robot pose): the poses its hand-eye and target pose were found with.
    Corrected,
}

/// `replay_report.json`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplayReport {
    pub version: u32,
    /// The real dataset's id, or its manifest's file name.
    pub dataset: String,
    /// The real calibration's workflow, and the replay's (a laser workflow is replayed by its
    /// target images: rig hand-eye).
    pub real_workflow: Workflow,
    pub workflow: Workflow,
    /// The views the real calibration took, each replayed.
    pub views: usize,
    /// The robot poses the views are posed by.
    #[serde(default)]
    pub robot_poses: RobotPoses,
    /// The cell as given.
    pub cell: PhotometricCell,
    /// The cover the replay's calibration modelled.
    pub cover: CoverReport,
    /// The station's geometry (`placement: auto`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station: Option<StationGeometry>,
    /// The focus distance the cameras' optics take, metres, and whether it is the cell's
    /// (otherwise the median target depth plus the image distance).
    pub focus_distance_m: f64,
    pub focus_from_cell: bool,
    pub cameras: Vec<ReplayCamera>,
    /// The replay's calibration against its truth; `None` when it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<ReplayCalibration>,
    /// Why the replay's calibration failed (calibration-rs's error).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration_error: Option<String>,
    /// The real run's own residuals.
    pub real: ResidualStats,
    /// The replay's blur and detections against the real run's (gate G25.5), when the real run
    /// measured its blur: read against the replay's truth, whether or not its calibration
    /// succeeded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<crate::real::BlurComparison>,
    /// Gate G24.4's check; `None` with a cover or sensor noise, or without a calibration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closure: Option<Closure>,
    /// What the replay could not do as the real run did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The replay calibration's first pass when it was distortion-aware (the run's
    /// `detector.ringgrid.distortion_aware`): which cameras it detected through their first
    /// calibration's lens (their detections above are those), which kept their plain detections
    /// and why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_pass: Option<crate::real::FirstPassSummary>,
}

/// The cover setting of a replay.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoverReport {
    pub model: CoverModel,
    /// The cell's cover thickness, metres (none without one).
    pub cell_thickness_m: Option<f64>,
    /// The real run's configured cover (its `target.cover`), which the replay's setting replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_config: Option<Value>,
}

/// One camera of a replay.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplayCamera {
    pub camera: String,
    /// The thin lens the camera equation used (derived from the calibration's √(fx·fy)).
    pub optics: OpticsSpec,
    pub exposure: ResolvedExposure,
    pub saturated_fraction: Option<f64>,
    /// Mean paper and ink levels about the features, DN, and their Michelson contrast.
    pub white_dn: f64,
    pub black_dn: f64,
    pub michelson: f64,
    pub features_detected: usize,
    pub features_expected: usize,
    /// Detected features against their true pixels, Euclidean RMS (px).
    pub detection_rms_px: Option<f64>,
    /// The blur of its images, when the cell blurs them (P25b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<ReplayBlur>,
}

/// One camera's blur in a replay (P25b).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplayBlur {
    /// The optics of the blur: the lens (pupil magnification by its entrance pupil), its focus
    /// from the image-plane datum, the sensor's physical tilt.
    pub optics: OpticsSpec,
    /// The σ of the blur's Gaussian part, px: diffraction and the floor in quadrature.
    pub gaussian_sigma_px: f64,
    /// The floor, σ in pixels.
    pub floor_sigma_px: f64,
    /// The detector's σ per model σ the cell gives.
    pub detector_ratio: f64,
}

/// Residual statistics of a calibration.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResidualStats {
    pub count: usize,
    pub mean_px: f64,
    /// Euclidean RMS, `√(Σ(du² + dv²) / n)`.
    pub rms_px: f64,
    pub rms_axis_px: f64,
}

impl From<&Residuals> for ResidualStats {
    fn from(r: &Residuals) -> Self {
        Self {
            count: r.count,
            mean_px: r.mean_px,
            rms_px: r.rms_axis_px * std::f64::consts::SQRT_2,
            rms_axis_px: r.rms_axis_px,
        }
    }
}

/// The replay's calibration against its truth.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplayCalibration {
    pub residuals: ResidualStats,
    pub cameras: Vec<CameraErrors>,
    /// Hand-eye error: degrees, mm (`gripper_se3_rig` eye-in-hand, `rig_se3_base` eye-to-hand).
    pub handeye: [f64; 2],
    /// The rig's position error, mm, free of the hand-eye rotation's lever arm: eye-in-hand
    /// `gripper_se3_rig`'s translation (`handeye`'s distance), eye-to-hand `base_se3_rig`'s.
    pub handeye_position_mm: f64,
    /// Eye-to-hand: the truth's base-to-rig distance, metres, the lever arm of `handeye`'s
    /// distance.
    pub handeye_lever_m: Option<f64>,
    /// The rig's reference camera, whose frame is the rig's (its `cam_se3_rig` the identity in the
    /// truth; a single camera itself). Absent when no camera's frame is the rig's, and in reports
    /// written before the closure's rotation was judged on `handeye_invariant`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_camera: Option<String>,
    /// The turn (degrees) the reference camera's principal-point error implies:
    /// `|(δcy/fy, −δcx/fx)|`, δc estimate − truth, f the truth's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub principal_point_rotation_deg: Option<f64>,
    /// The hand-eye error (degrees, mm, as `handeye`) with that turn removed from the estimate
    /// (a first-order correction): the principal-point-invariant rotation and translation errors
    /// the closure judges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handeye_invariant: Option<[f64; 2]>,
    /// Target pose error: degrees, mm (as captured only).
    pub target: Option<[f64; 2]>,
    /// An estimated cover's thickness, metres, and the cell's.
    pub cover_thickness_m: Option<[f64; 2]>,
}

/// One camera's errors (estimate − truth).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraErrors {
    pub camera: String,
    /// `fx, fy, cx, cy`, px.
    pub intrinsics_px: [f64; 4],
    /// `k1, k2, k3, p1, p2` (zero for a model without them).
    pub distortion: [f64; 5],
    /// Scheimpflug tilt `x, y`, degrees.
    pub tilt_deg: [f64; 2],
    /// `cam_se3_rig`: degrees, mm.
    pub extrinsics: [f64; 2],
}

/// Gate G24.4: replay closure with no cover and a noise-free linear sensor. Judged: the
/// reprojection RMS and the principal-point-invariant hand-eye translation and rotation
/// (`handeye_invariant_mm`, `handeye_invariant_deg`; the raw `handeye_mm`, `handeye_deg` when the
/// rig has no reference camera).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Closure {
    pub reprojection_rms_px: f64,
    /// The hand-eye's translation error, mm (`rig_se3_base`'s eye-to-hand), as calibrated:
    /// reported, not judged when `handeye_invariant_mm` is given.
    pub handeye_mm: f64,
    /// The hand-eye's rotation error, degrees, as calibrated: reported, not judged when
    /// `handeye_invariant_deg` is given.
    pub handeye_deg: f64,
    /// The rig's reference camera ([`ReplayCalibration::reference_camera`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_camera: Option<String>,
    /// The hand-eye's rotation error with the turn the reference camera's principal-point error
    /// implies removed, degrees: judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handeye_invariant_deg: Option<f64>,
    /// The hand-eye's translation error with that turn removed, mm: judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handeye_invariant_mm: Option<f64>,
    /// The rig's position error, mm, free of the rotation's lever arm
    /// ([`ReplayCalibration::handeye_position_mm`]): reported, not judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handeye_position_mm: Option<f64>,
    pub pass: bool,
}

impl Closure {
    /// The check of a replay's calibration, made only for a closure: a cell without a cover
    /// (`cell_cover`), calibrated as such (`model`), rendered without sensor noise.
    #[must_use]
    pub fn of_cell(
        calibration: Option<&ReplayCalibration>,
        model: CoverModel,
        cell_cover: bool,
        noise: Noise,
    ) -> Option<Self> {
        calibration
            .filter(|_| model == CoverModel::None && !cell_cover && noise == Noise::Off)
            .map(Self::of)
    }

    #[must_use]
    pub fn of(c: &ReplayCalibration) -> Self {
        let [deg, mm] = c.handeye;
        let invariant = c.handeye_invariant;
        let [judged_deg, judged_mm] = invariant.unwrap_or([deg, mm]);
        Self {
            reprojection_rms_px: c.residuals.rms_px,
            handeye_mm: mm,
            handeye_deg: deg,
            reference_camera: c.reference_camera.clone(),
            handeye_invariant_deg: invariant.map(|[d, _]| d),
            handeye_invariant_mm: invariant.map(|[_, m]| m),
            handeye_position_mm: Some(c.handeye_position_mm),
            pass: c.residuals.rms_px <= CLOSURE_REPROJECTION_RMS_PX
                && judged_mm <= CLOSURE_HANDEYE_MM
                && judged_deg <= CLOSURE_HANDEYE_DEG,
        }
    }
}

/// `estimate` against `truth`, both calibrations of cameras in the same order.
///
/// # Errors
///
/// Hand-eyes of different kinds (eye-in-hand against eye-to-hand), or one on one side only.
pub fn compare(
    estimate: &Calibrated,
    truth: &Calibrated,
    same_target: bool,
    residuals: ResidualStats,
    cover_thickness_m: Option<[f64; 2]>,
) -> Result<ReplayCalibration> {
    let cameras = estimate
        .cameras
        .iter()
        .zip(&truth.cameras)
        .map(|(e, t)| {
            let (ke, kt) = (&e.params.intrinsics, &t.params.intrinsics);
            let (de, dt) = (
                crate::calibrate::distortion_of(&e.params).unwrap_or_default(),
                crate::calibrate::distortion_of(&t.params).unwrap_or_default(),
            );
            let (te, tt) = (
                crate::calibrate::tilt_of(&e.params),
                crate::calibrate::tilt_of(&t.params),
            );
            let (deg, mm) = difference(&e.cam_se3_rig, &t.cam_se3_rig);
            CameraErrors {
                camera: t.id.clone(),
                intrinsics_px: [ke.fx - kt.fx, ke.fy - kt.fy, ke.cx - kt.cx, ke.cy - kt.cy],
                distortion: std::array::from_fn(|i| de[i] - dt[i]),
                tilt_deg: [(te[0] - tt[0]).to_degrees(), (te[1] - tt[1]).to_degrees()],
                extrinsics: [deg, mm],
            }
        })
        .collect();
    let HandeyeErrors {
        handeye,
        position_mm,
        lever_m,
        target,
    } = handeye_errors(
        estimate.handeye.as_ref(),
        truth.handeye.as_ref(),
        same_target,
    )?;
    let invariant = invariant_handeye(
        &estimate.cameras,
        estimate.handeye.as_ref(),
        &truth.cameras,
        truth.handeye.as_ref(),
    )?;
    Ok(ReplayCalibration {
        residuals,
        cameras,
        handeye,
        handeye_position_mm: position_mm,
        handeye_lever_m: lever_m,
        reference_camera: invariant.as_ref().map(|i| i.0.clone()),
        principal_point_rotation_deg: invariant.as_ref().map(|i| i.1),
        handeye_invariant: invariant.map(|i| i.2),
        target,
        cover_thickness_m,
    })
}

/// The reference camera (of the truth's cameras), the turn its principal-point error implies
/// (degrees) and the hand-eye error (degrees, mm) with that turn removed
/// ([`super::principal_point`]); `None` without a hand-eye or a reference camera. The cameras
/// are in the same order on both sides.
///
/// # Errors
///
/// Hand-eyes of different kinds ([`handeye_errors`]).
pub(super) fn invariant_handeye(
    estimate: &[TwinCamera],
    estimate_handeye: Option<&GtHandeye>,
    truth: &[TwinCamera],
    truth_handeye: Option<&GtHandeye>,
) -> Result<Option<(String, f64, [f64; 2])>> {
    let reference = principal_point::reference_camera(truth.iter().map(|c| &c.cam_se3_rig));
    let (Some(k), Some(e), Some(t)) = (reference, estimate_handeye, truth_handeye) else {
        return Ok(None);
    };
    let (Some(ce), Some(ct)) = (estimate.get(k), truth.get(k)) else {
        return Ok(None);
    };
    let (ke, kt) = (&ce.params.intrinsics, &ct.params.intrinsics);
    let omega =
        principal_point::principal_point_rotation([ke.cx - kt.cx, ke.cy - kt.cy], [kt.fx, kt.fy]);
    let turned = principal_point::without_rotation(e, &omega);
    let errors = handeye_errors(Some(&turned), Some(t), false)?;
    Ok(Some((
        ct.id.clone(),
        omega.norm().to_degrees(),
        errors.handeye,
    )))
}

/// A hand-eye's errors ([`ReplayCalibration`]).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HandeyeErrors {
    pub handeye: [f64; 2],
    pub position_mm: f64,
    pub lever_m: Option<f64>,
    pub target: Option<[f64; 2]>,
}

/// The hand-eye `estimate` against `truth` ([`compare`]).
///
/// # Errors
///
/// Hand-eyes of different kinds, or one on one side only.
pub(super) fn handeye_errors(
    estimate: Option<&GtHandeye>,
    truth: Option<&GtHandeye>,
    same_target: bool,
) -> Result<HandeyeErrors> {
    Ok(match (estimate, truth) {
        (Some(e), Some(t)) => {
            let eye_to_hand = match (e, t) {
                (GtHandeye::EyeInHand { .. }, GtHandeye::EyeInHand { .. }) => false,
                (GtHandeye::EyeToHand { .. }, GtHandeye::EyeToHand { .. }) => true,
                _ => bail!(
                    "the replay's hand-eye is {}, the truth's {}: they do not compare",
                    kind(e),
                    kind(t)
                ),
            };
            let ([he, te], [ht, tt]) = (poses(e), poses(t));
            let (a, d) = difference(&he, &ht);
            let (position_mm, lever_m) = if eye_to_hand {
                let (_, p) = difference(&he.inverse(), &ht.inverse());
                (p, Some(ht.translation.vector.norm()))
            } else {
                (d, None)
            };
            let target = same_target.then(|| {
                let (a, d) = difference(&te, &tt);
                [a, d]
            });
            HandeyeErrors {
                handeye: [a, d],
                position_mm,
                lever_m,
                target,
            }
        }
        (None, None) => HandeyeErrors {
            handeye: [f64::NAN, f64::NAN],
            position_mm: f64::NAN,
            lever_m: None,
            target: None,
        },
        (e, t) => bail!(
            "a hand-eye on one side only (replay {}, truth {})",
            e.map_or("none", kind),
            t.map_or("none", kind)
        ),
    })
}

fn kind(h: &GtHandeye) -> &'static str {
    match h {
        GtHandeye::EyeInHand { .. } => "eye-in-hand",
        GtHandeye::EyeToHand { .. } => "eye-to-hand",
    }
}

/// A hand-eye's two transforms: the rig's (`gripper_se3_rig`, `rig_se3_base`), the target's.
fn poses(h: &GtHandeye) -> [Isometry3<f64>; 2] {
    match h {
        GtHandeye::EyeInHand {
            gripper_se3_rig,
            base_se3_target,
            ..
        } => [*gripper_se3_rig, *base_se3_target],
        GtHandeye::EyeToHand {
            rig_se3_base,
            gripper_se3_target,
            ..
        } => [*rig_se3_base, *gripper_se3_target],
    }
}
