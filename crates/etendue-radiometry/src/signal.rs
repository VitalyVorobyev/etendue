//! Radiometry of a laser stripe (P22b): from a line laser's optical power to the electrons a
//! pixel collects, its noise and its signal-to-noise ratio.
//!
//! Each step is a closed form, kept apart so a hand calculation can follow the chain:
//!
//! 1. the line's power per unit length on the surface, [`line_density_w_per_m`];
//! 2. the peak irradiance across a Gaussian stripe, [`gaussian_peak_w_per_m2`];
//! 3. the radiance of a Lambertian surface, [`lambertian_radiance`];
//! 4. the solid angle of the lens's entrance pupil, [`pupil_solid_angle_sr`];
//! 5. the share of the stripe's power in the pixel at its peak, [`pixel_fraction`];
//! 6. photons to electrons, dark current, shot and read noise, saturation: [`signal`].
//!
//! [`exposure_for_snr`], [`signal_for_snr`] and the saturation limits invert step 6 for a target;
//! the readout to digital numbers is [`readout`](crate::readout).
//! `etendue_core::head` applies the chain at each point of a head's laser plane. Everything is
//! SI: watts, metres, seconds, electrons.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Planck's constant (J·s), exact in the SI.
pub const PLANCK_J_S: f64 = 6.626_070_15e-34;

/// The speed of light in vacuum (m/s), exact in the SI.
pub const LIGHT_SPEED_M_S: f64 = 299_792_458.0;

/// The reflectance a surface has when none is given: a matte mid-grey (white paper is about 0.8,
/// machined aluminium 0.3–0.6 diffusely, black anodising about 0.05).
pub const DEFAULT_REFLECTANCE: f64 = 0.5;

/// What the radiometry needs of a sensor.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct SensorNoise {
    /// Quantum efficiency at the laser's wavelength, in `[0, 1]` ([`qe_at`]).
    pub qe: f64,
    /// Full-well capacity (electrons).
    pub full_well_e: f64,
    /// Read noise, RMS (electrons).
    pub read_noise_e: f64,
    /// Dark current (electrons per pixel per second).
    #[cfg_attr(feature = "serde", serde(default))]
    pub dark_current_e_per_s: f64,
}

impl SensorNoise {
    /// A sensor of quantum efficiency `qe`, full well (e⁻), read noise (e⁻ RMS) and dark current
    /// (e⁻/s).
    #[must_use]
    pub const fn new(
        qe: f64,
        full_well_e: f64,
        read_noise_e: f64,
        dark_current_e_per_s: f64,
    ) -> Self {
        Self {
            qe,
            full_well_e,
            read_noise_e,
            dark_current_e_per_s,
        }
    }
}

/// The quantum efficiency at `wavelength_nm`: `curve` (`[[nm, qe], …]`, wavelengths increasing)
/// interpolated linearly, held at its end values beyond its ends ([`curve_at`]); without a curve,
/// `peak_qe`.
#[must_use]
pub fn qe_at(peak_qe: Option<f64>, curve: Option<&[[f64; 2]]>, wavelength_nm: f64) -> Option<f64> {
    match curve.filter(|c| !c.is_empty()) {
        Some(curve) => curve_at(curve, wavelength_nm),
        None => peak_qe,
    }
}

/// A tabulated curve `[[x, y], …]` (`x` increasing; a spectral curve, a datasheet's polar plot)
/// at `x`: linear between its points, held at its end values beyond its ends; `None` for an
/// empty curve.
#[must_use]
pub fn curve_at(curve: &[[f64; 2]], x: f64) -> Option<f64> {
    let (first, last) = (*curve.first()?, curve[curve.len() - 1]);
    if x <= first[0] {
        return Some(first[1]);
    }
    if x >= last[0] {
        return Some(last[1]);
    }
    curve.windows(2).find_map(|w| {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        (x <= x1).then_some(y0 + (y1 - y0) * (x - x0) / (x1 - x0))
    })
}

/// The energy of one photon of `wavelength_m`, `h·c/λ` (J).
#[must_use]
pub fn photon_energy_j(wavelength_m: f64) -> f64 {
    PLANCK_J_S * LIGHT_SPEED_M_S / wavelength_m
}

/// A uniform line's power per unit length (W/m) on a flat surface square to its central ray at
/// `range_m` from the laser: `P / (2·b·tan θ)`, `θ` the fan's half-angle. A line laser with a
/// Powell lens spreads its power evenly along the line it draws on such a surface.
#[must_use]
pub fn line_density_w_per_m(power_w: f64, half_angle: f64, range_m: f64) -> f64 {
    power_w / (2.0 * range_m * libm::tan(half_angle))
}

/// The peak irradiance (W/m²) across a stripe with a Gaussian profile of `1/e²` radius `radius_m`
/// that carries `density_w_per_m` per unit length: `E₀ = λ·√(2/π) / w`, since
/// `∫ E₀·exp(−2x²/w²) dx = E₀·w·√(π/2)`.
#[must_use]
pub fn gaussian_peak_w_per_m2(density_w_per_m: f64, radius_m: f64) -> f64 {
    density_w_per_m * core::f64::consts::FRAC_2_PI.sqrt() / radius_m
}

/// The radiance (W/(m²·sr)) of a Lambertian surface of `reflectance` under `irradiance`:
/// `L = ρ·E/π`, the same in every direction.
#[must_use]
pub fn lambertian_radiance(reflectance: f64, irradiance: f64) -> f64 {
    reflectance * irradiance / core::f64::consts::PI
}

/// The solid angle (sr) a lens's entrance pupil of `diameter_m` subtends from a point at
/// `distance_m`, seen `cos_axis` off the lens's axis: `π·(D/2)²·cos θ / R²` (a pupil small
/// against the distance). `D = f/N`, so the collected power goes as `1/N²`.
#[must_use]
pub fn pupil_solid_angle_sr(diameter_m: f64, distance_m: f64, cos_axis: f64) -> f64 {
    let r = 0.5 * diameter_m;
    core::f64::consts::PI * r * r * cos_axis / (distance_m * distance_m)
}

/// The share of a Gaussian stripe's power (across the stripe) that falls in the pixel at its
/// peak, the stripe centred on the pixel and square to its edges: `erf(1/(√2·ω))`, `ω` the imaged
/// stripe's `1/e²` radius in pixels (`σ = ω/2`, the pixel `±½` px). It tends to 1 for a stripe
/// much thinner than a pixel and to `√(2/π)/ω` for a wide one.
#[must_use]
pub fn pixel_fraction(radius_px: f64) -> f64 {
    libm::erf(1.0 / (core::f64::consts::SQRT_2 * radius_px))
}

/// What a pixel collects in one exposure.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[non_exhaustive]
pub struct Signal {
    /// Photo-electrons from the laser (the signal).
    pub signal_e: f64,
    /// Dark electrons.
    pub dark_e: f64,
    /// The noise, RMS: shot noise of the signal and the dark electrons, and read noise,
    /// `√(S + D + r²)` (electrons).
    pub noise_e: f64,
    /// `S / noise`.
    pub snr: f64,
    /// Signal and dark electrons reach the full well.
    pub saturated: bool,
}

/// The electrons, noise and SNR of a pixel that receives `power_w` of light of `wavelength_m`
/// for `exposure_s`: `S = QE·Φ·t / (h·c/λ)`, `D = i_dark·t`, `σ = √(S + D + r²)`.
#[must_use]
pub fn signal(power_w: f64, wavelength_m: f64, exposure_s: f64, sensor: &SensorNoise) -> Signal {
    let signal_e = sensor.qe * power_w * exposure_s / photon_energy_j(wavelength_m);
    let dark_e = sensor.dark_current_e_per_s * exposure_s;
    let noise_e = (signal_e + dark_e + sensor.read_noise_e * sensor.read_noise_e).sqrt();
    Signal {
        signal_e,
        dark_e,
        noise_e,
        snr: signal_e / noise_e,
        saturated: signal_e + dark_e >= sensor.full_well_e,
    }
}

/// The signal (electrons) that gives `target_snr` over `dark_e` dark electrons and the sensor's
/// read noise: the positive root of `S² = SNR²·(S + D + r²)`.
#[must_use]
pub fn signal_for_snr(target_snr: f64, dark_e: f64, read_noise_e: f64) -> f64 {
    let k = target_snr * target_snr;
    0.5 * (k + (k * k + 4.0 * k * (dark_e + read_noise_e * read_noise_e)).sqrt())
}

/// The exposure (s) that gives `target_snr` to a pixel collecting `rate_e_per_s` signal electrons
/// per second, dark current included: the positive root of
/// `s²·t² − SNR²·(s + i)·t − SNR²·r² = 0`.
#[must_use]
pub fn exposure_for_snr(rate_e_per_s: f64, target_snr: f64, sensor: &SensorNoise) -> f64 {
    let k = target_snr * target_snr;
    let b = k * (rate_e_per_s + sensor.dark_current_e_per_s);
    let c = k * sensor.read_noise_e * sensor.read_noise_e;
    (b + (b * b + 4.0 * rate_e_per_s * rate_e_per_s * c).sqrt())
        / (2.0 * rate_e_per_s * rate_e_per_s)
}

/// The exposure (s) at which a pixel collecting `rate_e_per_s` signal electrons per second fills
/// its well, dark current included: `FW / (s + i)`.
#[must_use]
pub fn saturating_exposure_s(rate_e_per_s: f64, sensor: &SensorNoise) -> f64 {
    sensor.full_well_e / (rate_e_per_s + sensor.dark_current_e_per_s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SENSOR: SensorNoise = SensorNoise {
        qe: 0.6,
        full_well_e: 10_000.0,
        read_noise_e: 6.0,
        dark_current_e_per_s: 50.0,
    };

    #[test]
    fn qe_curve_interpolates_and_holds_its_ends() {
        let curve = [[400.0, 0.5], [500.0, 0.7], [700.0, 0.3]];
        assert_eq!(qe_at(Some(0.9), None, 532.0), Some(0.9));
        assert_eq!(qe_at(None, Some(&curve), 350.0), Some(0.5));
        assert_eq!(qe_at(None, Some(&curve), 800.0), Some(0.3));
        assert!((qe_at(None, Some(&curve), 450.0).unwrap() - 0.6).abs() < 1e-15);
        assert!((qe_at(None, Some(&curve), 600.0).unwrap() - 0.5).abs() < 1e-15);
        assert_eq!(qe_at(None, Some(&[]), 600.0), None);
    }

    #[test]
    fn a_curve_at_any_point() {
        // A reflectance curve, a single point, nothing.
        let curve = [[400.0, 0.2], [500.0, 0.4], [700.0, 0.42]];
        assert_eq!(curve_at(&curve, 300.0), Some(0.2));
        assert_eq!(curve_at(&curve, 900.0), Some(0.42));
        assert!((curve_at(&curve, 450.0).unwrap() - 0.3).abs() < 1e-15);
        assert!((curve_at(&curve, 600.0).unwrap() - 0.41).abs() < 1e-15);
        assert_eq!(curve_at(&[[1.0, 7.0]], -3.0), Some(7.0));
        assert_eq!(curve_at(&[], 1.0), None);
        assert_eq!(qe_at(None, Some(&curve), 450.0), curve_at(&curve, 450.0));
    }

    #[test]
    fn a_gaussian_profile_carries_its_line_density() {
        // Numerically integrate E₀·exp(−2x²/w²) across ±5w.
        let (density, w) = (3.0, 2e-4);
        let peak = gaussian_peak_w_per_m2(density, w);
        let n = 20_000;
        let dx = 10.0 * w / f64::from(n);
        let total: f64 = (0..n)
            .map(|i| {
                let x = -5.0 * w + (f64::from(i) + 0.5) * dx;
                peak * (-2.0 * x * x / (w * w)).exp() * dx
            })
            .sum();
        assert!((total / density - 1.0).abs() < 1e-9, "{total}");
    }

    #[test]
    fn the_pixel_fraction_tends_to_its_limits() {
        assert!((pixel_fraction(1e-3) - 1.0).abs() < 1e-15);
        let wide = 200.0;
        let limit = core::f64::consts::FRAC_2_PI.sqrt() / wide;
        assert!((pixel_fraction(wide) / limit - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_inverses_give_the_target() {
        let rate = 2.0e6;
        let t = exposure_for_snr(rate, 30.0, &SENSOR);
        let s = signal(rate * photon_energy_j(5e-7) / SENSOR.qe, 5e-7, t, &SENSOR);
        assert!((s.snr / 30.0 - 1.0).abs() < 1e-12, "{}", s.snr);
        let need = signal_for_snr(30.0, s.dark_e, SENSOR.read_noise_e);
        assert!((need / s.signal_e - 1.0).abs() < 1e-12);
        let t_sat = saturating_exposure_s(rate, &SENSOR);
        let full = signal(
            rate * photon_energy_j(5e-7) / SENSOR.qe,
            5e-7,
            t_sat,
            &SENSOR,
        );
        assert!(((full.signal_e + full.dark_e) / SENSOR.full_well_e - 1.0).abs() < 1e-12);
    }
}
