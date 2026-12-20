//! The camera equation in plain numbers (ADR 0013, B7): the irradiance on a sensor per unit
//! radiance of the scene, and the electrons a pixel collects, without a camera model. etendue's
//! `etendue-core::photometry` computes the geometry from its physical camera (the exit pupil, the
//! sensor point, a tilted sensor's normal) and hands it here.
//!
//! Through a lossless lens radiance is conserved along a ray, so a sensor point sees the exit
//! pupil, of diameter `D′` at distance `ρ`, filled with the scene's radiance along its chief ray.
//! A pupil small against its distance gives
//!
//! ```text
//! E / L = π (D′/2)² · cos θ_p / ρ² · cos θ_s,
//! ```
//!
//! `θ_p` the chief ray's angle to the lens axis (the pupil's normal) and `θ_s` its angle to the
//! sensor's normal ([`sensor_irradiance_per_radiance`]). On the axis of an untilted sensor
//! `ρ / D′` is the working f-number `N_w = N (1 + m/m_p)` (the lens model's, `etendue-optics`),
//! and `E/L = π/(4 N_w²)` ([`paraxial_irradiance_per_radiance`], times `cos τ` for a sensor tilted
//! `τ`). Off the axis of an untilted sensor the ratio to the axis is `cos⁴θ′`, `θ′` the image-side
//! field angle, `tan θ′ = tan θ / m_p` ([`relative_illumination`]): a thin lens (`m_p = 1`) falls
//! off as `cos⁴` of the object-side angle, a retrofocus lens less (calib-light's camera equation
//! takes the thin lens: 2.8 % more electrons at f = 8 mm, focus 0.15 m, target 0.20 m, ADR 0013).
//!
//! A pixel of pitch `p` behind a lens of transmission `T` collects `Φ = T (E/L) L p²` and over one
//! second `QE · Φ / (h c / λ)` electrons ([`electrons_per_radiance_s`]).

use super::signal::{photon_energy_j, pupil_solid_angle_sr};

/// `E/L` (sr) at a sensor point whose chief ray runs `distance_m` to the centre of an exit pupil
/// of `exit_pupil_diameter_m`, `cos_pupil` off the lens axis and `cos_sensor` off the sensor's
/// normal (module docs); 0 when either cosine is not positive.
#[must_use]
pub fn sensor_irradiance_per_radiance(
    exit_pupil_diameter_m: f64,
    distance_m: f64,
    cos_pupil: f64,
    cos_sensor: f64,
) -> f64 {
    if !(cos_pupil > 0.0 && cos_sensor > 0.0) {
        return 0.0;
    }
    pupil_solid_angle_sr(exit_pupil_diameter_m, distance_m, cos_pupil) * cos_sensor
}

/// `E/L = π/(4 N_w²) · cos τ` (sr): the axis of a sensor tilted `τ` (`cos_tilt`) behind a lens of
/// working f-number `working_f_number` (module docs).
#[must_use]
pub fn paraxial_irradiance_per_radiance(working_f_number: f64, cos_tilt: f64) -> f64 {
    core::f64::consts::PI / (4.0 * working_f_number * working_f_number) * cos_tilt
}

/// The relative illumination of an untilted sensor at the object-side field angle whose tangent
/// is `tan_field`, behind a lens of pupil magnification `pupil_magnification`: `cos⁴θ′`,
/// `tan θ′ = tan θ / m_p` (module docs).
#[must_use]
pub fn relative_illumination(tan_field: f64, pupil_magnification: f64) -> f64 {
    let t = tan_field / pupil_magnification;
    let c2 = 1.0 / (1.0 + t * t);
    c2 * c2
}

/// The electrons per second a pixel of `pixel_pitch_m` and quantum efficiency `qe` collects per
/// unit radiance (W/(m²·sr)) of the scene at `wavelength_m`, where the sensor has
/// `irradiance_per_radiance_sr` (the functions above) behind a lens of transmission
/// `lens_transmission`: `QE · T · (E/L) · p² / (h c / λ)`. Dark current is not included.
#[must_use]
pub fn electrons_per_radiance_s(
    irradiance_per_radiance_sr: f64,
    pixel_pitch_m: f64,
    lens_transmission: f64,
    qe: f64,
    wavelength_m: f64,
) -> f64 {
    let power_w = lens_transmission * irradiance_per_radiance_sr * pixel_pitch_m * pixel_pitch_m;
    qe * power_w / photon_energy_j(wavelength_m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_the_axis_the_paraxial_form() {
        // Pupil D′ = 4 mm at 22 mm: N_w = 5.5.
        let full = sensor_irradiance_per_radiance(4e-3, 22e-3, 1.0, 1.0);
        let paraxial = paraxial_irradiance_per_radiance(5.5, 1.0);
        assert!(
            (full / paraxial - 1.0).abs() < 1e-14,
            "{full} vs {paraxial}"
        );
        assert_eq!(sensor_irradiance_per_radiance(4e-3, 22e-3, 0.0, 1.0), 0.0);
        assert_eq!(sensor_irradiance_per_radiance(4e-3, 22e-3, 1.0, -0.1), 0.0);
    }

    #[test]
    fn off_the_axis_the_cos4_law() {
        // An untilted sensor: ρ = z/cos θ′, both obliquities cos θ′.
        let (d, z) = (4e-3, 22e-3);
        let axis = sensor_irradiance_per_radiance(d, z, 1.0, 1.0);
        for (tan_field, m_p) in [(0.3_f64, 1.0_f64), (0.6, 1.0), (0.6, 1.8)] {
            let c = 1.0 / (1.0 + (tan_field / m_p).powi(2)).sqrt();
            let off = sensor_irradiance_per_radiance(d, z / c, c, c);
            let ratio = relative_illumination(tan_field, m_p);
            assert!((off / axis - ratio).abs() < 1e-14, "{tan_field}, {m_p}");
        }
        // A retrofocus lens falls off less.
        assert!(relative_illumination(0.6, 1.8) > relative_illumination(0.6, 1.0));
    }

    #[test]
    fn electrons_by_hand() {
        // 1 W/(m²·sr), E/L = 0.026 sr, T 0.9, 3.45 µm pixels, QE 0.6 at 532 nm:
        // 0.6 · 0.9 · 0.026 · (3.45e-6)² / (h c / 532 nm) electrons per second.
        let e = electrons_per_radiance_s(0.026, 3.45e-6, 0.9, 0.6, 532e-9);
        let photon = 6.626_070_15e-34 * 299_792_458.0 / 532e-9;
        let expected = 0.6 * 0.9 * 0.026 * 3.45e-6 * 3.45e-6 / photon;
        assert!((e / expected - 1.0).abs() < 1e-14, "{e} vs {expected}");
    }
}
