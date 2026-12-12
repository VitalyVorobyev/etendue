//! A head's stripe radiometry (P22b): the electrons, noise and SNR of the pixel at the stripe's
//! peak, at each point of the laser plane, and what exposure or laser power a target SNR needs.
//!
//! The surface is flat, square to the laser's central ray (it holds the laser plane's normal,
//! as [`Sample::beam_px`] assumes), and Lambertian. At `(a, b)` the chain
//! ([`crate::radiometry`]) is:
//!
//! - the line's power per unit length, `λ = P / (2·b·tan θ)` (a uniform, Powell-lens line);
//! - the reflected radiance across the stripe integrates to `ρ·λ/π` per unit length;
//! - the entrance pupil collects `Ω = π·(D/2)²·cos θ_c / R²`, `R` the distance from the point to
//!   the pupil and `θ_c` the angle off the lens's axis, of radiance leaving at `cos θ_s` to the
//!   surface's normal;
//! - one pixel along the stripe holds `ℓ = lateral_m_per_px` of it, and across, the share
//!   [`pixel_fraction`] of a Gaussian stripe of `1/e²` radius `ω = ½·√(beam_px² + blur_px²)`;
//!
//! so the peak pixel receives `Φ = (ρ/π)·λ·cos θ_s·Ω·ℓ·erf(1/(√2·ω))`, and
//! [`signal`] turns it into electrons over the exposure.

use serde::Serialize;

use super::{Head, Sample, Window};
use crate::radiometry::{
    SensorNoise, Signal, exposure_for_snr, gaussian_peak_w_per_m2, lambertian_radiance,
    line_density_w_per_m, pixel_fraction, pupil_solid_angle_sr, saturating_exposure_s, signal,
    signal_for_snr,
};
use crate::{Error, Result};

/// How the stripe is lit and exposed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// The laser's optical power (W).
    pub power_w: f64,
    /// Exposure time (s).
    pub exposure_s: f64,
    /// The surface's Lambertian reflectance at the laser's wavelength, in `[0, 1]`
    /// ([`crate::radiometry::DEFAULT_REFLECTANCE`] by default).
    pub reflectance: f64,
    /// The sensor.
    pub sensor: SensorNoise,
}

impl Exposure {
    fn check(&self) -> Result<()> {
        let s = &self.sensor;
        let ok = self.power_w > 0.0
            && self.exposure_s > 0.0
            && (0.0..=1.0).contains(&self.reflectance)
            && (0.0..=1.0).contains(&s.qe)
            && s.full_well_e > 0.0
            && s.read_noise_e >= 0.0
            && s.dark_current_e_per_s >= 0.0;
        if ok
            && [self.power_w, self.exposure_s, s.full_well_e, s.read_noise_e]
                .iter()
                .all(|v| v.is_finite())
        {
            Ok(())
        } else {
            Err(Error::InvalidInput {
                reason: "radiometry needs a positive power, exposure and full well, reflectance \
                         and QE in [0, 1], and non-negative read noise and dark current"
                    .into(),
            })
        }
    }
}

/// The stripe at one point of the laser plane.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Stripe {
    /// The camera sees the point ([`Sample::visible`]).
    pub visible: bool,
    /// The peak irradiance across the stripe on the surface (W/m²).
    pub irradiance_w_m2: f64,
    /// The share of the stripe's power across it that falls in the peak pixel.
    pub pixel_fraction: f64,
    /// The power the peak pixel receives (W).
    pub pixel_power_w: f64,
    /// Electrons, noise, SNR and saturation of the peak pixel.
    pub signal: Signal,
}

/// The stripe over a window, at its dimmest and brightest visible points, and the settings a
/// target SNR asks for. Every figure is `None` when no visible point has a signal (the beam's
/// waist unknown, say).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct StripeSummary {
    /// The visible points' share that saturates.
    pub saturated_share: f64,
    /// The dimmest visible point's signal and SNR.
    pub min_signal_e: Option<f64>,
    pub min_snr: Option<f64>,
    /// The brightest visible point's signal and SNR.
    pub max_signal_e: Option<f64>,
    pub max_snr: Option<f64>,
    /// The SNR asked for at the dimmest point.
    pub target_snr: f64,
    /// The exposure that gives the dimmest point the target SNR, at this power (s).
    pub exposure_for_target_s: Option<f64>,
    /// The laser power that gives it the target SNR, at this exposure (W).
    pub power_for_target_w: Option<f64>,
    /// The exposure at which the brightest point fills its well, at this power (s).
    pub saturating_exposure_s: Option<f64>,
    /// The power at which it does, at this exposure (W); `None` also when the dark current alone
    /// fills the well.
    pub saturating_power_w: Option<f64>,
}

impl Head {
    /// The stripe at `(a, b)` of the laser plane, from its [`Sample`] there. Its figures are `NaN`
    /// when the beam's waist is unknown or the point is not in front of the camera, and its signal
    /// zero where the camera looks at the surface from behind.
    fn stripe_at(&self, a: f64, b: f64, sample: &Sample, exposure: &Exposure) -> Stripe {
        let cam = &self.camera;
        let p = self.point(a, b);
        let pupil = nalgebra::Point3::new(0.0, 0.0, cam.optics().cardinal_points().entrance_pupil);
        let to_pupil = pupil - p;
        let distance = to_pupil.norm();
        // The surface faces the laser: its normal is the central ray's reverse.
        let cos_surface = (-self.central.dot(&to_pupil) / distance).max(0.0);
        let cos_axis = (-to_pupil.z / distance).max(0.0);
        let density = line_density_w_per_m(exposure.power_w, self.beam.half_angle, b);
        let irradiance = self
            .beam
            .radius_at((p - self.origin).norm())
            .map_or(f64::NAN, |w| gaussian_peak_w_per_m2(density, w));
        let fraction = pixel_fraction(0.5 * libm::hypot(sample.beam_px, sample.blur_px));
        let omega =
            pupil_solid_angle_sr(cam.optics().entrance_pupil_diameter_m(), distance, cos_axis);
        let pixel_power_w = lambertian_radiance(exposure.reflectance, density)
            * cos_surface
            * omega
            * sample.lateral_m_per_px
            * fraction;
        Stripe {
            visible: sample.visible,
            irradiance_w_m2: irradiance,
            pixel_fraction: fraction,
            pixel_power_w,
            signal: signal(
                pixel_power_w,
                self.beam.wavelength,
                exposure.exposure_s,
                &exposure.sensor,
            ),
        }
    }

    /// The stripe at `(a, b)` of the laser plane.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for an exposure out of its physical range.
    pub fn stripe(&self, a: f64, b: f64, exposure: &Exposure) -> Result<Stripe> {
        exposure.check()?;
        Ok(self.stripe_at(a, b, &self.sample(a, b), exposure))
    }

    /// The stripe over `window`, in [`Head::map`]'s order.
    ///
    /// # Errors
    ///
    /// As [`Head::stripe`].
    pub fn stripe_map(
        &self,
        window: &Window,
        grid: [usize; 2],
        exposure: &Exposure,
    ) -> Result<Vec<Stripe>> {
        exposure.check()?;
        let out = super::grid_points(window, grid)
            .map(|(a, b)| self.stripe_at(a, b, &self.sample(a, b), exposure))
            .collect();
        Ok(out)
    }
}

/// What `stripes` (taken at `exposure`) give at their dimmest and brightest visible points, and
/// what `target_snr` asks for there. Signal scales with power and exposure, so the dimmest point's
/// rate per second and per watt set the target, and the brightest's the saturation limits.
#[must_use]
pub fn summarise_stripes(
    stripes: &[Stripe],
    exposure: &Exposure,
    target_snr: f64,
) -> StripeSummary {
    let sensor = &exposure.sensor;
    let seen: Vec<&Signal> = stripes
        .iter()
        .filter(|s| s.visible && s.signal.signal_e.is_finite() && s.signal.signal_e > 0.0)
        .map(|s| &s.signal)
        .collect();
    let visible = stripes.iter().filter(|s| s.visible).count();
    let saturated = seen.iter().filter(|s| s.saturated).count();
    let dimmest = seen
        .iter()
        .copied()
        .reduce(|a, b| if b.signal_e < a.signal_e { b } else { a });
    let brightest = seen
        .iter()
        .copied()
        .reduce(|a, b| if b.signal_e > a.signal_e { b } else { a });
    let t = exposure.exposure_s;
    let dark_e = sensor.dark_current_e_per_s * t;
    StripeSummary {
        saturated_share: if visible == 0 {
            0.0
        } else {
            saturated as f64 / visible as f64
        },
        min_signal_e: dimmest.map(|s| s.signal_e),
        min_snr: dimmest.map(|s| s.snr),
        max_signal_e: brightest.map(|s| s.signal_e),
        max_snr: brightest.map(|s| s.snr),
        target_snr,
        exposure_for_target_s: dimmest
            .map(|s| exposure_for_snr(s.signal_e / t, target_snr, sensor)),
        power_for_target_w: dimmest.map(|s| {
            exposure.power_w * signal_for_snr(target_snr, dark_e, sensor.read_noise_e) / s.signal_e
        }),
        saturating_exposure_s: brightest.map(|s| saturating_exposure_s(s.signal_e / t, sensor)),
        saturating_power_w: brightest
            .filter(|_| dark_e < sensor.full_well_e)
            .map(|s| exposure.power_w * (sensor.full_well_e - dark_e) / s.signal_e),
    }
}
