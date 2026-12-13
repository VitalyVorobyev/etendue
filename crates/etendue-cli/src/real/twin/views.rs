//! The views a kept real run took, rebuilt read-only from its detection cache, and the run of
//! another calibration-rs release, whose cache this build cannot read ([`OtherCalibrationRs`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use vision_calibration_core::{Pt2, RunControl, data_relative_path};
use vision_calibration_dataset::{DatasetSpec, ProblemKind};
use vision_calibration_detect::{
    CacheError, CacheKey, CachedFeatures, DetectionCache, DetectionDetail, FsDetectionCache,
};
use vision_calibration_pipeline::common::RigLaserlineView;
use vision_calibration_pipeline::dataset_runner::{
    Detection, build_rig_handeye_input, build_rig_handeye_laserline_input,
    build_rig_laserline_device_input, build_single_cam_handeye_input,
};

use super::TakenView;
use crate::calibrate::CALIBRATION_RS;
use crate::detect::laser::StripeExtractor;
use crate::real::DETECTIONS;

/// The views a kept run took, rebuilt from its detections ([`run_views`]), with the target image
/// of each view and camera (`paths[view][camera]`, relative to the dataset's folder where it lies
/// in it, as calibration-rs's export spells them in `diagnostics.image_manifest`; `None` where the
/// camera gave the view nothing).
#[derive(Debug)]
pub(crate) struct RunViews {
    pub views: Vec<TakenView>,
    pub paths: Vec<Vec<Option<PathBuf>>>,
}

/// Refuse a run another calibration-rs release made (`made_by`, the release its report records),
/// or one that records none whose cache misses ([`run_views`] tells that one apart).
///
/// # Errors
///
/// [`OtherCalibrationRs`] when `made_by` is another release than this etendue's.
pub(crate) fn refuse_other_release(run: &Path, made_by: Option<&str>) -> Result<()> {
    if let Some(v) = made_by.filter(|v| *v != CALIBRATION_RS) {
        return Err(OtherCalibrationRs {
            run: run.to_path_buf(),
            made_by: Some(v.to_owned()),
        }
        .into());
    }
    Ok(())
}

/// A kept run made by another calibration-rs release than this etendue's ([`CALIBRATION_RS`]):
/// its detection cache is keyed by the release that made it, so this build cannot read it, and
/// the run must be calibrated again (`etendue real calibrate`). Never re-detected silently: the
/// views and detections would no longer be the run's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherCalibrationRs {
    /// The run's folder.
    pub run: PathBuf,
    /// The release the run records; `None` for a run kept before etendue recorded it
    /// (calibration-rs 1.1.0 and earlier).
    pub made_by: Option<String>,
}

impl std::fmt::Display for OtherCalibrationRs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let made_by = self.made_by.as_ref().map_or_else(
            || "an earlier calibration-rs (the run records no release: 1.1.0 or before)".to_owned(),
            |v| format!("calibration-rs {v}"),
        );
        write!(
            f,
            "{} was calibrated by {made_by}, and this etendue runs calibration-rs {CALIBRATION_RS}, \
             whose detection cache keys differ: re-run `etendue real calibrate` on its dataset to \
             replay or twin it",
            self.run.display()
        )
    }
}

impl std::error::Error for OtherCalibrationRs {}

/// A run's detection cache, read only: an image it does not hold is an error (the images changed
/// since the run), never detected, and nothing is written into the run's folder. It notes a miss,
/// so that a run that records no release can be told apart ([`OtherCalibrationRs`]).
struct RunDetections(FsDetectionCache, AtomicBool);

impl RunDetections {
    fn new(run: &Path) -> Self {
        Self(
            FsDetectionCache::new(run.join(DETECTIONS)),
            AtomicBool::new(false),
        )
    }
}

impl DetectionCache for RunDetections {
    fn get(&self, key: &CacheKey) -> Result<Option<CachedFeatures>, CacheError> {
        match self.0.get(key)? {
            Some(features) => Ok(Some(features)),
            None => Err(CacheError::Io({
                self.1.store(true, Ordering::Relaxed);
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!(
                        "an image the run did not detect ({}): the images changed since the run",
                        key.file_name()
                    ),
                )
            })),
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
/// (`spec` is its manifest with the run's detector settings, read from `base`): calibration-rs's
/// dataset runner's input, as the calibration took it. The cache is read only ([`RunDetections`]).
/// `made_by` is the calibration-rs release the run records ([`super::RealSummary::calibration_rs`]).
/// A distortion-aware run's views are rebuilt from its plain detections, its first pass, and may
/// not be the result's: [`super::check_views`] tells.
///
/// # Errors
///
/// [`OtherCalibrationRs`] for a run another calibration-rs release made (or one that records none
/// and whose detections this release does not hold); a topology without a twin, or an image the
/// cache does not hold (the images changed since the run).
pub(crate) fn run_views(
    run: &Path,
    spec: &DatasetSpec,
    base: &Path,
    made_by: Option<&str>,
) -> Result<RunViews> {
    refuse_other_release(run, made_by)?;
    let cache = RunDetections::new(run);
    match taken(spec, base, &cache) {
        Err(_) if made_by.is_none() && cache.1.load(Ordering::Relaxed) => Err(OtherCalibrationRs {
            run: run.to_path_buf(),
            made_by: None,
        }
        .into()),
        views => views,
    }
}

/// [`run_views`] on `cache`.
fn taken(spec: &DatasetSpec, base: &Path, cache: &RunDetections) -> Result<RunViews> {
    let plain = crate::real::config::plain(spec);
    let spec = &plain;
    let detection = Detection::Cached(cache);
    let control = RunControl::default();
    let relative = |p: PathBuf| data_relative_path(base, &p);
    let rig_paths = |paths: Vec<Vec<Option<PathBuf>>>| -> Vec<Vec<Option<PathBuf>>> {
        paths
            .into_iter()
            .map(|v| v.into_iter().map(|p| p.map(relative)).collect())
            .collect()
    };
    let rig_view = |v: RigLaserlineView, pose| TakenView {
        base_se3_tcp: pose,
        cameras: v.cameras,
        laser: v.laser_pixels.into_iter().map(|l| l.map(pixels)).collect(),
    };
    Ok(match spec.topology {
        ProblemKind::SingleCamHandeye => {
            let built = build_single_cam_handeye_input(spec, base, detection, &control)?;
            RunViews {
                paths: built
                    .view_paths
                    .into_iter()
                    .map(|p| vec![Some(relative(p))])
                    .collect(),
                views: built
                    .input
                    .views
                    .into_iter()
                    .map(|v| TakenView {
                        base_se3_tcp: Some(v.meta.base_se3_gripper),
                        cameras: vec![Some(v.obs)],
                        laser: Vec::new(),
                    })
                    .collect(),
            }
        }
        ProblemKind::RigHandeye => {
            let built = build_rig_handeye_input(spec, base, detection, &control)?;
            RunViews {
                paths: rig_paths(built.view_paths),
                views: built
                    .input
                    .views
                    .into_iter()
                    .map(|v| TakenView {
                        base_se3_tcp: Some(v.meta.base_se3_gripper),
                        cameras: v.obs.cameras,
                        laser: Vec::new(),
                    })
                    .collect(),
            }
        }
        ProblemKind::RigHandeyeLaserline => {
            let built = build_rig_handeye_laserline_input(
                spec,
                base,
                detection,
                &StripeExtractor,
                &control,
            )?;
            RunViews {
                paths: rig_paths(built.view_paths),
                views: built
                    .input
                    .views
                    .into_iter()
                    .map(|v| rig_view(v.obs, Some(v.meta.base_se3_gripper)))
                    .collect(),
            }
        }
        ProblemKind::RigLaserlineDevice => {
            let built = build_rig_laserline_device_input(
                spec,
                base,
                detection,
                &StripeExtractor,
                &control,
            )?;
            RunViews {
                paths: rig_paths(built.view_paths),
                views: built
                    .input
                    .dataset
                    .views
                    .into_iter()
                    .map(|v| rig_view(v, None))
                    .collect(),
            }
        }
        other => bail!(
            "a {other:?} dataset has no twin: the twin is of a hand-eye calibration \
             (single_cam_handeye, rig_handeye) or a rig's laser stage (rig_handeye_laserline, \
             rig_laserline_device)"
        ),
    })
}

fn pixels(p: Vec<Pt2>) -> Vec<[f64; 2]> {
    p.into_iter().map(|p| [p.x, p.y]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("etendue-views-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    /// A one-camera hand-eye manifest of three images (whatever their bytes: the cache is looked
    /// up by them before they are decoded) in `dir`.
    fn manifest(dir: &Path) -> DatasetSpec {
        let identity = "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\n";
        std::fs::write(dir.join("poses.txt"), identity.repeat(3)).unwrap();
        let paths: Vec<String> = (0..3).map(|k| format!("{k}.png")).collect();
        for p in &paths {
            std::fs::write(dir.join(p), p.as_bytes()).unwrap();
        }
        serde_json::from_value(serde_json::json!({
            "version": 1,
            "topology": "single_cam_handeye",
            "cameras": [{"id": "cam0", "images": {"kind": "list", "paths": paths}}],
            "target": {"kind": "chessboard", "rows": 7, "cols": 9, "square_size_m": 0.02},
            "robot_poses": {"path": "poses.txt", "format": "rowmajor4x4"},
            "pose_pairing": {"kind": "by_index"},
            "pose_convention": {"transform": "t_base_tcp", "rotation_format": "matrix4x4_row_major",
                                "translation_units": "mm"},
        }))
        .unwrap()
    }

    /// A run another calibration-rs release made is refused with what to do, before its cache is
    /// read; one that records no release and whose detections this release does not hold is the
    /// same; one this release made, whose images changed, says so.
    #[test]
    fn a_run_of_another_calibration_rs_is_told_to_be_calibrated_again() {
        let run = scratch("release");
        let spec = manifest(&run);
        let error = run_views(&run, &spec, &run, Some("1.1.0")).unwrap_err();
        let other = error.downcast_ref::<OtherCalibrationRs>().expect("typed");
        assert_eq!(other.made_by.as_deref(), Some("1.1.0"));
        let text = error.to_string();
        assert!(text.contains("calibration-rs 1.1.0"), "{text}");
        assert!(text.contains("re-run `etendue real calibrate`"), "{text}");
        assert!(!text.contains("images changed"), "{text}");

        let error = run_views(&run, &spec, &run, None).unwrap_err();
        let other = error.downcast_ref::<OtherCalibrationRs>().expect("typed");
        assert_eq!(other.made_by, None);
        assert!(error.to_string().contains("1.1.0 or before"), "{error}");

        let error = run_views(&run, &spec, &run, Some(CALIBRATION_RS)).unwrap_err();
        assert!(error.downcast_ref::<OtherCalibrationRs>().is_none());
        assert!(format!("{error:#}").contains("images changed"), "{error:#}");
        assert!(!run.join(DETECTIONS).exists());
        std::fs::remove_dir_all(&run).unwrap();
    }

    /// A run's detections are read only: an image they do not hold is an error, and nothing is
    /// written into the run's folder.
    #[test]
    fn a_runs_detections_are_read_only() {
        let run = scratch("cache");
        let cache = RunDetections::new(&run);
        let key = CacheKey::from_inputs(b"an image", "ringgrid", &());
        let error = cache.get(&key).unwrap_err().to_string();
        assert!(error.contains("images changed"), "{error}");
        assert!(cache.put(&key, &CachedFeatures::new(Vec::new())).is_err());
        assert!(!run.join(DETECTIONS).exists());
        std::fs::remove_dir_all(&run).unwrap();
    }
}
