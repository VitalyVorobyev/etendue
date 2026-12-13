//! `etendue real blur` (P25b): a real camera's blur, fitted from its calibration run.
//!
//! A run detected with blur measurement on holds, per feature, the PSF covariance calibration-rs's
//! detector read (`PointBlur`, the pixel included). With the run's calibration each feature's
//! point is known in its camera's frame ([`features`]), so the blur a replay would render there
//! can be predicted ([`model`]: the replay's own blur, `etendue-optics` through
//! `etendue-synth`'s `BlurCamera`) and fitted per camera ([`fit`]): the pupil magnification and
//! the focus distance (which place the plane of best focus), the detector ratio at the stated
//! f-number (only `ratio · aperture` is identifiable), and the floor. The report
//! ([`report::BlurReport`]) gives each fit with its residuals, its standard errors and its halves,
//! the ratio band by band over σ ([`stats`]), and the plane of best focus the measurements put
//! free of the lens model ([`plane`]). The cell it writes carries the fit as the cell's blur, each
//! camera rendered at the f-number that gives the fitted `ratio · aperture` under the replay's own
//! detector ratio ([`report::render_ratio`]).

mod compare;
mod features;
mod fit;
mod model;
#[cfg(test)]
mod pattern;
mod plane;
mod report;
mod stats;
mod truth;

pub use compare::{BlurComparison, CameraComparison, compare_replay, compare_runs};
pub use features::{Corrections, Feature, GeometryCheck, RunFeatures, run_features};
pub use plane::{FreePlane, angle_deg, fit_plane, fit_quality};
pub use report::{
    BLUR_REPORT, BLUR_REPORT_VERSION, BlurReport, CameraBlurFit, FocusPlaneFit, RenderBlur,
    cell_blur, render_ratio,
};
pub use stats::{Estimate, SigmaBand, median, quantile, robust_sigma};
pub use truth::replay_features;

use std::path::Path;

use anyhow::{Context, Result, ensure};
use etendue_synth::photometry::DEFAULT_BLUR_MARGIN_PX;
use etendue_synth::twin::TwinCamera;

use super::replay::{CELL_VERSION, CellSurface, PhotometricCell, read_cell};
use crate::render::photometric::SensorSource;
use fit::{Data, Params};
pub use model::StatedOptics;

/// The variance the defocus fit must explain for its optics to be taken, its parameters also
/// determined (else the camera is in focus over the run, and its blur is the floor alone).
pub const MIN_EXPLAINED: f64 = 0.3;

/// How [`blur`] fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurOptions {
    /// The f-number the defocus is computed at (the cell's `optics.f_number` by default).
    pub f_number: Option<f64>,
    /// The replay's own detector ratio on its discs (by default the board kind's, gate G25.3).
    pub render_ratio: Option<f64>,
    /// The soft-L1 scale (px).
    pub loss_px: f64,
    /// Keep the physical tilt where the calibrated tilt puts it; by default its azimuth about the
    /// axis is fitted too (one more parameter per camera), which turns the plane of best focus.
    pub fixed_tilt: bool,
}

impl Default for BlurOptions {
    fn default() -> Self {
        Self {
            f_number: None,
            render_ratio: None,
            loss_px: 0.2,
            fixed_tilt: false,
        }
    }
}

/// Fit the blur of the real run kept in `run` with the optics of the cell at `cell_path` (its
/// pixel pitch, f-number and wavelength): the report, and the cell with the fitted blur (its
/// sensor and surface inline, so it reads from anywhere).
///
/// # Errors
///
/// A run or cell that does not read, a run without blur measurements ([`run_features`]), or a
/// camera whose fit finds no optics.
pub fn blur(
    run: &Path,
    cell_path: &Path,
    options: &BlurOptions,
) -> Result<(BlurReport, PhotometricCell)> {
    let read = read_cell(cell_path)?;
    let mut cell = read.cell;
    let pitch = cell
        .optics
        .pixel_pitch_m
        .unwrap_or(read.sensor.pixel_pitch_m);
    let f_number = options.f_number.unwrap_or(cell.optics.f_number);
    ensure!(
        f_number.is_finite() && f_number > 0.0,
        "the f-number must be > 0"
    );
    let found = run_features(run)?;
    let ratio = options
        .render_ratio
        .unwrap_or_else(|| render_ratio(&found.target));
    let fixed = StatedOptics {
        f_number,
        pixel_pitch_m: pitch,
        wavelength_m: cell.wavelength_nm * 1e-9,
    };
    let cameras = fit_cameras(&found, fixed, ratio, options)?;
    let mut notes = vec![format!(
        "the ratio is fitted at f/{f_number}: only ratio · aperture is identifiable, so a stated \
         f-number other than the lens's scales the ratio, not the blur"
    )];
    if found.corrections.is_some() {
        notes.push(
            "the views are posed by the calibration's corrected robot poses (calibration-rs \
             refined them); `geometry` compares them with the recorded ones"
                .to_owned(),
        );
    }
    let given = cell.blur.as_ref();
    let blur = cell_blur(
        &cameras,
        ratio,
        given.map_or(super::replay::DEFAULT_BLUR_SUPERSAMPLE, |b| b.supersample),
        given.map_or(DEFAULT_BLUR_MARGIN_PX, |b| b.margin_px),
    );
    cell.version = cell.version.max(CELL_VERSION);
    cell.blur = Some(blur);
    cell.sensor = SensorSource::Part(read.sensor);
    cell.surface = CellSurface::Surface(read.surface);
    let report = BlurReport {
        version: BLUR_REPORT_VERSION,
        dataset: found.dataset.clone(),
        views: found.views,
        f_number,
        pixel_pitch_m: pitch,
        wavelength_nm: cell.wavelength_nm,
        loss_px: options.loss_px,
        render_ratio: ratio,
        without_blur: found.without_blur,
        corrections: found.corrections.clone(),
        geometry: found.geometry.clone(),
        cameras,
        notes,
    };
    Ok((report, cell))
}

/// Every camera's fit of `found` (module docs).
///
/// # Errors
///
/// A camera with too few features, or whose fit finds no optics.
fn fit_cameras(
    found: &RunFeatures,
    fixed: StatedOptics,
    ratio: f64,
    options: &BlurOptions,
) -> Result<Vec<CameraBlurFit>> {
    found
        .cameras
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let features: Vec<&Feature> = found.features.iter().filter(|f| f.camera == i).collect();
            fit_camera(
                c,
                features,
                fixed,
                options.loss_px,
                ratio,
                options.fixed_tilt,
            )
            .with_context(|| format!("camera `{}`", c.id))
        })
        .collect()
}

fn estimate(value: f64, sigma: Option<f64>) -> Estimate {
    Estimate { value, sigma }
}

/// One camera's fit (module docs).
fn fit_camera(
    camera: &TwinCamera,
    features: Vec<&Feature>,
    fixed: StatedOptics,
    loss_px: f64,
    ratio: f64,
    fixed_tilt: bool,
) -> Result<CameraBlurFit> {
    ensure!(
        features.len() >= 30,
        "{} features with a blur: too few to fit",
        features.len()
    );
    let measured: Vec<f64> = features.iter().map(|f| f.sigma_px()).collect();
    let data = Data {
        camera,
        features,
        measured,
        fixed,
        loss_px,
    };
    let (p0, cost0) = data.fit().context("no optics fit the blur")?;
    let calibrated_tilt = data
        .residuals(&p0)
        .map(|r| fit_quality(&r, &data.measured))
        .context("the fitted optics do not evaluate")?;
    let p = match (fixed_tilt, data.fit_azimuth(&p0)) {
        (false, Some((p, cost))) if cost < cost0 => p,
        _ => p0,
    };
    let residuals = data
        .residuals(&p)
        .context("the fitted optics do not evaluate")?;
    let se = stats::standard_errors(&data, &p, &residuals);
    let (model, _) = data
        .evaluate(&p.outer())
        .context("the fitted optics do not evaluate")?;
    let (rms_px, explained) = fit_quality(&residuals, &data.measured);
    // Determined: every parameter's standard error under half its value (the floor's, under half
    // a pixel: a floor near zero is determined too).
    let values = [p.m_p, p.focus_m, p.k, p.floor_px.max(1.0), p.azimuth_rad];
    let identified = explained >= MIN_EXPLAINED
        && se
            .iter()
            .zip(values)
            .enumerate()
            .all(|(i, (s, v))| s.is_some_and(|s| i == 4 || s < 0.5 * v.abs()));
    let (floor_only, _) = data.floor_only(model.airy_sigma_px);
    let floor_residuals: Vec<f64> = data
        .measured
        .iter()
        .map(|m| model::sigma(0.0, 1.0, model.airy_sigma_px.powi(2) + floor_only.powi(2)) - m)
        .collect();
    let (floor_rms, floor_explained) = fit_quality(&floor_residuals, &data.measured);
    let halves = [0usize, 1]
        .iter()
        .filter_map(|&h| {
            let keep: Vec<usize> = (0..data.features.len())
                .filter(|&i| data.features[i].view % 2 == h)
                .collect();
            let half = Data {
                camera,
                features: keep.iter().map(|&i| data.features[i]).collect(),
                measured: keep.iter().map(|&i| data.measured[i]).collect(),
                fixed,
                loss_px,
            };
            let (q, _) = half.fit_from(&p.outer(), [p.k, p.floor_px])?;
            Some([
                q.m_p,
                q.focus_m,
                q.k,
                q.floor_px,
                q.azimuth_rad.to_degrees(),
            ])
        })
        .collect();
    let focus_plane = focus_plane(&model.optics);
    // The free plane starts from the plane at the calibrated tilt, not the fitted one.
    let start = data
        .evaluate(&p0.outer())
        .map_or(focus_plane, |(m, _)| self::focus_plane(&m.optics));
    let free_plane = {
        let k = &camera.params.intrinsics;
        let n = start.normal;
        let c = start.axis_distance_m * n[2];
        let model = camera.params.build().ok();
        model.and_then(|model| {
            fit_plane(
                &data.features,
                &data.measured,
                &model,
                (k.fx * k.fy).sqrt(),
                [n[0] / c, n[1] / c, n[2] / c],
                loss_px,
            )
        })
    };
    let plane_angle_deg = free_plane
        .as_ref()
        .map(|f| angle_deg(&f.normal, &focus_plane.normal));
    Ok(CameraBlurFit {
        camera: camera.id.clone(),
        features: data.features.len(),
        sigma_px: [
            quantile(&data.measured, 0.05),
            median(data.measured.clone()),
            quantile(&data.measured, 0.95),
        ],
        pupil_magnification: estimate(p.m_p, se[0]),
        focus_m: estimate(p.focus_m, se[1]),
        detector_ratio: estimate(p.k, se[2]),
        floor_sigma_px: estimate(p.floor_px, se[3]),
        tilt_azimuth_deg: (se.len() == 5).then(|| Estimate {
            value: p.azimuth_rad.to_degrees(),
            sigma: se[4].map(f64::to_degrees),
        }),
        airy_sigma_px: model.airy_sigma_px,
        rms_px,
        robust_px: robust_sigma(&residuals),
        explained,
        floor_only: [floor_only, floor_rms, floor_explained],
        calibrated_tilt: [calibrated_tilt.0, calibrated_tilt.1],
        bands: stats::bands(&data, &p, &residuals),
        halves,
        focus_plane,
        free_plane,
        plane_angle_deg,
        defocus_identified: identified,
        render: if identified {
            render(&p, model.airy_sigma_px, fixed.f_number, ratio)
        } else {
            RenderBlur {
                f_number: fixed.f_number,
                floor_sigma_px: floor_only,
                detector_ratio: ratio,
            }
        },
    })
}

/// The plane of best focus of `optics`, in its projection frame.
fn focus_plane(optics: &etendue_core::optics::CameraOptics) -> FocusPlaneFit {
    let pobf = optics.plane_of_best_focus();
    let to_projection = optics.mech_se3_projection().inverse();
    let point = to_projection * pobf.point;
    let normal = to_projection.rotation * pobf.normal;
    let normal = if normal.z < 0.0 { -normal } else { normal };
    FocusPlaneFit {
        normal: normal.into(),
        axis_distance_m: normal.dot(&point.coords) / normal.z,
        tilt_deg: normal.z.min(1.0).acos().to_degrees(),
    }
}

/// What the cell renders for fit `p` (diffraction `airy` px at `f_number`): the f-number at which
/// the replay's ratio `ratio` gives the fitted `k · aperture`, and the floor that keeps the
/// Gaussian part (diffraction scales with the f-number).
fn render(p: &Params, airy: f64, f_number: f64, ratio: f64) -> RenderBlur {
    let n = f_number * ratio / p.k;
    let airy_render = airy * n / f_number;
    let gauss = airy * airy + p.floor_px * p.floor_px;
    RenderBlur {
        f_number: n,
        floor_sigma_px: (gauss - airy_render * airy_render).max(0.0).sqrt(),
        detector_ratio: ratio,
    }
}

#[cfg(test)]
mod tests;
