//! `blur_report.json`: a real run's blur, fitted per camera, and the cell blur that replays it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vision_calibration_dataset::{RinggridCodingSpec, TargetSpec};

use super::features::{Corrections, GeometryCheck};
use super::plane::FreePlane;
use super::stats::{Estimate, SigmaBand};
use crate::real::replay::{CameraBlurOverride, CellBlur, CellFocus, FocusFrom};

/// The file `etendue real blur` writes.
pub const BLUR_REPORT: &str = "blur_report.json";

/// Its version.
pub const BLUR_REPORT_VERSION: u32 = 2;

/// A run's blur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct BlurReport {
    pub version: u32,
    /// The dataset's id, else its manifest's file name.
    pub dataset: String,
    pub views: usize,
    /// The f-number the defocus is computed at: the ratio is fitted against it.
    pub f_number: f64,
    pub pixel_pitch_m: f64,
    pub wavelength_nm: f64,
    /// The soft-L1 scale of the fit (px).
    pub loss_px: f64,
    /// The ratio the replay's own detector is taken to have on the replay's discs: the written
    /// cell renders each camera at the f-number that, under this ratio, gives the fitted
    /// `k · aperture`.
    pub render_ratio: f64,
    /// Features detected without a blur (not fitted).
    pub without_blur: usize,
    /// The calibration's robot-pose corrections, if it refined the poses.
    pub corrections: Option<Corrections>,
    pub geometry: Vec<GeometryCheck>,
    /// The cover the calibration states and the board is seen through (thickness m, refractive
    /// index), if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<[f64; 2]>,
    /// Whether the calibration's blur shifts are applied where detections meet projections.
    #[serde(default)]
    pub blur_shifts: bool,
    pub cameras: Vec<CameraBlurFit>,
    /// The cameras without a fit (too few features, or no optics that fit them), which the
    /// written cell leaves at its defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undetermined: Vec<UndeterminedCamera>,
    pub notes: Vec<String>,
}

/// A camera the fit cannot determine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct UndeterminedCamera {
    pub camera: String,
    /// Its features with a blur.
    pub features: usize,
    pub reason: String,
}

/// One camera's fit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CameraBlurFit {
    pub camera: String,
    pub features: usize,
    /// The measured σ (px): 5th percentile, median, 95th percentile.
    pub sigma_px: [f64; 3],
    pub pupil_magnification: Estimate,
    /// The focus distance from the image-plane datum (m).
    pub focus_m: Estimate,
    /// The detector's σ per model σ on the defocus term, at [`BlurReport::f_number`].
    pub detector_ratio: Estimate,
    pub floor_sigma_px: Estimate,
    /// The azimuth the physical tilt is turned by beyond the calibrated tilt's (degrees), if
    /// fitted.
    ///
    /// With the calibrated projection held, the pupil magnification and this azimuth are
    /// effective parameters of the plane of best focus, not the lens's: the projection does not
    /// see them, only the blur does. The ratio and the f-number are exactly degenerate (only
    /// their product enters), and the ratio trades against the pupil magnification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt_azimuth_deg: Option<Estimate>,
    /// The correlation matrix of the parameters (`m_p`, focus, ratio, floor, and the azimuth if
    /// fitted), from the Gauss–Newton covariance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation: Option<Vec<Vec<f64>>>,
    /// Whether every search of the fit met its tolerance (else it stopped at its iteration cap,
    /// and the values are where it stopped).
    #[serde(default = "yes")]
    pub converged: bool,
    /// Diffraction's σ (px) at the f-number.
    pub airy_sigma_px: f64,
    /// RMS and robust σ (1.4826 MAD) of `σ_model − σ_measured` (px), and the variance explained.
    pub rms_px: f64,
    pub robust_px: f64,
    pub explained: f64,
    /// The model without defocus (a floor alone): its floor, RMS and variance explained.
    pub floor_only: [f64; 3],
    /// The fit at the calibrated tilt (the azimuth not fitted): its RMS (px) and explained
    /// variance.
    pub calibrated_tilt: [f64; 2],
    /// The residuals and the band-alone ratio over the fit's σ.
    pub bands: Vec<SigmaBand>,
    /// The fit of the even views and of the odd ones (`m_p`, focus m, ratio, floor px, azimuth °,
    /// 0 when not fitted), each started from the full fit.
    pub halves: Vec<[f64; 5]>,
    /// The fitted lens's plane of best focus.
    pub focus_plane: FocusPlaneFit,
    /// The plane the measurements put, free of the lens model.
    pub free_plane: Option<FreePlane>,
    /// The angle between the two (degrees).
    pub plane_angle_deg: Option<f64>,
    /// Whether the run identifies the defocus: the fit explains at least
    /// 30 % of the variance and determines its parameters
    /// (`m_p`, focus and ratio each with a standard error under half its value, the floor under
    /// half a pixel). If not, the camera is in focus over the run, and the cell gives it the floor
    /// alone.
    pub defocus_identified: bool,
    /// What the written cell renders: the f-number, the floor σ (px) that keeps the Gaussian part,
    /// and the ratio.
    pub render: RenderBlur,
}

fn yes() -> bool {
    true
}

/// A lens's plane of best focus in the camera's projection frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FocusPlaneFit {
    /// Its unit normal, toward +z.
    pub normal: [f64; 3],
    /// Where it crosses the optical axis, from the entrance pupil (m).
    pub axis_distance_m: f64,
    /// The normal's angle to the optical axis (degrees).
    pub tilt_deg: f64,
}

/// One camera's blur in the written cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct RenderBlur {
    pub f_number: f64,
    pub floor_sigma_px: f64,
    pub detector_ratio: f64,
}

/// The ratio G25.3 measured for the replay's own discs, by target kind: the mean over σ 0.5–4 px
/// of `k = √(σ_det² − 1/12) / σ_model` (untilted; it varies over σ by up to 0.3 on a ring grid,
/// [`docs/measurements/g25_2_blur_operator.md`]).
#[must_use]
pub fn render_ratio(target: &TargetSpec) -> f64 {
    match target {
        TargetSpec::Ringgrid {
            coding: RinggridCodingSpec::Plain { .. },
            ..
        } => 1.138,
        TargetSpec::Ringgrid { .. } => 1.147,
        TargetSpec::Puzzleboard { .. } => 1.107,
        _ => 1.089,
    }
}

/// The cell blur that replays `cameras` (each its fitted `m_p`, focus, tilt azimuth, floor and the
/// rendering f-number; a camera whose defocus the run does not identify its floor alone, focused
/// where the replay focuses by default), with the cell's `supersample` and `margin_px`.
#[must_use]
pub fn cell_blur(
    cameras: &[CameraBlurFit],
    render_ratio: f64,
    supersample: u32,
    margin_px: Option<u32>,
) -> CellBlur {
    CellBlur {
        enabled: true,
        pupil_magnification: 1.0,
        focus: None,
        f_number: None,
        floor_sigma_px: 0.0,
        detector_ratio: render_ratio,
        supersample,
        margin_px,
        cameras: cameras
            .iter()
            .map(|c| {
                let floor = CameraBlurOverride {
                    f_number: Some(c.render.f_number),
                    floor_sigma_px: Some(c.render.floor_sigma_px),
                    ..CameraBlurOverride::default()
                };
                let o = if c.defocus_identified {
                    CameraBlurOverride {
                        pupil_magnification: Some(c.pupil_magnification.value),
                        focus: Some(CellFocus {
                            distance_m: c.focus_m.value,
                            reference: FocusFrom::Datum,
                        }),
                        tilt_azimuth_deg: c.tilt_azimuth_deg.map(|a| a.value),
                        ..floor
                    }
                } else {
                    floor
                };
                (c.camera.clone(), o)
            })
            .collect::<BTreeMap<_, _>>(),
    }
}
