//! The twin of a real run set against the real run, as one document (P20e): what `etendue real
//! twin` writes as [`TWIN_REPORT`] beside the twin's run, and what the studio's Real workspace
//! shows. Both make it with [`twin_report`], so they show the same numbers bit for bit.
//!
//! It holds the real estimate with calibration-rs's σ, the noise the twin was observed with (the
//! level the real residuals imply), each camera's residuals real against twin ([`Versus`]), each
//! parameter's real σ against the twin's σ and scatter, both verdicts, residual maps and each
//! view's residuals.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::ObservationNoise;
use serde::Serialize;
use vision_calibration_pipeline::analysis::QualityReport;

use super::versus::{GRID, cell};
use super::{RejectedView, Twin, Versus, twin, versus};
use crate::calibrate::{self, FeatureResidual, Report, Run, RunOptions, Workflow};
use crate::progress::Control;

/// The report's file in the twin's run folder.
pub const TWIN_REPORT: &str = "twin_report.json";

/// The version of [`TwinReport`] this etendue writes.
pub const TWIN_REPORT_VERSION: u32 = 1;

/// A real run against its twin.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct TwinReport {
    pub version: u32,
    /// The dataset: its id, or its manifest's path.
    pub dataset: String,
    /// The manifest's topology (calibration-rs's `snake_case` name).
    pub topology: String,
    pub workflow: Workflow,
    /// The cameras, by id.
    pub cameras: Vec<String>,
    /// Views that entered the real calibration, and the views the manifest's images formed.
    pub usable_views: usize,
    pub total_views: usize,
    /// The detections the dataset runner left out.
    pub rejected: Vec<RejectedView>,
    /// The real calibration.
    pub real: Calibration,
    /// The twin's first trial.
    pub twin: Calibration,
    /// The noise the twin's observations got (the level the real run implies), with the first
    /// trial's seed.
    pub noise: ObservationNoise,
    /// calibration-rs's view scatter of the real run: how many times its parameters vary across
    /// views more than its residual noise predicts (its σ is scaled by it); `None` when they agree.
    pub view_scatter: Option<f64>,
    /// The twin's trials.
    pub trials: usize,
    /// The real estimate, parameter by parameter.
    pub estimate: Vec<Estimated>,
    /// Each camera's residuals and each parameter the twin's trials move, real against twin.
    pub versus: Versus,
    /// Each camera's mean residual over the image, real and twin.
    pub maps: Vec<ResidualMap>,
    /// Each view's residuals, real and twin.
    pub views: Vec<ViewVersus>,
}

/// One calibration's residuals and verdict.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct Calibration {
    /// Points with a residual.
    pub points: usize,
    /// calibration-rs's mean Euclidean error (px).
    pub mean_px: f64,
    /// Root mean square per image axis (px).
    pub rms_axis_px: f64,
    /// Largest Euclidean error (px).
    pub max_px: f64,
    /// The reprojection noise σ calibration-rs infers from the residuals (px).
    pub noise_px: Option<f64>,
    /// calibration-rs's quality verdict.
    pub quality: Option<QualityReport>,
}

/// One parameter of the real estimate, labelled as [`calibrate::ParamStats`] labels it.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct Estimated {
    pub label: String,
    /// `px`, `deg`, `mm`, or empty.
    pub unit: String,
    /// The value; `None` for a hand-eye component, which is measured as an offset in
    /// calibration-rs's tangent and has no value of its own.
    pub value: Option<f64>,
    /// calibration-rs's σ; `None` for a parameter it held fixed.
    pub sigma: Option<f64>,
}

/// One camera's mean residual (projected − observed) over a grid on its image.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct ResidualMap {
    pub camera: String,
    /// The image's width and height (px).
    pub size: [u32; 2],
    /// Bins across and down the image (the grid the whiteness across the image is scored on).
    pub grid: [usize; 2],
    /// The real run's bins, row-major from the top left.
    pub real: Vec<MapBin>,
    /// The twin's first trial's bins.
    pub twin: Vec<MapBin>,
}

/// The residuals in one bin of a [`ResidualMap`].
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct MapBin {
    pub points: usize,
    /// The mean residual (px); zero in a bin without points.
    pub du_px: f64,
    pub dv_px: f64,
}

/// One view's residuals in one camera, real and twin.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct ViewVersus {
    /// calibration-rs's view index (the usable views in pairing order); the twin's views are the
    /// same, in the same order.
    pub view: usize,
    pub camera: String,
    pub real: Option<ViewStat>,
    pub twin: Option<ViewStat>,
}

/// The residuals of one view in one camera.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct ViewStat {
    pub points: usize,
    /// Mean Euclidean error (px).
    pub mean_px: f64,
    /// Root mean square per image axis (px).
    pub rms_axis_px: f64,
    /// Largest Euclidean error (px).
    pub max_px: f64,
}

impl TwinReport {
    /// The report of `twin`, calibrated over trials `doc` with `options`.
    #[must_use]
    pub fn new(twin: &Twin, options: &RunOptions, doc: &Run) -> Self {
        let real = &twin.real;
        let summary = real.real.as_ref();
        let first = doc.reports.first();
        let gt = &twin.gt;
        let estimate = calibrate::values(gt, real)
            .into_iter()
            .map(|(label, unit, value, sigma)| Estimated {
                value: (!label.starts_with("hand-eye ")).then_some(value),
                label,
                unit: unit.to_owned(),
                sigma,
            })
            .collect();
        let twin_features = first.map_or(&[][..], |r| &r.residuals.features[..]);
        Self {
            version: TWIN_REPORT_VERSION,
            dataset: twin.source.name(),
            topology: summary.map(|s| s.topology.clone()).unwrap_or_default(),
            workflow: real.workflow,
            cameras: gt.cameras.iter().map(|c| c.id.clone()).collect(),
            usable_views: summary.map_or(real.views, |s| s.usable_views),
            total_views: summary.map_or(real.views, |s| s.total_views),
            rejected: summary.map(|s| s.rejected.clone()).unwrap_or_default(),
            real: calibration(real),
            twin: first.map(calibration).unwrap_or_else(|| calibration(real)),
            noise: options.noise,
            view_scatter: twin.view_scatter,
            trials: doc.reports.len(),
            estimate,
            versus: versus(real, gt, doc),
            maps: maps(gt, &real.residuals.features, twin_features),
            views: views(gt, &real.residuals.features, twin_features),
        }
    }
}

/// Twin the real run kept in `run`, calibrate the twin over `trials` trials (seeds `seed, seed +
/// 1, …`) at the noise the real run implies, keep the twin's run in `output`
/// ([`calibrate::write_twin_run`]) with its [`TwinReport`] as [`TWIN_REPORT`], and return them.
/// Each trial is a step reported to `ctl`, which can cancel the run.
///
/// # Errors
///
/// As [`twin`] and [`calibrate::run_trials`]; a file that cannot be written.
pub fn twin_report(
    run: &Path,
    trials: u32,
    seed: u64,
    output: &Path,
    ctl: &Control,
) -> Result<(Twin, Run, TwinReport)> {
    let twin = twin(run)?;
    let options = RunOptions {
        noise: ObservationNoise {
            seed,
            ..twin.noise
        },
        trials: trials.max(1),
        ..RunOptions::default()
    };
    let doc = calibrate::run_trials(&twin.gt, None, &options, ctl)?;
    calibrate::write_twin_run(output, run, &twin, &options, &doc)?;
    let report = TwinReport::new(&twin, &options, &doc);
    let path = output.join(TWIN_REPORT);
    std::fs::write(&path, serde_json::to_string_pretty(&report)? + "\n")
        .with_context(|| format!("writing {}", path.display()))?;
    Ok((twin, doc, report))
}

fn calibration(r: &Report) -> Calibration {
    Calibration {
        points: r.residuals.count,
        mean_px: r.residuals.mean_px,
        rms_axis_px: r.residuals.rms_axis_px,
        max_px: r.residuals.max_px,
        noise_px: r.uncertainty.as_ref().and_then(|u| u.noise_px),
        quality: r.quality.clone(),
    }
}

/// `projected − observed`.
fn delta(f: &FeatureResidual) -> [f64; 2] {
    [
        f.projected_px[0] - f.observed_px[0],
        f.projected_px[1] - f.observed_px[1],
    ]
}

fn maps(gt: &GroundTruth, real: &[FeatureResidual], twin: &[FeatureResidual]) -> Vec<ResidualMap> {
    gt.cameras
        .iter()
        .map(|c| {
            let size = c.resolution.map(f64::from);
            let bins = |features: &[FeatureResidual]| {
                let mut sums = vec![(0usize, 0.0, 0.0); GRID[0] * GRID[1]];
                for f in features.iter().filter(|f| f.camera == c.id) {
                    let [du, dv] = delta(f);
                    let s = &mut sums[cell(f.observed_px, size, GRID)];
                    *s = (s.0 + 1, s.1 + du, s.2 + dv);
                }
                sums.into_iter()
                    .map(|(n, u, v)| {
                        let k = n.max(1) as f64;
                        MapBin {
                            points: n,
                            du_px: u / k,
                            dv_px: v / k,
                        }
                    })
                    .collect()
            };
            ResidualMap {
                camera: c.id.clone(),
                size: c.resolution,
                grid: GRID,
                real: bins(real),
                twin: bins(twin),
            }
        })
        .collect()
}

/// Each (view, camera)'s residuals. The real run's features name their view by calibration-rs's
/// index, the twin's by its capture's id: its captures are the real views, in order.
fn views(gt: &GroundTruth, real: &[FeatureResidual], twin: &[FeatureResidual]) -> Vec<ViewVersus> {
    let captures: BTreeMap<&str, usize> = gt
        .captures
        .iter()
        .enumerate()
        .map(|(k, c)| (c.id.as_str(), k))
        .collect();
    let group = |features: &[FeatureResidual], index: &dyn Fn(&str) -> Option<usize>| {
        // (view, camera) → (points, Σ error, Σ du² + dv², max error)
        let mut groups: BTreeMap<(usize, String), (usize, f64, f64, f64)> = BTreeMap::new();
        for f in features {
            let Some(view) = index(&f.capture) else {
                continue;
            };
            let [du, dv] = delta(f);
            let sq = du * du + dv * dv;
            let e = sq.sqrt();
            let g = groups.entry((view, f.camera.clone())).or_default();
            *g = (g.0 + 1, g.1 + e, g.2 + sq, g.3.max(e));
        }
        groups
            .into_iter()
            .map(|(key, (n, sum, sq, max))| {
                let k = n as f64;
                let stat = ViewStat {
                    points: n,
                    mean_px: sum / k,
                    rms_axis_px: (sq / (2.0 * k)).sqrt(),
                    max_px: max,
                };
                (key, stat)
            })
            .collect::<BTreeMap<_, _>>()
    };
    let mut real = group(real, &|c| c.parse().ok());
    let mut twin = group(twin, &|c| captures.get(c).copied());
    let keys: std::collections::BTreeSet<(usize, String)> =
        real.keys().chain(twin.keys()).cloned().collect();
    // In view order, then the cameras in the ground truth's order.
    let order = |camera: &str| gt.cameras.iter().position(|c| c.id == camera);
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_by_key(|(view, camera)| (*view, order(camera)));
    keys.into_iter()
        .map(|key| ViewVersus {
            real: real.remove(&key),
            twin: twin.remove(&key),
            view: key.0,
            camera: key.1,
        })
        .collect()
}
