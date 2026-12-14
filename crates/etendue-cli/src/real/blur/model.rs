//! The blur a replay renders for a camera, as the detector would read it at a feature.
//!
//! The camera keeps its calibrated projection; its blur optics are `etendue-core`'s
//! `blur_optics` (a thin lens of pupil magnification `m_p` at an f-number, focused a distance from
//! the image-plane datum, with the calibrated tilt made physical by `m_p`), read out in the
//! calibrated pixels by `etendue-synth`'s `BlurCamera` — the replay's own blur, point by point.
//! The detector's covariance is then the blur budget's (`etendue-optics`):
//! `Σ_det = k² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I`, and the fit compares its
//! `σ = √(tr Σ / 2)` with the measured one.

use anyhow::{Context, Result};
use etendue_core::from_scene::camera_optics;
use etendue_core::optics::{AIRY_SIGMA_PER_LAMBDA_N, CameraOptics, FocusReference, blur_optics};
use etendue_synth::blur::BlurCamera;
use etendue_synth::twin::TwinCamera;
use nalgebra::Vector3;

use super::features::Feature;
use crate::real::replay::turn;

/// The pixel aperture's variance (px²).
pub const PIXEL_VARIANCE: f64 = 1.0 / 12.0;

/// What is fixed while a camera's blur is fitted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatedOptics {
    /// The f-number the defocus is computed at (the stated one).
    pub f_number: f64,
    pub pixel_pitch_m: f64,
    pub wavelength_m: f64,
}

/// One camera's blur optics at pupil magnification `m_p`, focused `focus_m` from the datum, its
/// physical tilt (the calibrated one through `m_p`) turned by `azimuth_rad` ([`turn`]).
pub struct CameraBlurModel {
    pub optics: CameraOptics,
    camera: BlurCamera,
    /// Diffraction's best-fit σ (px), the working f-number's.
    pub airy_sigma_px: f64,
}

impl CameraBlurModel {
    /// # Errors
    ///
    /// Optics `blur_optics` refuses (a focus no lens of this pinhole reaches, a tilt the
    /// conversion refuses), or a camera whose optics do not map onto its calibration.
    pub fn new(
        camera: &TwinCamera,
        fixed: &StatedOptics,
        m_p: f64,
        focus_m: f64,
        azimuth_rad: f64,
    ) -> Result<Self> {
        let mut spec = blur_optics(
            &camera.params,
            fixed.pixel_pitch_m,
            fixed.f_number,
            m_p,
            focus_m,
            FocusReference::Datum,
        )?;
        spec.tilt_rad = turn(spec.tilt_rad, azimuth_rad);
        let k = &camera.params.intrinsics;
        let optics = camera_optics(&spec, [k.cx, k.cy])?;
        let [w, h] = camera.resolution;
        let blur = BlurCamera::new(optics.clone(), &camera.params, w, h)
            .with_context(|| format!("camera `{}`'s blur", camera.id))?;
        let airy_sigma_px =
            AIRY_SIGMA_PER_LAMBDA_N * fixed.wavelength_m * optics.working_f_number()
                / fixed.pixel_pitch_m;
        Ok(Self {
            optics,
            camera: blur,
            airy_sigma_px,
        })
    }

    /// The defocus variance `tr Σ_defocus / 2` (px²) at each feature (uniformly filled pupil when
    /// `lambertian` is false, else as the target's surface fills it); NaN where the model refuses
    /// the point.
    #[must_use]
    pub fn defocus_variance(&self, features: &[&Feature], lambertian: bool) -> Vec<f64> {
        features
            .iter()
            .map(|f| {
                let normal: Option<&Vector3<f64>> = lambertian.then_some(&f.normal);
                self.camera
                    .psf_at(&f.in_camera, normal)
                    .map_or(f64::NAN, |(_, _, cov)| 0.5 * cov.trace())
            })
            .collect()
    }
}

/// The detector's σ (px) of defocus variance `defocus` under ratio `k`, Gaussian part `gauss`
/// (`σ_airy² + σ_floor²`, px²).
#[must_use]
pub fn sigma(defocus: f64, k: f64, gauss: f64) -> f64 {
    (k * k * defocus + gauss + PIXEL_VARIANCE).sqrt()
}
