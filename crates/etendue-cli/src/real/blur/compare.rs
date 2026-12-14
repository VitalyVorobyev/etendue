//! A replay's blur and detections against the real run's (gate G25.5): the measured σ per camera
//! and per feature, the detections per camera and per view, the plane of best focus each run's
//! blur puts, the detector ratio each needs, and the noise law of each.
//!
//! Features are matched by view, camera and board point. A replay's view is the real view whose
//! robot pose it was rendered at (recorded or corrected). The detection maps (a board point
//! detected or not) are compared over the board points the real calibration projects inside each
//! image: per view (Pearson's r of the two maps of one image) and pooled over the views. The
//! replay's side is read against its own truth ([`replay_features`]), so a replay whose
//! calibration failed compares too.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use anyhow::{Context, Result, ensure};
use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};

use super::features::{Feature, RunFeatures, run_features};
use super::model::StatedOptics;
use super::report::{CameraBlurFit, render_ratio};
use super::stats::median;
use super::truth::replay_features;
use super::{BlurOptions, angle_deg, fit_camera};
use crate::load::read_json;
use crate::real::replay::{REPLAY_REPORT, ReplayReport};

/// A replay's blur against the real run's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BlurComparison {
    /// The f-number both runs' ratios are fitted at (the cell's).
    pub f_number: f64,
    /// Replay views matched to a real view by their robot pose.
    pub views_matched: usize,
    pub cameras: Vec<CameraComparison>,
}

/// One camera's comparison: each pair is `[real, replay]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CameraComparison {
    pub camera: String,
    /// The median measured σ (px).
    pub sigma_median_px: [f64; 2],
    /// The replay's median over the real one's, minus one.
    pub sigma_median_change: f64,
    /// Features found with a blur in both, matched by view and board point.
    pub matched: usize,
    /// Over the matched features: the RMS and the mean of replay σ − real σ (px).
    pub matched_rms_px: f64,
    pub matched_mean_px: f64,
    /// Features detected.
    pub detected: [usize; 2],
    /// The replay's count over the real one's, minus one.
    pub detected_change: f64,
    /// The correlation of the detection maps (a board point detected or not), pooled over the
    /// views: every point the real calibration projects inside the image.
    pub map_correlation: Option<f64>,
    /// The detection maps' correlation per view, its least and its median over the views that
    /// have one: a view where one run detects nothing and the other something counts as 0 (a
    /// view lost), one where either map is otherwise constant (all or nothing in both, or every
    /// point in one) has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_correlation_per_view: Option<[f64; 2]>,
    /// The views [`CameraComparison::map_correlation_per_view`] is taken over.
    #[serde(default)]
    pub map_views: usize,
    /// The correlation of the two runs' detection counts across the views (one count per view
    /// and run), not of their maps.
    pub view_count_correlation: Option<f64>,
    /// Real views with detections where the replay has none.
    pub views_lost: usize,
    /// The angle between the planes of best focus each run's blur puts free of a lens model
    /// (`None` unless both runs determine the camera's defocus).
    pub free_plane_angle_deg: Option<f64>,
    /// The detector ratio each run's fit needs at [`BlurComparison::f_number`] (`None` where the
    /// run does not determine the camera's defocus).
    pub detector_ratio: [Option<f64>; 2],
    /// The ratio the replay's detector has on its renders: its fitted ratio times its rendering
    /// f-number over the cell's.
    pub replay_render_ratio: Option<f64>,
    /// The RMS residual of each (px): the real calibration's reprojection residual, the replay's
    /// detection error against its truth.
    #[serde(default)]
    pub residual_rms_px: [Option<f64>; 2],
    /// The noise law of each, `var = a + b·σ²` per image axis (`[a px², b]`), from those
    /// residuals: a straight line through binned variances. `a` is its intercept, not a variance,
    /// and is negative where the variance grows faster than linearly in σ² (as a replay's
    /// detection error against its truth does: flat at small σ, steeper above).
    pub noise_law: [Option<[f64; 2]>; 2],
}

/// The replay `etendue real replay` wrote to `replay` against the real run in `real_run`: both
/// fitted at `fixed` (the cell's f-number, pitch and wavelength; `options.f_number` replaces the
/// f-number, `options.render_ratio` the replay's ratio, `options.fixed_tilt` holds the tilt), the
/// replay rendered at `render_f_number` per camera.
///
/// # Errors
///
/// A run or replay that does not read or has no blur measurements ([`run_features`],
/// [`replay_features`]), or a replay none of whose views is a view of the run.
pub fn compare_runs(
    real_run: &Path,
    replay: &Path,
    fixed: StatedOptics,
    render_f_number: &BTreeMap<String, f64>,
    options: &BlurOptions,
) -> Result<BlurComparison> {
    let real = run_features(real_run)?;
    let replay = replay_features(replay, real_run)?;
    let view_of = match_views(&real, &replay);
    let views_matched = view_of.iter().flatten().count();
    ensure!(
        views_matched > 0,
        "none of the replay's views is a view of the real run (no robot pose matches): a replay \
         of another run?"
    );
    let fixed = StatedOptics {
        f_number: options.f_number.unwrap_or(fixed.f_number),
        ..fixed
    };
    let ratio = options
        .render_ratio
        .unwrap_or_else(|| render_ratio(&real.target));
    let fits = |found: &RunFeatures| -> Vec<Option<CameraBlurFit>> {
        found
            .cameras
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let features: Vec<&Feature> =
                    found.features.iter().filter(|f| f.camera == i).collect();
                fit_camera(
                    c,
                    features,
                    fixed,
                    options.loss_px,
                    ratio,
                    options.fixed_tilt,
                )
                .ok()
            })
            .collect()
    };
    let (real_fits, replay_fits) = (fits(&real), fits(&replay));
    let cameras = real
        .cameras
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let j = replay.cameras.iter().position(|r| r.id == c.id)?;
            let mut out = camera(&real, &replay, i, j, &view_of);
            // The ratios and planes of a fit whose defocus is not determined mean nothing.
            let (a, b) = (
                real_fits[i].as_ref().filter(|f| f.defocus_identified),
                replay_fits[j].as_ref().filter(|f| f.defocus_identified),
            );
            out.detector_ratio = [
                a.map(|f| f.detector_ratio.value),
                b.map(|f| f.detector_ratio.value),
            ];
            out.replay_render_ratio = b.and_then(|f| {
                let n = render_f_number.get(&c.id)?;
                Some(f.detector_ratio.value * n / fixed.f_number)
            });
            out.free_plane_angle_deg = match (a, b) {
                (Some(a), Some(b)) => match (&a.free_plane, &b.free_plane) {
                    (Some(p), Some(q)) => Some(angle_deg(&p.normal, &q.normal)),
                    _ => None,
                },
                _ => None,
            };
            Some(out)
        })
        .collect();
    Ok(BlurComparison {
        f_number: fixed.f_number,
        views_matched,
        cameras,
    })
}

/// The replay `etendue real replay` wrote to `replay` against the real run in `real_run`
/// ([`compare_runs`] at the optics of the cell its report records, each camera at the f-number it
/// was rendered at, with `options`).
///
/// # Errors
///
/// A replay without its report, or as [`compare_runs`].
pub fn compare_replay(
    real_run: &Path,
    replay: &Path,
    options: &BlurOptions,
) -> Result<BlurComparison> {
    let report: ReplayReport = read_json(&replay.join(REPLAY_REPORT), "replay report")?;
    let pitch = report
        .cell
        .optics
        .pixel_pitch_m
        .or_else(|| {
            report
                .cameras
                .first()
                .map(|c| c.optics.sensor.pixel_pitch_m)
        })
        .context("the replay report states no pixel pitch")?;
    let stated = StatedOptics {
        f_number: report.cell.optics.f_number,
        pixel_pitch_m: pitch,
        wavelength_m: report.cell.wavelength_nm * 1e-9,
    };
    let render_f_number = report
        .cameras
        .iter()
        .filter_map(|c| Some((c.camera.clone(), c.blur.as_ref()?.optics.lens.f_number)))
        .collect();
    compare_runs(real_run, replay, stated, &render_f_number, options)
}

/// For each replay view, the real view rendered at its robot pose.
fn match_views(real: &RunFeatures, replay: &RunFeatures) -> Vec<Option<usize>> {
    let same = |a: &Isometry3<f64>, b: &Isometry3<f64>| {
        (a.translation.vector - b.translation.vector).norm() < 1e-6
            && a.rotation.angle_to(&b.rotation) < 1e-6
    };
    replay
        .recorded_poses
        .iter()
        .map(|p| {
            (0..real.views)
                .find(|&k| same(p, &real.recorded_poses[k]) || same(p, &real.corrected_poses[k]))
        })
        .collect()
}

/// The σ, detection and noise comparison of real camera `i` and replay camera `j`.
fn camera(
    real: &RunFeatures,
    replay: &RunFeatures,
    i: usize,
    j: usize,
    view_of: &[Option<usize>],
) -> CameraComparison {
    let real_f: Vec<&Feature> = real.features.iter().filter(|f| f.camera == i).collect();
    let replay_f: Vec<&Feature> = replay
        .features
        .iter()
        .filter(|f| f.camera == j && view_of[f.view].is_some())
        .collect();
    let sigma = |f: &[&Feature]| median(f.iter().map(|f| f.sigma_px()).collect());
    let sigma_median_px = [sigma(&real_f), sigma(&replay_f)];

    let by_point: HashMap<(usize, usize), f64> = real_f
        .iter()
        .map(|f| ((f.view, f.point), f.sigma_px()))
        .collect();
    let diffs: Vec<f64> = replay_f
        .iter()
        .filter_map(|f| {
            let real = by_point.get(&(view_of[f.view]?, f.point))?;
            Some(f.sigma_px() - real)
        })
        .collect();
    let n = diffs.len().max(1) as f64;

    // The detection maps, over the real views.
    let mut replay_view = vec![None; real.views];
    for (kr, k) in view_of.iter().enumerate() {
        if let Some(k) = k {
            replay_view[*k] = Some(kr);
        }
    }
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let (mut counts_real, mut counts_replay) = (Vec::new(), Vec::new());
    let mut per_view = Vec::new();
    let mut views_lost = 0;
    for (k, kr) in replay_view.iter().enumerate() {
        let found_real = &real.detected[i][k];
        let found_replay: &[usize] = kr.map_or(&[], |kr| &replay.detected[j][kr]);
        let (mut xv, mut yv) = (Vec::new(), Vec::new());
        for p in &real.expected[i][k] {
            xv.push(f64::from(u8::from(found_real.contains(p))));
            yv.push(f64::from(u8::from(found_replay.contains(p))));
        }
        let some = |v: &[f64]| v.iter().any(|&b| b > 0.0);
        match correlation(&xv, &yv) {
            Some(r) => per_view.push(r),
            None if some(&xv) != some(&yv) => per_view.push(0.0),
            None => {}
        }
        x.extend(xv);
        y.extend(yv);
        counts_real.push(found_real.len() as f64);
        counts_replay.push(found_replay.len() as f64);
        views_lost += usize::from(!found_real.is_empty() && found_replay.is_empty());
    }
    let detected = [
        counts_real.iter().sum::<f64>() as usize,
        counts_replay.iter().sum::<f64>() as usize,
    ];
    CameraComparison {
        camera: real.cameras[i].id.clone(),
        sigma_median_px,
        sigma_median_change: sigma_median_px[1] / sigma_median_px[0] - 1.0,
        matched: diffs.len(),
        matched_rms_px: (diffs.iter().map(|d| d * d).sum::<f64>() / n).sqrt(),
        matched_mean_px: diffs.iter().sum::<f64>() / n,
        detected,
        detected_change: detected[1] as f64 / detected[0].max(1) as f64 - 1.0,
        map_correlation: correlation(&x, &y),
        map_correlation_per_view: (!per_view.is_empty()).then(|| {
            [
                per_view.iter().copied().fold(f64::INFINITY, f64::min),
                median(per_view.clone()),
            ]
        }),
        map_views: per_view.len(),
        view_count_correlation: correlation(&counts_real, &counts_replay),
        views_lost,
        free_plane_angle_deg: None,
        detector_ratio: [None; 2],
        replay_render_ratio: None,
        residual_rms_px: [rms(&real_f), rms(&replay_f)],
        noise_law: [noise_law(&real_f), noise_law(&replay_f)],
    }
}

/// The RMS of the features' residuals, if they have any.
fn rms(features: &[&Feature]) -> Option<f64> {
    let r: Vec<f64> = features.iter().filter_map(|f| f.residual_px2).collect();
    (!r.is_empty()).then(|| (r.iter().sum::<f64>() / r.len() as f64).sqrt())
}

/// Pearson's correlation; `None` if either side is constant.
fn correlation(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len() as f64;
    if x.len() < 2 {
        return None;
    }
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (a, b) in x.iter().zip(y) {
        sxy += (a - mx) * (b - my);
        sxx += (a - mx) * (a - mx);
        syy += (b - my) * (b - my);
    }
    (sxx > 0.0 && syy > 0.0).then(|| sxy / (sxx * syy).sqrt())
}

/// The noise law `var = a + b·σ²` per axis from the features' residuals: ten bins of σ², the
/// variance of each from its median `|r|²` (`|r|²/2` is χ² with two degrees of freedom times the
/// variance, its median `2 ln 2 · var`), and a line through them by least squares.
fn noise_law(features: &[&Feature]) -> Option<[f64; 2]> {
    let mut pairs: Vec<(f64, f64)> = features
        .iter()
        .filter_map(|f| Some((f.sigma_px().powi(2), f.residual_px2?)))
        .collect();
    if pairs.len() < 100 {
        return None;
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bins = 10;
    let per = pairs.len() / bins;
    let points: Vec<(f64, f64)> = (0..bins)
        .map(|b| {
            let bin = &pairs[b * per..if b + 1 == bins {
                pairs.len()
            } else {
                (b + 1) * per
            }];
            let s2 = bin.iter().map(|p| p.0).sum::<f64>() / bin.len() as f64;
            let var = median(bin.iter().map(|p| p.1).collect()) / (2.0 * std::f64::consts::LN_2);
            (s2, var)
        })
        .collect();
    let n = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / n,
        points.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    (sxx > 0.0).then(|| {
        let b = sxy / sxx;
        [my - b * mx, b]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_is_pearsons_and_none_when_constant() {
        assert!((correlation(&[1.0, 2.0, 3.0], &[2.0, 4.0, 6.0]).unwrap() - 1.0).abs() < 1e-15);
        assert!((correlation(&[1.0, 2.0, 3.0], &[3.0, 2.0, 1.0]).unwrap() + 1.0).abs() < 1e-15);
        assert_eq!(correlation(&[1.0, 1.0], &[1.0, 2.0]), None);
    }
}
