//! The twin of a real calibration (P20b): the same cell, robot poses and seen points, simulated.
//!
//! [`twin`] reads a run `etendue real calibrate` kept and builds its [`GroundTruth`] with
//! `etendue_synth::twin`:
//! - the truth is the run's result (calibration-rs's export): cameras, rig and hand-eye, and a
//!   laser workflow's planes (P20d2);
//! - the views are calibration-rs's dataset runner's input, rebuilt from the run's detection
//!   cache: the robot poses as the calibration took them, and each view's points as the real
//!   detector found them (the same views, cameras and feature order), and its laser pixels as
//!   the real extractor found them;
//! - the noise is the level the real run implies: calibration-rs's reprojection and laser line
//!   noise σ, and the robot's pose error it weighed the pose corrections with (estimated, by
//!   default).
//!
//! [`twin_of`] is the same from an export and the views it took, so a calibration that is not a
//! kept real run (a synthetic one standing in for it, gate T1-laser) is twinned the same way.
//!
//! The twin is calibrated by the trial loop of [`crate::calibrate`] with `auto`'s procedure, which
//! for a hand-eye dataset is the workflow the runner picks for the manifest with its default
//! configuration: the real run's. A laser stage on a frozen rig calibration
//! (`rig_laserline_device`) is calibrated by the same stage on the twin's truth as the frozen
//! calibration.

mod export;

pub(crate) use export::{Calibrated, calibrated};

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{
    MIN_STRIPE_POINTS, MIN_VIEW_POINTS, ObservationNoise, Observations, ObservedCapture,
    ObservedPoint, ObservedView,
};
use etendue_synth::twin::TwinView;
use nalgebra::Isometry3;
use serde_json::Value;
use vision_calibration_core::{CorrespondenceView, Pt2, Pt3, RunControl};
use vision_calibration_dataset::{DatasetSpec, ProblemKind};
use vision_calibration_detect::{
    CacheError, CacheKey, CachedFeatures, DetectionCache, DetectionDetail, FsDetectionCache,
};
use vision_calibration_pipeline::common::RigLaserlineView;
use vision_calibration_pipeline::dataset_runner::{
    Detection, build_rig_handeye_input, build_rig_handeye_laserline_input,
    build_rig_laserline_device_input, build_single_cam_handeye_input, camera_image_sizes,
};

use super::{DETECTIONS, DatasetSource};
use crate::calibrate::{RUN_CONFIG, RUN_REPORT, RUN_RESULT, Report, Run, RunConfig};
use crate::detect::laser::StripeExtractor;

/// A real run's twin: its truth, and the noise its observations get.
#[derive(Clone, Debug)]
pub struct Twin {
    /// The real dataset.
    pub source: DatasetSource,
    /// The real run's report (its first, and only, trial).
    pub real: Report,
    /// The twin's ground truth.
    pub gt: GroundTruth,
    /// The real run's noise: calibration-rs's reprojection and laser line σ and its robot pose
    /// error (`seed` 0).
    pub noise: ObservationNoise,
    /// calibration-rs's view scatter of the real run: how many times the variance of its
    /// parameters across views exceeds what its residual noise predicts (its σ is scaled by it);
    /// `None` when they agree.
    pub view_scatter: Option<f64>,
    /// The real detections as observations of the twin's truth: the same captures and points,
    /// the pixels the detector found, the laser pixels the extractor found, the robot poses as
    /// reported. Calibrating them is the real calibration (P20c calibrates subsets of them).
    pub observed: Observations,
}

/// One view a calibration took: its robot pose (none for a laser stage on a frozen rig
/// calibration), and per camera the target points and pixels the detector found and the laser
/// pixels the extractor found (`None` where it found none).
#[derive(Clone, Debug)]
pub struct TakenView {
    pub base_se3_tcp: Option<Isometry3<f64>>,
    pub cameras: Vec<Option<CorrespondenceView>>,
    /// Empty when the calibration has no laser.
    pub laser: Vec<Option<Vec<[f64; 2]>>>,
}

/// The twin of the real run kept in `run` (`etendue real calibrate`'s output folder). The
/// manifest and its images must still be where the run found them: the runner's input is rebuilt
/// from the run's detection cache, which is keyed by the images (the laser pixels too).
///
/// # Errors
///
/// A folder that is not a real run, a topology without a twin, an unreadable manifest or export,
/// a detection the cache no longer matches, or views that differ from the run's.
pub fn twin(run: &Path) -> Result<Twin> {
    let config: RunConfig = crate::read_json(&run.join(RUN_CONFIG), "run config")?;
    let Some(source) = config.real else {
        bail!(
            "{} is not a real dataset's run (`etendue real calibrate` keeps one)",
            run.display()
        );
    };
    // The twin calibrates with calibration-rs's default configuration (its procedure's); a run
    // calibrated with changes to it would be set against a differently configured calibration.
    ensure!(
        config.config.is_none(),
        "{} was calibrated with changes to calibration-rs's configuration \
         (`real calibrate --config`), which a twin does not take yet: twin a run calibrated \
         without them, or replay this one (`etendue real replay`)",
        run.display()
    );
    // Nor from a device spec's initial values: the twin's calibration would start from
    // calibration-rs's own initialisation, not the run's.
    ensure!(
        config.device_spec.is_none(),
        "{} was calibrated from a device spec's initial values (`real calibrate \
         --device-spec`), which a twin does not take yet: twin a run calibrated without one, or \
         replay this one (`etendue real replay`)",
        run.display()
    );
    let kept: Run = crate::read_json(&run.join(RUN_REPORT), "run report")?;
    let real = kept
        .reports
        .into_iter()
        .next()
        .context("the run has no report")?;
    let usable = real
        .real
        .as_ref()
        .context("the run's report is not a real one")?
        .usable_views;
    let spec = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let base = source.base_dir();
    let sizes = camera_image_sizes(&spec, &base)
        .with_context(|| format!("reading the images of {}", source.name()))?;
    let views = run_views(run, &spec, &base)?;
    check_views(&views, usable)?;
    let export: Value = crate::read_json(&run.join(RUN_RESULT), "calibration result")?;
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    twin_of(source, real, spec.topology, &ids, &sizes, &export, views)
}

/// Refuse `views` rebuilt from a run's detections unless they are the `usable` views it
/// calibrated.
///
/// # Errors
///
/// When their number differs: the images changed since.
pub(crate) fn check_views(views: &[TakenView], usable: usize) -> Result<()> {
    ensure!(
        views.len() == usable,
        "the detection cache gives {} views, the run calibrated {usable}: the images changed since",
        views.len(),
    );
    Ok(())
}

/// A run's detection cache, read only: an image it does not hold is an error (the images changed
/// since the run), never detected, and nothing is written into the run's folder.
struct RunDetections(FsDetectionCache);

impl DetectionCache for RunDetections {
    fn get(&self, key: &CacheKey) -> Result<Option<CachedFeatures>, CacheError> {
        match self.0.get(key)? {
            Some(features) => Ok(Some(features)),
            None => Err(CacheError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!(
                    "an image the run did not detect ({}): the images changed since the run",
                    key.file_name()
                ),
            ))),
        }
    }

    fn put(&self, key: &CacheKey, _: &CachedFeatures) -> Result<(), CacheError> {
        Err(CacheError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("the run's detections are read only ({})", key.file_name()),
        )))
    }

    fn get_detail(&self, key: &CacheKey) -> Result<Option<DetectionDetail>, CacheError> {
        self.0.get_detail(key)
    }
}

/// The views the real run kept in `run` took, in its order, rebuilt from its detection cache
/// (`spec` is its manifest, read from `base`): calibration-rs's dataset runner's input, as the
/// calibration took it. The cache is read only ([`RunDetections`]).
///
/// # Errors
///
/// A topology without a twin, or an image the cache does not hold.
pub(crate) fn run_views(run: &Path, spec: &DatasetSpec, base: &Path) -> Result<Vec<TakenView>> {
    let cache = RunDetections(FsDetectionCache::new(run.join(DETECTIONS)));
    let detection = Detection::Cached(&cache);
    let control = RunControl::default();
    let rig_view = |v: RigLaserlineView, pose| TakenView {
        base_se3_tcp: pose,
        cameras: v.cameras,
        laser: v.laser_pixels.into_iter().map(|l| l.map(pixels)).collect(),
    };
    Ok(match spec.topology {
        ProblemKind::SingleCamHandeye => {
            build_single_cam_handeye_input(spec, base, detection, &control)?
                .input
                .views
                .into_iter()
                .map(|v| TakenView {
                    base_se3_tcp: Some(v.meta.base_se3_gripper),
                    cameras: vec![Some(v.obs)],
                    laser: Vec::new(),
                })
                .collect()
        }
        ProblemKind::RigHandeye => build_rig_handeye_input(spec, base, detection, &control)?
            .input
            .views
            .into_iter()
            .map(|v| TakenView {
                base_se3_tcp: Some(v.meta.base_se3_gripper),
                cameras: v.obs.cameras,
                laser: Vec::new(),
            })
            .collect(),
        ProblemKind::RigHandeyeLaserline => {
            build_rig_handeye_laserline_input(spec, base, detection, &StripeExtractor, &control)?
                .input
                .views
                .into_iter()
                .map(|v| rig_view(v.obs, Some(v.meta.base_se3_gripper)))
                .collect()
        }
        ProblemKind::RigLaserlineDevice => {
            build_rig_laserline_device_input(spec, base, detection, &StripeExtractor, &control)?
                .input
                .dataset
                .views
                .into_iter()
                .map(|v| rig_view(v, None))
                .collect()
        }
        other => bail!(
            "a {other:?} dataset has no twin: the twin is of a hand-eye calibration \
             (single_cam_handeye, rig_handeye) or a rig's laser stage (rig_handeye_laserline, \
             rig_laserline_device)"
        ),
    })
}

/// The twin of a `topology` calibration of cameras `ids` (images of `sizes`): `export` is its
/// result (calibration-rs's export), `real` its report, `views` the views it took, in its order.
///
/// # Errors
///
/// A topology without a twin, an export that does not read as its topology's, views that do not
/// match it, or a found point or laser pixel the truth does not project.
pub fn twin_of(
    source: DatasetSource,
    real: Report,
    topology: ProblemKind,
    ids: &[String],
    sizes: &[[u32; 2]],
    export: &Value,
    views: Vec<TakenView>,
) -> Result<Twin> {
    let calibrated = export::calibrated(topology, ids, sizes, export)?;
    if calibrated.handeye.is_none() {
        ensure!(
            calibrated.rig_se3_target.len() == views.len(),
            "the result has {} target poses for {} views",
            calibrated.rig_se3_target.len(),
            views.len()
        );
    }
    let noise = export::noise(&calibrated, topology, &real)?;
    let twin_views: Vec<TwinView> = views
        .iter()
        .enumerate()
        .map(|(k, v)| TwinView {
            base_se3_tcp: v.base_se3_tcp,
            rig_se3_target: calibrated.rig_se3_target.get(k).copied(),
            points: v
                .cameras
                .iter()
                .map(|c| {
                    c.as_ref()
                        .map(|c| c.points_3d.iter().map(|p| [p.x, p.y, p.z]).collect())
                })
                .collect(),
            laser: v.laser.clone(),
        })
        .collect();
    let gt = etendue_synth::twin::twin(
        topology,
        &calibrated.cameras,
        calibrated.handeye.clone(),
        &twin_views,
    )?;
    let observed = observed(&gt, &views);
    Ok(Twin {
        source,
        real,
        gt,
        noise,
        view_scatter: calibrated
            .uncertainty
            .covariance()
            .and_then(|c| c.view_scatter),
        observed,
    })
}

/// The views a rig calibration of `obs` takes, in order: the captures where a camera sees at least
/// [`MIN_VIEW_POINTS`] target points, with each camera's points and laser pixels (at least
/// [`MIN_STRIPE_POINTS`]) and the robot pose as reported. Calibrating `obs` takes these views, so
/// they stand in for a real run's when a synthetic calibration is twinned.
#[must_use]
pub fn taken_views(obs: &Observations) -> Vec<TakenView> {
    let laser = obs
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .any(|v| !v.laser.is_empty());
    obs.captures
        .iter()
        .filter_map(|c| {
            let cameras: Vec<Option<CorrespondenceView>> = c
                .views
                .iter()
                .map(|v| {
                    (v.points.len() >= MIN_VIEW_POINTS)
                        .then(|| {
                            CorrespondenceView::new(
                                v.points
                                    .iter()
                                    .map(|p| {
                                        Pt3::new(p.target_xyz[0], p.target_xyz[1], p.target_xyz[2])
                                    })
                                    .collect(),
                                v.points
                                    .iter()
                                    .map(|p| Pt2::new(p.pixel[0], p.pixel[1]))
                                    .collect(),
                            )
                            .ok()
                        })
                        .flatten()
                })
                .collect();
            cameras.iter().any(Option::is_some).then(|| TakenView {
                base_se3_tcp: c.base_se3_tcp,
                cameras,
                laser: if laser {
                    c.views
                        .iter()
                        .map(|v| (v.laser.len() >= MIN_STRIPE_POINTS).then(|| v.laser.clone()))
                        .collect()
                } else {
                    Vec::new()
                },
            })
        })
        .collect()
}

fn pixels(p: Vec<Pt2>) -> Vec<[f64; 2]> {
    p.into_iter().map(|p| [p.x, p.y]).collect()
}

/// The real detections as observations of the twin's truth: its captures and points, the pixels
/// the detector found, the laser pixels the extractor found, and the robot poses as reported.
fn observed(gt: &GroundTruth, views: &[TakenView]) -> Observations {
    let captures = gt
        .captures
        .iter()
        .zip(views)
        .map(|(capture, taken)| ObservedCapture {
            id: capture.id.clone(),
            base_se3_tcp: capture.base_se3_tcp,
            views: capture
                .views
                .iter()
                .enumerate()
                .map(|(i, v)| ObservedView {
                    camera: v.camera.clone(),
                    points: v
                        .points
                        .iter()
                        .zip(taken.cameras[i].iter().flat_map(|c| &c.points_2d))
                        .map(|(p, px)| {
                            let b = &gt.target.points[p.point];
                            ObservedPoint {
                                point: p.point,
                                target_xyz: b.xyz().coords.into(),
                                pixel: [px.x, px.y],
                                outlier: false,
                            }
                        })
                        .collect(),
                    laser: taken.laser.get(i).cloned().flatten().unwrap_or_default(),
                })
                .collect(),
        })
        .collect();
    Observations {
        noise: ObservationNoise::default(),
        captures,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calibrate::RunOptions;

    fn scratch(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("etendue-twin-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A run calibrated from a device spec is refused, not twinned from calibration-rs's own
    /// initialisation.
    #[test]
    fn a_device_spec_run_is_refused() {
        let run = scratch("spec");
        let config = RunConfig {
            version: 4,
            dataset: "dataset".to_owned(),
            options: RunOptions::default(),
            real: Some(DatasetSource {
                id: None,
                manifest: "dataset/dataset.toml".to_owned(),
            }),
            twin: None,
            export: None,
            config: None,
            device_spec: Some("device_spec.json".to_owned()),
        };
        std::fs::write(
            run.join(RUN_CONFIG),
            serde_json::to_string(&config).unwrap(),
        )
        .unwrap();
        let error = twin(&run).unwrap_err().to_string();
        assert!(error.contains("device spec"), "{error}");
        std::fs::remove_dir_all(&run).unwrap();
    }

    /// A run's detections are read only: an image they do not hold is an error, and nothing is
    /// written into the run's folder.
    #[test]
    fn a_runs_detections_are_read_only() {
        let run = scratch("cache");
        let cache = RunDetections(FsDetectionCache::new(run.join(DETECTIONS)));
        let key = CacheKey::from_inputs(b"an image", "ringgrid", &());
        let error = cache.get(&key).unwrap_err().to_string();
        assert!(error.contains("images changed"), "{error}");
        assert!(cache.put(&key, &CachedFeatures::new(Vec::new())).is_err());
        assert!(!run.join(DETECTIONS).exists());
        std::fs::remove_dir_all(&run).unwrap();
    }
}
