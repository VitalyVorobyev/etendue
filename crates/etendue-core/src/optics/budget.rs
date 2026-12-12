//! The blur budget in the detectors' vocabulary: a covariance Σ in px², including the pixel.
//!
//! calibration-rs's detectors report a point's blur as `PointBlur`: the covariance Σ (px²) of the
//! Gaussian PSF that best explains the print, including the pixel's own `I/12`, and
//! `sigma_px = √(tr Σ / 2)`. The model predicts the same quantity:
//!
//! ```text
//! Σ_det = k_d² · Σ_defocus + (σ_airy² + σ_floor² + 1/12) · I
//! ```
//!
//! - `Σ_defocus` is the defocus footprint's second moment ([`DefocusFootprint`]).
//! - `σ_airy = 0.42 · λ · N_w` is diffraction's Gaussian-equivalent σ ([`AIRY_SIGMA_PER_LAMBDA_N`]).
//! - `σ_floor` is a per-camera floor (px) measured on real images: aberrations, the print, the
//!   display. It defaults to 0.
//! - `1/12` px² is the pixel aperture: a square pixel integrates over a unit box
//!   ([`PIXEL_APERTURE_VARIANCE_PX2`]).
//! - `k_d` is the detector constant: the ratio of the σ a detector reads to the second-moment σ
//!   of the defocus footprint ([`DEFAULT_DETECTOR_RATIO`]).
//!
//! The terms add as variances because the PSF is their convolution, and second moments add
//! under convolution. Only the defocus footprint is far from Gaussian, so only it carries `k_d`.

use nalgebra::{Matrix2, Point3};

use super::camera_optics::{CameraOptics, invalid};
use super::psf::DefocusFootprint;
use crate::Result;

/// Diffraction's Gaussian-equivalent σ per `λ · N_w`: `σ_airy = 0.42 · λ · N_w`.
///
/// The Airy pattern has no finite second moment (its tails fall as `r⁻³`), so its Gaussian
/// equivalent is a fit: the least-squares fit of a peak-normalised Gaussian to the
/// peak-normalised paraxial Airy intensity over the image plane gives `σ = 0.4206 · λ · N`
/// (`0.21 λ / NA`; Zhang, Zerubia and Olivo-Marin, Applied Optics 46 (2007) 1819). It is not the
/// first-zero diameter `2.44 · λ · N_w` divided by 2.355.
pub const AIRY_SIGMA_PER_LAMBDA_N: f64 = 0.42;

/// The variance a square pixel's aperture adds to any spot, per axis: `1/12` px².
pub const PIXEL_APERTURE_VARIANCE_PX2: f64 = 1.0 / 12.0;

/// The default detector constant `k_d`: the ratio of the σ a detector reads off a defocused
/// feature to the second-moment σ of its footprint.
///
/// A uniform disc of diameter `c` has second-moment σ `c / 4 = 0.25 c`. A detector fits a
/// Gaussian to an edge, and reads more: the Gaussian edge that best fits a uniform disc's edge
/// has σ ≈ `0.27 c` (P25 blur study), a ratio of about 1.08. The ratio depends on the target kind and the detector, so it
/// is not baked in: it defaults to 1 (the physical second moment) until it is calibrated per
/// target kind.
pub const DEFAULT_DETECTOR_RATIO: f64 = 1.0;

/// What a blur budget needs beyond the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurSettings {
    /// The wavelength (m), for diffraction.
    pub wavelength_m: f64,
    /// The per-camera floor σ (px), added in quadrature. Default 0.
    pub floor_sigma_px: f64,
    /// The detector constant `k_d` ([`DEFAULT_DETECTOR_RATIO`]).
    pub detector_ratio: f64,
}

impl BlurSettings {
    /// Settings at `wavelength_m`, with no floor and the default detector constant.
    #[must_use]
    pub fn new(wavelength_m: f64) -> Self {
        Self {
            wavelength_m,
            floor_sigma_px: 0.0,
            detector_ratio: DEFAULT_DETECTOR_RATIO,
        }
    }
}

/// A point's predicted blur in the detectors' vocabulary (module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurBudget {
    /// The geometric defocus footprint.
    pub defocus: DefocusFootprint,
    /// Diffraction's Gaussian-equivalent σ, `0.42 · λ · N_w` (px).
    pub airy_sigma_px: f64,
    /// The floor σ (px), from the settings.
    pub floor_sigma_px: f64,
    /// The detector constant `k_d`, from the settings.
    pub detector_ratio: f64,
    /// `Σ_det = k_d² · Σ_defocus + (σ_airy² + σ_floor² + 1/12) · I` (px²).
    pub covariance_px2: Matrix2<f64>,
}

impl BlurBudget {
    /// `√(tr Σ_det / 2)` (px), as calibration-rs's `PointBlur::sigma_px`.
    #[must_use]
    pub fn sigma_px(&self) -> f64 {
        (self.covariance_px2.trace() / 2.0).sqrt()
    }
}

impl CameraOptics {
    /// Diffraction's Gaussian-equivalent σ at `wavelength_m`, `0.42 · λ · N_w` (m).
    #[must_use]
    pub fn airy_sigma_m(&self, wavelength_m: f64) -> f64 {
        AIRY_SIGMA_PER_LAMBDA_N * wavelength_m * self.working_f_number()
    }

    /// The blur budget of a point given in the mechanical frame (module docs).
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a non-positive or non-finite wavelength or detector
    /// constant, a negative or non-finite floor, and as [`CameraOptics::defocus_footprint`].
    pub fn blur_budget(&self, point: &Point3<f64>, settings: &BlurSettings) -> Result<BlurBudget> {
        let BlurSettings {
            wavelength_m,
            floor_sigma_px,
            detector_ratio,
        } = *settings;
        let positive = |x: f64| x.is_finite() && x > 0.0;
        let valid = positive(wavelength_m)
            && positive(detector_ratio)
            && floor_sigma_px.is_finite()
            && floor_sigma_px >= 0.0;
        if !valid {
            return Err(invalid(format!(
                "blur settings must be finite, with a positive wavelength and detector constant and \
                 a non-negative floor, got {settings:?}"
            )));
        }
        let defocus = self.defocus_footprint(point)?;
        let airy_sigma_px = self.airy_sigma_m(wavelength_m) / self.pixel_pitch_m();
        let isotropic = airy_sigma_px * airy_sigma_px
            + floor_sigma_px * floor_sigma_px
            + PIXEL_APERTURE_VARIANCE_PX2;
        Ok(BlurBudget {
            defocus,
            airy_sigma_px,
            floor_sigma_px,
            detector_ratio,
            covariance_px2: defocus.covariance_px2 * (detector_ratio * detector_ratio)
                + Matrix2::identity() * isotropic,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::optics::lens::{Focusing, Lens};

    fn optics(tilt: [f64; 2]) -> CameraOptics {
        let lens = Lens {
            focal_length_m: 0.008,
            f_number: 4.0,
            principal_gap_m: 0.0,
            entrance_pupil_m: 0.008 * (1.0 - 1.0 / 2.3),
            focusing: Focusing::default(),
        };
        CameraOptics::new(lens, 3.45e-6, 0.15, tilt, [720.0, 540.0]).expect("valid optics")
    }

    #[test]
    fn the_budget_adds_variances_in_the_detectors_vocabulary() {
        let cam = optics([0.09, 0.004]);
        let settings = BlurSettings {
            wavelength_m: 550e-9,
            floor_sigma_px: 0.6,
            detector_ratio: 1.08,
        };
        let p = Point3::new(0.01, -0.02, 0.12);
        let budget = cam.blur_budget(&p, &settings).unwrap();
        let airy = 0.42 * 550e-9 * cam.working_f_number() / 3.45e-6;
        assert!((budget.airy_sigma_px - airy).abs() < 1e-15);
        let fp = cam.defocus_footprint(&p).unwrap();
        assert_eq!(budget.defocus, fp);
        let expected = fp.covariance_px2 * (1.08 * 1.08)
            + Matrix2::identity() * (airy * airy + 0.36 + 1.0 / 12.0);
        assert!((budget.covariance_px2 - expected).norm() < 1e-12);
        let sigma2 = 1.08 * 1.08 * fp.sigma_px().powi(2) + airy * airy + 0.36 + 1.0 / 12.0;
        assert!((budget.sigma_px() - sigma2.sqrt()).abs() < 1e-12);
        // In focus, with the defaults: diffraction and the pixel only.
        let focus = cam.plane_of_best_focus().point;
        let sharp = cam.blur_budget(&focus, &BlurSettings::new(550e-9)).unwrap();
        assert!((sharp.sigma_px() - (airy * airy + 1.0 / 12.0).sqrt()).abs() < 1e-12);
    }

    #[test]
    fn bad_settings_are_refused() {
        let cam = optics([0.0, 0.0]);
        let p = Point3::new(0.0, 0.0, 0.2);
        for settings in [
            BlurSettings::new(0.0),
            BlurSettings::new(f64::NAN),
            BlurSettings {
                floor_sigma_px: -0.1,
                ..BlurSettings::new(550e-9)
            },
            BlurSettings {
                detector_ratio: 0.0,
                ..BlurSettings::new(550e-9)
            },
        ] {
            assert!(cam.blur_budget(&p, &settings).is_err(), "{settings:?}");
        }
    }

    #[test]
    fn the_airy_constant_is_the_least_squares_gaussian() {
        // The peak-normalised paraxial Airy intensity (2 J1(x) / x)², x = π r / (λ N), against a
        // peak-normalised Gaussian, least squares over the plane, in units of λ N.
        let (steps, extent) = (8000, 8.0);
        let dr = extent / f64::from(steps);
        let samples: Vec<(f64, f64)> = (0..steps)
            .map(|i| {
                let r = (f64::from(i) + 0.5) * dr;
                let x = std::f64::consts::PI * r;
                let a = 2.0 * libm::j1(x) / x;
                (r, a * a)
            })
            .collect();
        let misfit = |sigma: f64| -> f64 {
            samples
                .iter()
                .map(|&(r, a)| {
                    let d = a - libm::exp(-r * r / (2.0 * sigma * sigma));
                    d * d * r
                })
                .sum()
        };
        // Golden-section search.
        let (mut lo, mut hi) = (0.3, 0.6);
        let phi = (5f64.sqrt() - 1.0) / 2.0;
        for _ in 0..60 {
            let (a, b) = (hi - phi * (hi - lo), lo + phi * (hi - lo));
            if misfit(a) < misfit(b) {
                hi = b;
            } else {
                lo = a;
            }
        }
        let sigma = (lo + hi) / 2.0;
        assert!((sigma - 0.4206).abs() < 2e-4, "fitted σ {sigma} λN");
        assert!((sigma - AIRY_SIGMA_PER_LAMBDA_N).abs() < 1e-3);
    }
}
