//! A replay's images as the studio shows them (P24e): each camera's rendered image at each view,
//! the true pixels of the target points it sees (`gt.json`), the features calibration-rs's
//! detector found in it (read back from the replay run's detection cache, which the replay filled
//! with every image's detection and its detail), and, when the replay's calibration ran, where the
//! estimate projects each of them. Reading them detects nothing and writes nothing.
//!
//! A residual of the replay's run (`run/report.json`) names its view by calibration-rs's index of
//! the views it kept, not the image, so it is paired with its feature by the observed pixel,
//! which is the detector's own (bit for bit) for the same camera.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use etendue_synth::dataset::{GroundTruth, GtView};
use serde::Serialize;
use vision_calibration_core::CameraParams;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_detect::{
    CacheError, CacheKey, CachedFeatures, DetectionCache, DetectionDetail, FsDetectionCache,
};
use vision_calibration_pipeline::dataset_runner::{
    Detection, cached_detection, cached_detection_through, detection_detail,
    detection_detail_through,
};

use super::dataset::MANIFEST;
use super::report::{REPLAY_REPORT, ReplayReport};
use crate::calibrate::{FeatureResidual, RUN_REPORT, Run};
use crate::load::read_json;
use crate::real::DETECTIONS;

/// The dataset folder in a replay's output folder.
const DATASET: &str = "dataset";
/// The replay's calibration run in its output folder.
const RUN: &str = "run";

/// One rendered image of a replay.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReplayImage {
    pub camera: String,
    pub capture: String,
    /// The image, relative to the replay's output folder (`dataset/images/<camera>/<capture>.png`).
    pub image: String,
    /// Its size, pixels: `[width, height]`.
    pub size: [u32; 2],
    /// The true pixels of the target points the camera sees.
    pub truth: Vec<[f64; 2]>,
    /// The features calibration-rs's detector found.
    pub detected: Vec<DetectedFeature>,
}

/// A detected feature, and where the replay's calibration projects it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DetectedFeature {
    pub pixel: [f64; 2],
    /// The estimate's projection of the feature; none when the calibration did not use it (or
    /// failed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub projected: Option<[f64; 2]>,
}

/// The images of the replay in `output` (the folder [`super::replay`] wrote), camera by camera,
/// view by view.
///
/// # Errors
///
/// A replay folder without its report, ground truth or dataset; a camera of the ground truth that
/// is not the dataset's in its place; an image that cannot be read, or whose detection and its
/// detail are not in the replay's detection cache.
pub fn replay_images(output: &Path) -> Result<Vec<ReplayImage>> {
    let report: ReplayReport = read_json(&output.join(REPLAY_REPORT), "replay report")?;
    let gt: GroundTruth = read_json(&output.join("gt.json"), "ground truth")?;
    let data = output.join(DATASET);
    let manifest = data.join(MANIFEST);
    let spec = DatasetSpec::from_path(&manifest)
        .with_context(|| format!("reading {}", manifest.display()))?;
    let run = output.join(RUN);
    let residuals = if report.calibration.is_some() {
        let kept: Run = read_json(&run.join(RUN_REPORT), "replay run report")?;
        kept.reports
            .into_iter()
            .next()
            .map(|r| r.residuals.features)
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let projected = Projections::new(&residuals);
    let cache = ReadOnly(FsDetectionCache::new(run.join(DETECTIONS)));
    let mut out = Vec::new();
    for (camera, id) in spec.cameras.iter().map(|c| &c.id).enumerate() {
        let gt_camera = gt
            .cameras
            .get(camera)
            .with_context(|| format!("the ground truth has no camera {id}"))?;
        anyhow::ensure!(
            &gt_camera.id == id,
            "the ground truth's camera {camera} is {}, the dataset's {id}",
            gt_camera.id
        );
        let size = gt_camera.resolution;
        for capture in &gt.captures {
            let view = capture
                .views
                .get(camera)
                .with_context(|| format!("capture {} has no camera {id}", capture.id))?;
            anyhow::ensure!(
                &view.camera == id,
                "capture {}: its view {camera} is camera {}, the dataset's {id}",
                capture.id,
                view.camera
            );
            let lens = match &report.first_pass {
                Some(f) => f.detection_lens(camera)?,
                None => None,
            };
            let detail = cached_detail(&spec, &data, camera, &view.image, &cache, lens.as_ref())?;
            out.push(ReplayImage {
                camera: id.clone(),
                capture: capture.id.clone(),
                image: format!("{DATASET}/{}", view.image),
                size,
                truth: truth(view),
                detected: detail
                    .features
                    .iter()
                    .map(|f| DetectedFeature {
                        pixel: f.image_xy,
                        projected: projected.of(id, f.image_xy),
                    })
                    .collect(),
            });
        }
    }
    Ok(out)
}

/// The detection of `image` (camera `camera`'s) and its detail, as the replay's cache holds them:
/// through `lens` when a distortion-aware calibration detected the camera through it.
fn cached_detail(
    spec: &DatasetSpec,
    data: &Path,
    camera: usize,
    image: &str,
    cache: &ReadOnly,
    lens: Option<&CameraParams>,
) -> Result<DetectionDetail> {
    let path = Path::new(image);
    let held = match lens {
        Some(lens) => cached_detection_through(spec, data, camera, path, cache, lens),
        None => cached_detection(spec, data, camera, path, cache),
    }
    .with_context(|| format!("reading the detection of {image}"))?;
    anyhow::ensure!(
        held.is_some_and(|h| h.detail_outcome.is_some()),
        "{image}: its detection is not in the replay's detection cache"
    );
    // Held with its detail, so this reads the cache and detects nothing.
    match lens {
        Some(lens) => {
            detection_detail_through(spec, data, camera, path, Detection::Cached(cache), lens)
        }
        None => detection_detail(spec, data, camera, path, Detection::Cached(cache)),
    }
    .with_context(|| format!("reading the detection of {image}"))
}

/// A detection cache that is read and never written.
struct ReadOnly(FsDetectionCache);

impl DetectionCache for ReadOnly {
    fn get(&self, key: &CacheKey) -> Result<Option<CachedFeatures>, CacheError> {
        self.0.get(key)
    }

    fn put(&self, _: &CacheKey, _: &CachedFeatures) -> Result<(), CacheError> {
        Ok(())
    }

    fn get_detail(&self, key: &CacheKey) -> Result<Option<DetectionDetail>, CacheError> {
        self.0.get_detail(key)
    }
}

/// The true pixels of the points `view` sees.
fn truth(view: &GtView) -> Vec<[f64; 2]> {
    view.points
        .iter()
        .filter(|p| p.visible())
        .filter_map(|p| p.pixel)
        .collect()
}

/// The calibration's projections by camera and observed pixel.
struct Projections<'a>(HashMap<(&'a str, [u64; 2]), [f64; 2]>);

impl<'a> Projections<'a> {
    fn new(residuals: &'a [FeatureResidual]) -> Self {
        Self(
            residuals
                .iter()
                .map(|f| ((f.camera.as_str(), bits(f.observed_px)), f.projected_px))
                .collect(),
        )
    }

    fn of(&self, camera: &str, pixel: [f64; 2]) -> Option<[f64; 2]> {
        self.0.get(&(camera, bits(pixel))).copied()
    }
}

fn bits(p: [f64; 2]) -> [u64; 2] {
    [p[0].to_bits(), p[1].to_bits()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn residual(camera: &str, observed: [f64; 2], projected: [f64; 2]) -> FeatureResidual {
        serde_json::from_value(serde_json::json!({
            "capture": "0", "camera": camera, "point": 0,
            "observed_px": observed, "projected_px": projected
        }))
        .unwrap()
    }

    #[test]
    fn a_feature_takes_the_projection_of_its_camera_and_pixel() {
        let residuals = [
            residual("cam0", [10.25, 20.5], [10.3, 20.4]),
            residual("cam1", [10.25, 20.5], [11.0, 21.0]),
        ];
        let p = Projections::new(&residuals);
        assert_eq!(p.of("cam0", [10.25, 20.5]), Some([10.3, 20.4]));
        assert_eq!(p.of("cam1", [10.25, 20.5]), Some([11.0, 21.0]));
        // Another pixel, by an ulp, or another camera: not the same feature.
        assert_eq!(
            p.of("cam0", [10.25, f64::from_bits(20.5f64.to_bits() + 1)]),
            None
        );
        assert_eq!(p.of("cam2", [10.25, 20.5]), None);
    }

    #[test]
    fn a_feature_without_a_projection_serialises_without_it() {
        let f = DetectedFeature {
            pixel: [1.0, 2.0],
            projected: None,
        };
        assert_eq!(
            serde_json::to_value(&f).unwrap(),
            serde_json::json!({"pixel": [1.0, 2.0]})
        );
    }

    #[test]
    fn the_replays_cache_is_read_and_never_written() {
        let dir = std::env::temp_dir().join(format!("etendue-views-{}", std::process::id()));
        let root = dir.join("detections");
        let key = CacheKey::from_inputs(b"image", "chessboard", &serde_json::json!({}));
        let features = CachedFeatures::new(Vec::new());
        FsDetectionCache::new(&root).put(&key, &features).unwrap();
        let before = files(&root);
        let other = CacheKey::from_inputs(b"another image", "chessboard", &serde_json::json!({}));
        let cache = ReadOnly(FsDetectionCache::new(&root));
        cache.put(&other, &features).unwrap();
        assert_eq!(files(&root), before);
        assert!(cache.get(&key).unwrap().is_some());
        assert!(cache.get(&other).unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every file under `dir`, with its length and modification time.
    fn files(dir: &Path) -> Vec<(std::path::PathBuf, u64, std::time::SystemTime)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let path = e.unwrap().path();
                let meta = std::fs::metadata(&path).unwrap();
                if meta.is_dir() {
                    stack.push(path);
                } else {
                    out.push((path, meta.len(), meta.modified().unwrap()));
                }
            }
        }
        out.sort();
        out
    }

    /// A replay kept on disk (`ETENDUE_REPLAY=<output folder>`, as `etendue real replay -o`
    /// wrote it): every image is listed, every feature has its detection, and with a calibration
    /// every residual of the run pairs with one feature. Nothing in the folder changes.
    ///
    /// `ETENDUE_REPLAY=<dir> cargo test -p etendue-cli replay_images_of_a_kept -- --ignored --nocapture`
    #[test]
    #[ignore = "a replay on disk (ETENDUE_REPLAY)"]
    fn replay_images_of_a_kept_replay() {
        let dir = std::path::PathBuf::from(std::env::var_os("ETENDUE_REPLAY").unwrap());
        let report: ReplayReport = read_json(&dir.join(REPLAY_REPORT), "replay report").unwrap();
        let before = files(&dir);
        let images = replay_images(&dir).unwrap();
        assert_eq!(files(&dir), before);
        assert_eq!(images.len(), report.views * report.cameras.len());
        for c in &report.cameras {
            let mine: Vec<_> = images.iter().filter(|i| i.camera == c.camera).collect();
            let detected: usize = mine.iter().map(|i| i.detected.len()).sum();
            assert_eq!(detected, c.features_detected, "{}", c.camera);
            assert!(mine.iter().all(|i| dir.join(&i.image).is_file()));
            assert!(mine.iter().all(|i| i.size[0] > 0 && i.size[1] > 0));
        }
        let paired: usize = images
            .iter()
            .flat_map(|i| &i.detected)
            .filter(|f| f.projected.is_some())
            .count();
        if let Some(c) = &report.calibration {
            assert_eq!(paired, c.residuals.count);
        } else {
            assert_eq!(paired, 0);
        }
        println!(
            "{} images, {paired} features with a projection",
            images.len()
        );
    }
}
