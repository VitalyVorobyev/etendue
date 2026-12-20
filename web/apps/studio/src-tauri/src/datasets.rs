//! A rendered dataset on disk, as the camera wall shows it: which captures have images, what the
//! detector found in them against the ground truth, what the render was exposed and lit with,
//! and a calibration's per-camera reprojection RMS. The files are the ones `etendue gt | render |
//! detect | calibrate` write (`gt.json`, `images/`, `features.json`, `laser_features.json`,
//! `photometric_report.json`, `job.json`, `calibration.json`); nothing is computed here that
//! they do not hold, beyond the RMS of the residuals a calibration lists.
//!
//! A dataset's ground truth can be tens of megabytes: [`index`] reads it once and the parsed
//! captures are kept ([`DatasetCache`]) for [`capture`], which answers one capture at a time, as
//! the timeline moves. A file changed on disk (a new detection) is read again.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use anyhow::{Context, Result, bail};
use etendue_cli::detect::laser::{LaserFeatures, StripeCheck};
use etendue_cli::detect::{CameraSummary, Check, Feature, Features, LASER_FEATURES, ViewStatus};
use etendue_cli::render::photometric::{self, PhotometricReport};
use etendue_synth::gt::GtPoint;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::access::Access;

/// `gt.json`, as far as the wall reads it (the ground truth's own type refuses fields it does
/// not know; a dataset is read by what it holds).
#[derive(Deserialize)]
struct Gt {
    #[serde(default)]
    cameras: Vec<GtCamera>,
    target: GtTarget,
    captures: Vec<GtCapture>,
}

#[derive(Deserialize)]
struct GtCamera {
    id: String,
}

#[derive(Deserialize)]
struct GtTarget {
    id: String,
    points: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct GtCapture {
    id: String,
    sample: usize,
    t: f64,
    world_se3_target: Pose,
    views: Vec<GtView>,
}

#[derive(Deserialize)]
struct GtView {
    camera: String,
    points: Vec<GtPoint>,
    #[serde(default)]
    laser_points: Vec<GtStripeView>,
}

#[derive(Deserialize)]
struct GtStripeView {
    points: Vec<GtPoint>,
}

/// An SE3 as the wire format writes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Pose {
    rotation: [f64; 4],
    translation: [f64; 3],
}

/// One capture of a dataset.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CaptureEntry {
    pub(crate) id: String,
    /// The baked sample it was taken at.
    pub(crate) sample: usize,
    pub(crate) t: f64,
    /// Where the target was: the studio compares it with its own bake, to tell a dataset of
    /// another scenario.
    pub(crate) world_se3_target: Pose,
}

/// The images of one camera, by capture id.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct CameraImages {
    pub(crate) camera: String,
    /// Captures with a target-frame image (`<capture>.png`).
    pub(crate) target: Vec<String>,
    /// Captures with a laser-frame image (`<capture>_laser.png`).
    pub(crate) laser: Vec<String>,
}

/// A light as the render lit the scene (`job.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RenderLight {
    pub(crate) id: String,
    pub(crate) power_w: f64,
}

/// What the render was asked (`job.json`).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RenderSettings {
    /// Cycles samples per canonical pixel.
    pub(crate) samples: u32,
    pub(crate) lights: Vec<RenderLight>,
}

/// A calibration's reprojection residuals of one camera.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CameraRms {
    pub(crate) camera: String,
    pub(crate) rms_px: f64,
    pub(crate) points: usize,
}

/// The target points one camera sees over all its views: visible by every ground-truth test, and
/// so what a detector is expected to find (the detection summary's own `visible` counts every
/// point that projects, on the frame or not).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CameraInView {
    pub(crate) camera: String,
    pub(crate) points: usize,
}

/// A dataset folder, read.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DatasetIndex {
    pub(crate) output: PathBuf,
    /// When the ground truth (`gt.json`) was written, ms since the Unix epoch.
    pub(crate) written_ms: Option<f64>,
    /// Cameras, target points, captures, views and visible points of the ground truth.
    pub(crate) cameras: Vec<String>,
    pub(crate) target: String,
    pub(crate) points: usize,
    pub(crate) views: usize,
    pub(crate) visible: usize,
    /// Per camera, the points in view of all its views.
    pub(crate) in_view: Vec<CameraInView>,
    pub(crate) captures: Vec<CaptureEntry>,
    pub(crate) images: Vec<CameraImages>,
    /// The detector that ran, as `features.json` names it, and what it found per camera.
    pub(crate) detector: Option<String>,
    pub(crate) detection: Vec<CameraSummary>,
    /// How the laser stripes were extracted, when they were.
    pub(crate) stripe_method: Option<String>,
    /// What a photometric render exposed with.
    pub(crate) photometric: Option<PhotometricReport>,
    pub(crate) render: Option<RenderSettings>,
    /// A calibration kept with the dataset (`calibration.json`), its first trial.
    pub(crate) calibration: Vec<CameraRms>,
    /// Files that are there but do not read: shown, not fatal.
    pub(crate) problems: Vec<String>,
}

/// One camera at one capture.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ViewMarks {
    pub(crate) camera: String,
    /// The target points the camera sees (visible by every ground-truth test), by point index.
    pub(crate) truth: Vec<Feature>,
    /// Those a mesh of the scene hides (not expected of the detector).
    pub(crate) blocked: usize,
    /// What the detector found, by point index.
    pub(crate) detected: Vec<Feature>,
    pub(crate) status: Option<ViewStatus>,
    pub(crate) reason: Option<String>,
    pub(crate) check: Option<Check>,
    /// The analytic stripe pixels the camera sees of its lasers.
    pub(crate) stripe_truth: Vec<[f64; 2]>,
    /// The extracted stripe's centre line.
    pub(crate) stripe: Vec<[f64; 2]>,
    pub(crate) stripe_check: Option<StripeCheck>,
}

/// One capture, every camera.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct CaptureMarks {
    pub(crate) capture: String,
    pub(crate) views: Vec<ViewMarks>,
}

/// The parsed documents of one dataset, with the times their files were written.
struct Parsed {
    dir: PathBuf,
    stamps: [Option<SystemTime>; 3],
    gt: Gt,
    features: Option<Features>,
    laser: Option<LaserFeatures>,
}

/// The dataset read last.
#[derive(Clone, Default)]
pub(crate) struct DatasetCache(Arc<Mutex<Option<Arc<Parsed>>>>);

const GT: &str = "gt.json";
const FEATURES: &str = "features.json";
const JOB: &str = "job.json";
const CALIBRATION: &str = "calibration.json";

fn stamp(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn stamps(dir: &Path) -> [Option<SystemTime>; 3] {
    [GT, FEATURES, LASER_FEATURES].map(|f| stamp(&dir.join(f)))
}

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// `path` parsed if it exists; a file that does not read is a problem, not an error.
fn optional<T: for<'de> Deserialize<'de>>(path: &Path, problems: &mut Vec<String>) -> Option<T> {
    if !path.is_file() {
        return None;
    }
    read(path).map_err(|e| problems.push(format!("{e:#}"))).ok()
}

impl DatasetCache {
    /// The documents of `dir`, read again when a file changed; the problems of the optional ones.
    fn get(&self, dir: &Path, problems: &mut Vec<String>) -> Result<Arc<Parsed>> {
        let now = stamps(dir);
        let mut slot = self.0.lock().expect("dataset cache lock");
        if let Some(p) = slot.as_ref().filter(|p| p.dir == dir && p.stamps == now) {
            return Ok(p.clone());
        }
        let gt_path = dir.join(GT);
        if !gt_path.is_file() {
            bail!(
                "{}: no ground truth (gt.json): not a dataset",
                dir.display()
            );
        }
        let parsed = Arc::new(Parsed {
            dir: dir.to_owned(),
            stamps: now,
            gt: read(&gt_path)?,
            features: optional(&dir.join(FEATURES), problems),
            laser: optional(&dir.join(LASER_FEATURES), problems),
        });
        *slot = Some(parsed.clone());
        Ok(parsed)
    }
}

/// The images under `dir/images/<camera>/`, by capture.
fn images(dir: &Path, cameras: &[String]) -> Vec<CameraImages> {
    cameras
        .iter()
        .map(|camera| {
            let mut out = CameraImages {
                camera: camera.clone(),
                ..CameraImages::default()
            };
            let Ok(entries) = std::fs::read_dir(dir.join("images").join(camera)) else {
                return out;
            };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let Some(stem) = name.strip_suffix(".png") else {
                    continue;
                };
                match stem.strip_suffix("_laser") {
                    Some(capture) => out.laser.push(capture.to_owned()),
                    None => out.target.push(stem.to_owned()),
                }
            }
            out.target.sort();
            out.laser.sort();
            out
        })
        .collect()
}

/// `job.json`'s render settings and lights.
fn render_settings(path: &Path, problems: &mut Vec<String>) -> Option<RenderSettings> {
    #[derive(Deserialize)]
    struct Render {
        samples: u32,
    }
    #[derive(Deserialize)]
    struct Job {
        render: Render,
        #[serde(default)]
        lights: Vec<RenderLight>,
    }
    let job: Job = optional(path, problems)?;
    Some(RenderSettings {
        samples: job.render.samples,
        lights: job.lights,
    })
}

/// The per-camera RMS of the residuals of `calibration.json`'s first report.
fn calibration_rms(path: &Path, problems: &mut Vec<String>) -> Vec<CameraRms> {
    #[derive(Deserialize)]
    struct Residual {
        camera: String,
        observed_px: [f64; 2],
        projected_px: [f64; 2],
    }
    #[derive(Deserialize)]
    struct Residuals {
        #[serde(default)]
        features: Vec<Residual>,
    }
    #[derive(Deserialize)]
    struct Report {
        cameras: Vec<String>,
        residuals: Residuals,
    }
    #[derive(Deserialize)]
    struct Run {
        reports: Vec<Report>,
    }
    let Some(run) = optional::<Run>(path, problems) else {
        return vec![];
    };
    let Some(report) = run.reports.into_iter().next() else {
        return vec![];
    };
    let mut sums: BTreeMap<&str, (f64, usize)> = BTreeMap::new();
    for r in &report.residuals.features {
        let (dx, dy) = (
            r.observed_px[0] - r.projected_px[0],
            r.observed_px[1] - r.projected_px[1],
        );
        let s = sums.entry(r.camera.as_str()).or_default();
        s.0 += dx * dx + dy * dy;
        s.1 += 1;
    }
    report
        .cameras
        .iter()
        .filter_map(|c| {
            let (sum, n) = *sums.get(c.as_str())?;
            Some(CameraRms {
                camera: c.clone(),
                rms_px: (sum / n as f64).sqrt(),
                points: n,
            })
        })
        .collect()
}

/// Read the dataset in `dir` (`gt.json` required; the rest as it is there).
///
/// # Errors
///
/// If `dir` has no `gt.json`, or it does not read.
pub(crate) fn index(cache: &DatasetCache, dir: &Path) -> Result<DatasetIndex> {
    let mut problems = Vec::new();
    let parsed = cache.get(dir, &mut problems)?;
    let gt = &parsed.gt;
    let cameras: Vec<String> = if gt.cameras.is_empty() {
        gt.captures
            .first()
            .map(|c| c.views.iter().map(|v| v.camera.clone()).collect())
            .unwrap_or_default()
    } else {
        gt.cameras.iter().map(|c| c.id.clone()).collect()
    };
    let views = gt.captures.iter().map(|c| c.views.len()).sum();
    let visible = gt
        .captures
        .iter()
        .flat_map(|c| &c.views)
        .map(|v| v.points.iter().filter(|p| p.visible()).count())
        .sum();
    let in_view = cameras
        .iter()
        .map(|camera| CameraInView {
            camera: camera.clone(),
            points: gt
                .captures
                .iter()
                .flat_map(|c| &c.views)
                .filter(|v| &v.camera == camera)
                .map(|v| v.points.iter().filter(|p| p.visible()).count())
                .sum(),
        })
        .collect();
    let photometric = optional(&dir.join(photometric::REPORT), &mut problems);
    let render = render_settings(&dir.join(JOB), &mut problems);
    // A calibration of an earlier ground truth is not this dataset's.
    let calibration_path = dir.join(CALIBRATION);
    let calibration = if stamp(&calibration_path) < parsed.stamps[0] {
        if calibration_path.is_file() {
            problems.push(format!(
                "{}: older than the ground truth, not shown",
                calibration_path.display()
            ));
        }
        vec![]
    } else {
        calibration_rms(&calibration_path, &mut problems)
    };
    let written_ms = parsed.stamps[0]
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64() * 1e3);
    Ok(DatasetIndex {
        output: dir.to_owned(),
        written_ms,
        images: images(dir, &cameras),
        cameras,
        target: gt.target.id.clone(),
        points: gt.target.points.len(),
        views,
        visible,
        in_view,
        captures: gt
            .captures
            .iter()
            .map(|c| CaptureEntry {
                id: c.id.clone(),
                sample: c.sample,
                t: c.t,
                world_se3_target: c.world_se3_target,
            })
            .collect(),
        detector: parsed.features.as_ref().map(|f| f.detector.clone()),
        detection: parsed
            .features
            .as_ref()
            .map(Features::summary)
            .unwrap_or_default(),
        stripe_method: parsed.laser.as_ref().map(|l| l.method.clone()),
        photometric,
        render,
        calibration,
        problems,
    })
}

/// What every camera of capture `id` of the dataset in `dir` shows: the truth it sees, the
/// detector's points, and the laser stripe, analytic and extracted.
///
/// # Errors
///
/// If the dataset does not read, or has no capture `id`.
pub(crate) fn capture(cache: &DatasetCache, dir: &Path, id: &str) -> Result<CaptureMarks> {
    let parsed = cache.get(dir, &mut Vec::new())?;
    let Some(gt) = parsed.gt.captures.iter().find(|c| c.id == id) else {
        bail!("{}: no capture `{id}`", dir.display());
    };
    let found = parsed
        .features
        .as_ref()
        .and_then(|f| f.captures.iter().find(|c| c.id == id));
    let stripes = parsed
        .laser
        .as_ref()
        .and_then(|l| l.captures.iter().find(|c| c.id == id));
    let views = gt
        .views
        .iter()
        .map(|v| {
            let mut marks = ViewMarks {
                camera: v.camera.clone(),
                ..ViewMarks::default()
            };
            for p in &v.points {
                match (p.pixel, p.occluded) {
                    (Some(pixel), None) => marks.truth.push(Feature {
                        point: p.point,
                        pixel,
                    }),
                    (_, Some(etendue_synth::gt::Occlusion::Blocked)) => marks.blocked += 1,
                    _ => {}
                }
            }
            marks.stripe_truth = v
                .laser_points
                .iter()
                .flat_map(|s| &s.points)
                .filter(|p| p.visible())
                .filter_map(|p| p.pixel)
                .collect();
            if let Some(f) = found.and_then(|c| c.views.iter().find(|f| f.camera == v.camera)) {
                marks.detected = f.points.clone();
                marks.status = Some(f.status);
                marks.reason = f.reason.clone();
                marks.check = Some(f.check.clone());
            }
            if let Some(s) = stripes.and_then(|c| c.views.iter().find(|s| s.camera == v.camera)) {
                marks.stripe = s.pixels.clone();
                marks.stripe_check = Some(s.check.clone());
            }
            marks
        })
        .collect();
    Ok(CaptureMarks {
        capture: id.to_owned(),
        views,
    })
}

/// Read the dataset in `dir` (readable) for the camera wall ([`index`]).
#[tauri::command]
pub(crate) async fn dataset_index(
    dir: PathBuf,
    access: State<'_, Access>,
    cache: State<'_, DatasetCache>,
) -> Result<DatasetIndex, String> {
    let dir = access.readable(&dir)?;
    let cache = cache.inner().clone();
    tauri::async_runtime::spawn_blocking(move || index(&cache, &dir).map_err(|e| format!("{e:#}")))
        .await
        .map_err(|e| format!("reading the dataset panicked: {e}"))?
}

/// Capture `capture` of the dataset in `dir` (readable), every camera ([`capture`]).
#[tauri::command]
pub(crate) async fn dataset_capture(
    dir: PathBuf,
    capture: String,
    access: State<'_, Access>,
    cache: State<'_, DatasetCache>,
) -> Result<CaptureMarks, String> {
    let dir = access.readable(&dir)?;
    let cache = cache.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        self::capture(&cache, &dir, &capture).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| format!("reading the capture panicked: {e}"))?
}

#[cfg(test)]
#[path = "datasets_tests.rs"]
mod tests;
