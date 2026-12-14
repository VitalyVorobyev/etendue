//! What a run measured of its blur: every feature its detector found with a blur, where the
//! calibration puts it in its camera's frame, and which board points each view could have shown.
//!
//! The detections are the run's own (its detection cache, as the twin reads them: the dataset's
//! images must still be where the run found them). Each view's target pose is the calibration's,
//! through its robot-pose corrections when it refined them ([`super::super::twin::robot`]); the
//! recorded poses are kept for [`GeometryCheck`], which says what the corrections are worth in
//! pixels. The board is seen as the calibration says ([`Sight`]): through the cover it states, the
//! blur shifts it estimated on every detection compared with a projection.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use etendue_synth::twin::TwinCamera;
use nalgebra::{Isometry3, Point3, Vector3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vision_calibration_core::CameraModel;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_pipeline::dataset_runner::camera_image_sizes;

use super::super::replay::{ReplayTarget, replay_target};
use super::super::twin::{self, robot};
use super::sight::Sight;
use crate::calibrate::{RUN_CONFIG, RUN_REPORT, RUN_RESULT, Run, RunConfig};
use crate::load::read_json;

/// A board point's key: its calibration-rs target coordinates on a 10 nm lattice (board points are
/// on a 1 µm lattice at least).
fn key(p: &Point3<f64>) -> [i64; 3] {
    [p.x, p.y, p.z].map(|c| (c * 1e8).round() as i64)
}

/// One detected feature with its measured blur.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    /// The camera's index.
    pub camera: usize,
    /// The view's index.
    pub view: usize,
    /// The board point's index (the manifest's board, as [`replay_target`] numbers it).
    pub point: usize,
    /// The point in the camera's projection frame (the calibration's view pose).
    pub in_camera: Point3<f64>,
    /// The target's normal in the camera's frame, toward the camera.
    pub normal: Vector3<f64>,
    /// The detected pixel.
    pub pixel: [f64; 2],
    /// The detector's PSF covariance `[xx, xy, yy]` (px², the pixel included).
    pub psf_px2: [f64; 3],
    /// Its reprojection residual in the run's calibration, `|observed − projected|²` (px²), if the
    /// run's report has it.
    pub residual_px2: Option<f64>,
}

impl Feature {
    /// `√(tr Σ / 2)` (px), as calibration-rs's `PointBlur::sigma_px`.
    #[must_use]
    pub fn sigma_px(&self) -> f64 {
        (0.5 * (self.psf_px2[0] + self.psf_px2[2])).sqrt()
    }
}

/// How well the calibration's view poses put the board on the detections, per camera: the median
/// distance (px) from a detection to its point's projection, through the calibration's corrected
/// robot poses and through the recorded ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct GeometryCheck {
    pub camera: String,
    /// Detections compared.
    pub detections: usize,
    /// Median |detected − projected| (px), the views posed as the calibration corrected them.
    pub median_px_corrected: f64,
    /// The same with the recorded robot poses.
    pub median_px_recorded: f64,
}

/// The robot-pose corrections of a run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Corrections {
    /// Views corrected.
    pub views: usize,
    /// Median and largest rotation (degrees).
    pub rotation_deg: [f64; 2],
    /// Median and largest translation (mm).
    pub translation_mm: [f64; 2],
    /// The largest difference between the corrected chain's view poses and the ones the export
    /// states (rotation in degrees, translation in mm), where it states them.
    pub export_mismatch: Option<[f64; 2]>,
}

/// A run's blur measurements and its geometry.
pub struct RunFeatures {
    /// The dataset's id, else its manifest's file name.
    pub dataset: String,
    /// The manifest's board.
    pub target: vision_calibration_dataset::TargetSpec,
    /// The cameras as calibrated.
    pub cameras: Vec<TwinCamera>,
    /// Views.
    pub views: usize,
    /// Every feature detected with a blur.
    pub features: Vec<Feature>,
    /// Features detected without one.
    pub without_blur: usize,
    /// Per camera and view, the board points whose projection lies inside the image (2 px in).
    pub expected: Vec<Vec<Vec<usize>>>,
    /// Per camera and view, the board points detected (with a blur or without).
    pub detected: Vec<Vec<Vec<usize>>>,
    pub geometry: Vec<GeometryCheck>,
    pub corrections: Option<Corrections>,
    /// The views' robot poses as calibrated (`base_se3_tcp`, corrected).
    pub corrected_poses: Vec<Isometry3<f64>>,
    /// The views' robot poses as the dataset gives them.
    pub recorded_poses: Vec<Isometry3<f64>>,
    /// The cover and blur shifts the board is seen with.
    pub sight: Sight,
}

/// A residual's key: the camera and the observed pixel on a 1e-6 px lattice.
fn residual_key(camera: &str, px: [f64; 2]) -> (String, [i64; 2]) {
    (camera.to_owned(), px.map(|c| (c * 1e6).round() as i64))
}

/// The run's reprojection residuals, `|observed − projected|²` by camera and observed pixel.
fn residuals(run: &Path) -> HashMap<(String, [i64; 2]), f64> {
    let Ok(kept) = read_json::<Run>(&run.join(RUN_REPORT), "run report") else {
        return HashMap::new();
    };
    kept.reports
        .first()
        .map(|r| {
            r.residuals
                .features
                .iter()
                .map(|f| {
                    let [o, p] = [f.observed_px, f.projected_px];
                    (
                        residual_key(&f.camera, o),
                        (o[0] - p[0]).powi(2) + (o[1] - p[1]).powi(2),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len().is_multiple_of(2) {
        0.5 * (v[m - 1] + v[m])
    } else {
        v[m]
    }
}

/// The export's own per-view target poses in the observer's frame, if it states them
/// (`rig_se3_target` of a rig's hand-eye, `cam_se3_target` of a single camera's).
fn exported_views(export: &Value) -> Option<Vec<Isometry3<f64>>> {
    ["rig_se3_target", "cam_se3_target"]
        .iter()
        .find_map(|k| serde_json::from_value(export.get(*k)?.clone()).ok())
        .filter(|v: &Vec<Isometry3<f64>>| !v.is_empty())
}

/// The blur measurements of the real run kept in `run`.
///
/// # Errors
///
/// A run that does not read, a calibration without a hand-eye, images that changed since the run
/// detected them, a board the replay cannot draw, or no feature with a measured blur (detect with
/// blur measurement on: a ring grid always, a chessboard with the manifest's
/// `detector.measure_blur`).
pub fn run_features(run: &Path) -> Result<RunFeatures> {
    let config: RunConfig = read_json(&run.join(RUN_CONFIG), "run config")?;
    let Some(source) = config.real else {
        bail!("{} is not a real dataset's run", run.display());
    };
    let kept: Run = read_json(&run.join(RUN_REPORT), "run report")?;
    let summary = kept
        .reports
        .first()
        .and_then(|r| r.real.as_ref())
        .context("the run's report is not a real one")?;
    let made_by = summary.calibration_rs.as_deref();
    twin::refuse_other_release(run, made_by)?;
    let manifest = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let spec = super::super::detector_spec(&manifest, config.config.as_ref())?;
    let base = source.base_dir();
    let sizes = camera_image_sizes(&spec, &base)?;
    let export: Value = read_json(&run.join(RUN_RESULT), "calibration result")?;
    let views = twin::run_views(run, &spec, &base, made_by)?;
    twin::check_views(
        run,
        &views,
        summary.usable_views,
        &export,
        super::super::distortion_aware(&spec),
    )?;
    let taken = views.views;
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let truth = twin::calibrated(spec.topology, &ids, &sizes, &export)?;
    let handeye = truth
        .handeye
        .as_ref()
        .context("the run's calibration has no hand-eye")?;
    let recorded = taken
        .iter()
        .map(|v| v.base_se3_tcp.context("a view without a robot pose"))
        .collect::<Result<Vec<_>>>()?;
    let corrected_poses = robot::corrected(&recorded, &truth.robot_deltas);
    let views_corrected = robot::observer_se3_target(handeye, &corrected_poses);
    let views_recorded = robot::observer_se3_target(handeye, &recorded);
    let corrections = (!truth.robot_deltas.is_empty()).then(|| {
        let sizes: Vec<[f64; 2]> = recorded
            .iter()
            .zip(&corrected_poses)
            .map(|(r, c)| robot::correction_size(r, c))
            .collect();
        let pick = |i: usize, scale: f64| {
            let v: Vec<f64> = sizes.iter().map(|s| s[i] * scale).collect();
            [median(v.clone()), v.iter().copied().fold(0.0, f64::max)]
        };
        let export_mismatch = exported_views(&export)
            .filter(|e| e.len() == views_corrected.len())
            .map(|e| {
                e.iter()
                    .zip(&views_corrected)
                    .fold([0.0_f64; 2], |m, (a, b)| {
                        let [r, t] = robot::correction_size(a, b);
                        [m[0].max(r.to_degrees()), m[1].max(t * 1e3)]
                    })
            });
        Corrections {
            views: sizes.len(),
            rotation_deg: pick(0, 180.0 / std::f64::consts::PI),
            translation_mm: pick(1, 1e3),
            export_mismatch,
        }
    });

    let board = replay_target(&spec.target)?;
    let models: Vec<CameraModel> = truth
        .cameras
        .iter()
        .map(|c| c.params.build())
        .collect::<std::result::Result<_, _>>()?;
    let posed = |views: &[Isometry3<f64>]| -> Vec<Vec<Isometry3<f64>>> {
        views
            .iter()
            .map(|v| truth.cameras.iter().map(|c| c.cam_se3_rig * v).collect())
            .collect()
    };
    let (poses, recorded_posed) = (posed(&views_corrected), posed(&views_recorded));
    let residuals = residuals(run);
    let sight = Sight::of_export(&export);
    let found = collect(
        &taken,
        &truth.cameras,
        &models,
        &poses,
        &board,
        &sight,
        |i, _, _, px| {
            residuals
                .get(&residual_key(&truth.cameras[i].id, px))
                .copied()
        },
    )?;
    let [corrected_offsets, recorded_offsets] =
        [&poses, &recorded_posed].map(|p| offsets(&taken, &models, p, &sight));
    let geometry = truth
        .cameras
        .iter()
        .zip(corrected_offsets.into_iter().zip(recorded_offsets))
        .map(|(c, (corr, rec))| GeometryCheck {
            camera: c.id.clone(),
            detections: corr.len(),
            median_px_corrected: median(corr),
            median_px_recorded: median(rec),
        })
        .collect();
    Ok(RunFeatures {
        dataset: source.id.clone().unwrap_or_else(|| {
            source
                .manifest()
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        }),
        target: spec.target.clone(),
        cameras: truth.cameras,
        views: taken.len(),
        features: found.features,
        without_blur: found.without_blur,
        expected: found.expected,
        detected: found.detected,
        geometry,
        corrections,
        corrected_poses,
        recorded_poses: recorded,
        sight,
    })
}

/// What [`collect`] finds.
pub(super) struct Collected {
    pub features: Vec<Feature>,
    pub without_blur: usize,
    pub expected: Vec<Vec<Vec<usize>>>,
    pub detected: Vec<Vec<Vec<usize>>>,
}

/// The features of the views `taken` (each camera's detections) with the board posed at `poses`
/// (per view, per camera: the target in the camera's projection frame) and seen through `sight`,
/// each with the residual `residual(camera, view, point, pixel)` gives, and per camera and view the
/// board points the model projects inside the image and those detected.
pub(super) fn collect(
    taken: &[twin::TakenView],
    cameras: &[TwinCamera],
    models: &[CameraModel],
    poses: &[Vec<Isometry3<f64>>],
    board: &ReplayTarget,
    sight: &Sight,
    residual: impl Fn(usize, usize, usize, [f64; 2]) -> Option<f64>,
) -> Result<Collected> {
    let index: HashMap<[i64; 3], usize> = board
        .calibration_xyz
        .iter()
        .enumerate()
        .map(|(i, p)| (key(p), i))
        .collect();
    let mut features = Vec::new();
    let mut without_blur = 0;
    let mut expected = vec![vec![Vec::new(); taken.len()]; cameras.len()];
    let mut detected = expected.clone();
    for (k, view) in taken.iter().enumerate() {
        for (i, camera) in cameras.iter().enumerate() {
            let pose = poses[k][i];
            let model = &models[i];
            let [w, h] = camera.resolution.map(f64::from);
            for (p, xyz) in board.calibration_xyz.iter().enumerate() {
                let q = sight.projected(&pose, xyz);
                let inside = q.z > 0.0
                    && model.project_point(&q).is_some_and(|px| {
                        px.x >= 2.0 && px.y >= 2.0 && px.x <= w - 3.0 && px.y <= h - 3.0
                    });
                if inside {
                    expected[i][k].push(p);
                }
            }
            let Some(obs) = view.cameras.get(i).and_then(Option::as_ref) else {
                continue;
            };
            // The target's +Z (its print faces −Z in calibration-rs's frame) toward the camera.
            let z = pose.rotation * Vector3::z();
            let normal = if z.dot(&pose.translation.vector) > 0.0 {
                -z
            } else {
                z
            };
            for (j, (p3, p2)) in obs.points_3d.iter().zip(&obs.points_2d).enumerate() {
                let point = *index
                    .get(&key(p3))
                    .context("a detection that is not a board point")?;
                detected[i][k].push(point);
                let pixel = [p2.x, p2.y];
                match obs.blur(j) {
                    Some(b) => features.push(Feature {
                        camera: i,
                        view: k,
                        point,
                        in_camera: sight.focused(&pose, p3),
                        normal,
                        pixel,
                        psf_px2: b.psf_px(),
                        residual_px2: residual(i, k, point, pixel),
                    }),
                    None => without_blur += 1,
                }
            }
        }
    }
    Ok(Collected {
        features,
        without_blur,
        expected,
        detected,
    })
}

/// Per camera, the distance (px) from each detection of `taken` to the pixel `sight` predicts for
/// it with the board posed at `poses` (as [`collect`]'s).
fn offsets(
    taken: &[twin::TakenView],
    models: &[CameraModel],
    poses: &[Vec<Isometry3<f64>>],
    sight: &Sight,
) -> Vec<Vec<f64>> {
    let mut out = vec![Vec::new(); models.len()];
    for (k, view) in taken.iter().enumerate() {
        for (i, model) in models.iter().enumerate() {
            let Some(obs) = view.cameras.get(i).and_then(Option::as_ref) else {
                continue;
            };
            for (j, (p3, p2)) in obs.points_3d.iter().zip(&obs.points_2d).enumerate() {
                let sigma = obs.blur(j).map(|b| b.sigma_px());
                if let Some(px) = sight.predicted_px(i, model, &poses[k][i], p3, sigma) {
                    out[i].push(((px[0] - p2.x).powi(2) + (px[1] - p2.y).powi(2)).sqrt());
                }
            }
        }
    }
    out
}
