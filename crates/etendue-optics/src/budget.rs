//! The blur budget in the detectors' vocabulary: a covariance Σ in px², including the pixel.

use nalgebra::{Matrix2, Point3};

use crate::error::invalid;
use crate::psf::DefocusFootprint;
use crate::pupil::PupilWeighting;
use crate::{CameraOptics, Result};

/// Diffraction's best-fit Gaussian σ per `λ · N_w`: `σ_airy = 0.42 · λ · N_w`.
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

/// What a blur budget needs beyond the camera. Build it with [`BlurSettings::new`] and the
/// `with_*` methods.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct BlurSettings {
    /// The wavelength (m), for diffraction.
    pub wavelength_m: f64,
    /// The per-camera floor σ (px), added in quadrature. Default 0.
    pub floor_sigma_px: f64,
    /// The detector constant `k_d` ([`DEFAULT_DETECTOR_RATIO`]).
    pub detector_ratio: f64,
    /// How the point fills the entrance pupil. Default uniform.
    pub pupil_weighting: PupilWeighting,
}

impl BlurSettings {
    /// Settings at `wavelength_m`, with no floor, the default detector constant and a uniformly
    /// filled pupil.
    #[must_use]
    pub fn new(wavelength_m: f64) -> Self {
        Self {
            wavelength_m,
            floor_sigma_px: 0.0,
            detector_ratio: DEFAULT_DETECTOR_RATIO,
            pupil_weighting: PupilWeighting::Uniform,
        }
    }

    /// The settings with floor σ `floor_sigma_px` (px).
    #[must_use]
    pub fn with_floor_sigma_px(mut self, floor_sigma_px: f64) -> Self {
        self.floor_sigma_px = floor_sigma_px;
        self
    }

    /// The settings with detector constant `k_d`.
    #[must_use]
    pub fn with_detector_ratio(mut self, detector_ratio: f64) -> Self {
        self.detector_ratio = detector_ratio;
        self
    }

    /// The settings with the pupil filled as `pupil_weighting` says.
    #[must_use]
    pub fn with_pupil_weighting(mut self, pupil_weighting: PupilWeighting) -> Self {
        self.pupil_weighting = pupil_weighting;
        self
    }
}

/// A point's predicted blur in the detectors' vocabulary (docs below).
///
/// calibration-rs's detectors report a point's blur as `PointBlur`: the covariance Σ (px²) of the
/// Gaussian PSF that best explains the print, including the pixel's own `I/12`, and
/// `sigma_px = √(tr Σ / 2)`. The model predicts the same quantity:
///
/// ```text
/// Σ_det = k_d² · Σ_defocus + (σ_airy² + σ_floor² + 1/12) · I
/// ```
///
/// - `Σ_defocus` is the defocus footprint's second moment ([`DefocusFootprint`]), with the pupil
///   weighting the settings name ([`crate::PupilWeighting`], uniform by default).
/// - `σ_airy = 0.42 · λ · N_w` is diffraction's best-fit Gaussian σ ([`AIRY_SIGMA_PER_LAMBDA_N`]).
/// - `σ_floor` is a per-camera floor (px) measured on real images: aberrations, the print, the
///   display. It defaults to 0.
/// - `1/12` px² is the pixel aperture: a square pixel integrates over a unit box
///   ([`PIXEL_APERTURE_VARIANCE_PX2`]).
/// - `k_d` is the detector constant: the ratio of the σ a detector reads to the second-moment σ
///   of the defocus footprint ([`DEFAULT_DETECTOR_RATIO`]).
///
/// This is a model of what a Gaussian-fitting detector reads, not a theorem. The PSF is the
/// convolution of the defocus footprint, the diffraction pattern, the floor's blur and the pixel
/// box, and second moments add under convolution where they exist; but the terms are not all
/// second moments:
/// - the defocus footprint and the pixel box enter by their second moments, exactly;
/// - the Airy pattern has none (its intensity falls as `r⁻³`, so its second moment diverges): it
///   enters as the σ of its least-squares Gaussian, a fit;
/// - the floor is an empirical σ, measured as a detector reads it.
///
/// `k_d` multiplies the defocus term only. A detector that fits a Gaussian to a flat-topped
/// defocus disc reads a σ that is not the disc's second moment (about 1.08 of it for an edge fit,
/// [`DEFAULT_DETECTOR_RATIO`]); the other terms are already in the detector's terms (the Airy σ
/// is a Gaussian fit, the floor is measured, and `1/12` is calibration-rs's own pixel term). When
/// the terms are comparable their sum of variances is itself an approximation for such a detector
/// (a disc convolved with a Gaussian is not Gaussian), and `k_d`, calibrated per target kind on
/// that mix, absorbs it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct BlurBudget {
    /// The geometric defocus footprint.
    pub defocus: DefocusFootprint,
    /// Diffraction's best-fit Gaussian σ, `0.42 · λ · N_w` (px).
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
    /// Diffraction's best-fit Gaussian σ at `wavelength_m`, `0.42 · λ · N_w` (m).
    #[must_use]
    pub fn airy_sigma_m(&self, wavelength_m: f64) -> f64 {
        AIRY_SIGMA_PER_LAMBDA_N * wavelength_m * self.working_f_number()
    }

    /// The blur budget of a point given in the mechanical frame ([`BlurBudget`]).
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
            pupil_weighting,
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
        let defocus = self.defocus_footprint(point, &pupil_weighting)?;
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
    use crate::Lens;

    fn optics(tilt: [f64; 2]) -> CameraOptics {
        let lens = Lens::new(0.008, 4.0).with_pupil_magnification(2.3);
        CameraOptics::new(lens, 3.45e-6, 0.15, tilt, [720.0, 540.0]).expect("valid optics")
    }

    #[test]
    fn the_budget_adds_variances_in_the_detectors_vocabulary() {
        let cam = optics([0.09, 0.004]);
        let settings = BlurSettings::new(550e-9)
            .with_floor_sigma_px(0.6)
            .with_detector_ratio(1.08);
        let p = Point3::new(0.01, -0.02, 0.12);
        let budget = cam.blur_budget(&p, &settings).unwrap();
        let airy = 0.42 * 550e-9 * cam.working_f_number() / 3.45e-6;
        assert!((budget.airy_sigma_px - airy).abs() < 1e-15);
        let fp = cam.defocus_footprint(&p, &PupilWeighting::Uniform).unwrap();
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
        // The pupil weighting reaches the defocus term.
        let point_source = PupilWeighting::PointSource;
        let weighted = cam
            .blur_budget(&p, &settings.with_pupil_weighting(point_source))
            .unwrap();
        assert_eq!(
            weighted.defocus,
            cam.defocus_footprint(&p, &point_source).unwrap()
        );
        assert_ne!(weighted.defocus.centroid_offset_px, fp.centroid_offset_px);
    }

    #[test]
    fn bad_settings_are_refused() {
        let cam = optics([0.0, 0.0]);
        let p = Point3::new(0.0, 0.0, 0.2);
        for settings in [
            BlurSettings::new(0.0),
            BlurSettings::new(f64::NAN),
            BlurSettings::new(550e-9).with_floor_sigma_px(-0.1),
            BlurSettings::new(550e-9).with_detector_ratio(0.0),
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
