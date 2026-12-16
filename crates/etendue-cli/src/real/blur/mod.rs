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

mod camera;
mod compare;
mod features;
mod fit;
mod model;
#[cfg(test)]
mod pattern;
mod plane;
mod report;
mod sight;
mod stats;
mod truth;

pub use compare::{BlurComparison, CameraComparison, compare_replay, compare_runs};
pub use features::{Corrections, Feature, GeometryCheck, RunFeatures, run_features};
pub use plane::{FreePlane, angle_deg};
pub use report::{
    BLUR_REPORT, BLUR_REPORT_VERSION, BlurReport, CameraBlurFit, FocusPlaneFit, RenderBlur,
    UndeterminedCamera, cell_blur, render_ratio,
};
pub use sight::Sight;
pub use stats::{Estimate, SigmaBand};
pub use truth::replay_features;

use std::path::Path;

use anyhow::{Result, ensure};
use etendue_scene::{CoverFinish, CoverSpec};
use etendue_synth::photometry::DEFAULT_BLUR_MARGIN_PX;

use super::replay::{CELL_VERSION, CellSurface, PhotometricCell, read_cell};
use crate::render::photometric::SensorSource;
use camera::{fit_camera, fit_cameras};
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
    let (cameras, undetermined) = fit_cameras(&found, fixed, ratio, options);
    ensure!(
        !cameras.is_empty(),
        "no camera's blur fits: {}",
        undetermined
            .iter()
            .map(|u| format!("`{}`: {}", u.camera, u.reason))
            .collect::<Vec<_>>()
            .join("; ")
    );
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
    let mut surface = read.surface;
    if let (Some(c), None) = (&found.sight.cover, &surface.cover) {
        // The replay must render the cover the calibration models (its refraction shifts the
        // focus); calibration-rs states no finish, so it is drawn polished.
        surface.cover = Some(CoverSpec {
            thickness_m: c.thickness_m(),
            refractive_index: c.refractive_index(),
            finish: CoverFinish::Clear,
            laser_scatter: None,
        });
        notes.push(format!(
            "the calibration models a {:.2} mm cover of index {}: the cell's surface carries it \
             (polished: calibration-rs states no finish)",
            c.thickness_m() * 1e3,
            c.refractive_index()
        ));
    }
    cell.version = cell.version.max(CELL_VERSION);
    cell.blur = Some(blur);
    cell.sensor = SensorSource::Part(read.sensor);
    cell.surface = CellSurface::Surface(surface);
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
        cover: found
            .sight
            .cover
            .map(|c| [c.thickness_m(), c.refractive_index()]),
        blur_shifts: !found.sight.shifts.is_empty(),
        cameras,
        undetermined,
        notes,
    };
    Ok((report, cell))
}

#[cfg(test)]
mod tests;
