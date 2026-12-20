//! Point sources and LEDs: the cosine-power beam of a datasheet's full width at half maximum, a
//! point's irradiance on a surface element (ADR 0013, C5).
//!
//! An LED of radiant power `Φ` emitting into the hemisphere about its axis with the
//! cosine-power law has the intensity
//!
//! ```text
//! I(θ) = (m + 1)/(2π) · Φ · cosᵐθ   (W/sr, θ ≤ 90°; 0 behind),
//! ```
//!
//! normalised so that `∫ I dω = Φ` over the hemisphere. Its full width at half maximum gives
//! `cosᵐ(FWHM/2) = ½`, `m = −ln 2 / ln cos(FWHM/2)` ([`cosine_power_exponent`]): `m = 1` (a
//! Lambertian emitter) at 120°. **One clamp policy**: the FWHM is held to
//! [`COSINE_POWER_FWHM_RANGE_RAD`], 1° to 179.9° (`m` from about 0 to 91 000), as calib-light's
//! `BeamProfile::cosine_exponent` holds it.
//!
//! A point source of intensity `I` towards a surface element at distance `d` gives it
//! `E = I · cos θᵣ / d²`, `θᵣ` the element's angle to the source, zero when the source is behind
//! the element's plane ([`point_irradiance`]); an LED's is [`cosine_power_irradiance`].
//! Transcendentals are `libm`'s (wasm parity).

use core::f64::consts::PI;

use nalgebra::{Point3, Vector3};

/// The full widths at half maximum (radians) [`cosine_power_exponent`] holds a beam to: 1° and
/// 179.9°.
pub const COSINE_POWER_FWHM_RANGE_RAD: [f64; 2] = [PI / 180.0, 179.9 * PI / 180.0];

/// The cosine-power exponent `m` of a beam of full width at half maximum `fwhm_rad`, held to
/// [`COSINE_POWER_FWHM_RANGE_RAD`]: `m = −ln 2 / ln cos(FWHM/2)` (module docs).
#[must_use]
pub fn cosine_power_exponent(fwhm_rad: f64) -> f64 {
    let [lo, hi] = COSINE_POWER_FWHM_RANGE_RAD;
    let fwhm = if fwhm_rad.is_nan() {
        hi
    } else {
        fwhm_rad.clamp(lo, hi)
    };
    -core::f64::consts::LN_2 / libm::log(libm::cos(0.5 * fwhm))
}

/// The radiant intensity (W/sr) at `cos_theta` from the axis of a cosine-power emitter of
/// `power_w` and exponent `exponent`: `(m + 1)/(2π) · Φ · cosᵐθ`, 0 behind it.
#[must_use]
pub fn cosine_power_intensity(power_w: f64, exponent: f64, cos_theta: f64) -> f64 {
    if cos_theta <= 0.0 {
        return 0.0;
    }
    (exponent + 1.0) / (2.0 * PI) * power_w * libm::pow(cos_theta.min(1.0), exponent)
}

/// The irradiance (W/m²) a point source of `intensity_w_per_sr` towards `p`, at `source`, puts
/// on a surface element at `p` of unit `normal`: `I cos θᵣ / d²`, 0 when the source is behind the
/// element's plane or on it.
#[must_use]
pub fn point_irradiance(
    intensity_w_per_sr: f64,
    source: &Point3<f64>,
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let d = source - p;
    let d2 = d.norm_squared();
    let cos_r = normal.dot(&d);
    if cos_r <= 0.0 || d2 <= 0.0 {
        return 0.0;
    }
    intensity_w_per_sr * cos_r / (d2 * d2.sqrt())
}

/// The irradiance (W/m²) a cosine-power LED of `power_w` and `exponent` at `source`, its unit
/// `axis` pointing into the hemisphere it lights, puts on a surface element at `p` of unit
/// `normal` (module docs).
#[must_use]
pub fn cosine_power_irradiance(
    power_w: f64,
    exponent: f64,
    source: &Point3<f64>,
    axis: &Vector3<f64>,
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let d = p - source;
    let len = d.norm();
    if len <= 0.0 {
        return 0.0;
    }
    let intensity = cosine_power_intensity(power_w, exponent, axis.dot(&d) / len);
    point_irradiance(intensity, source, p, normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exponent_of_a_width() {
        // Lambertian at 120°; at the half width the intensity is half the peak.
        assert!((cosine_power_exponent(120f64.to_radians()) - 1.0).abs() < 1e-12);
        for deg in [10.0_f64, 30.0, 60.0, 150.0] {
            let m = cosine_power_exponent(deg.to_radians());
            let half = cosine_power_intensity(1.0, m, (0.5 * deg).to_radians().cos());
            let peak = cosine_power_intensity(1.0, m, 1.0);
            assert!((half / peak - 0.5).abs() < 1e-12, "{deg}°");
        }
        // The clamp: below 1° as 1°, beyond 179.9° as 179.9°.
        let [lo, hi] = COSINE_POWER_FWHM_RANGE_RAD;
        assert_eq!(cosine_power_exponent(0.0), cosine_power_exponent(lo));
        assert_eq!(cosine_power_exponent(4.0), cosine_power_exponent(hi));
        assert!(cosine_power_exponent(hi) > 0.0 && cosine_power_exponent(lo) < 1e5);
    }

    #[test]
    fn the_beam_carries_its_power() {
        // ∫ I dω over the hemisphere = Φ, and all of it lands on an infinite plane facing it.
        for m in [1.0, 4.3, 40.0] {
            let n = 100_000;
            let mut sum = 0.0;
            for i in 0..n {
                let t = (f64::from(i) + 0.5) / f64::from(n) * core::f64::consts::FRAC_PI_2;
                sum += cosine_power_intensity(3.0, m, t.cos()) * t.sin();
            }
            let total = sum * 2.0 * PI * core::f64::consts::FRAC_PI_2 / f64::from(n);
            assert!((total / 3.0 - 1.0).abs() < 1e-8, "m {m}: {total}");
        }
        // On the plane z = −h below an LED pointing down: ∫ E dA over r < R by rings, with
        // E = I(θ) cos θ / d² and cos θ = h/d, approaches Φ (m = 6, R = 50 h: the tail is
        // cos^(m+1) θ at the edge, below 1e-10).
        let (m, h) = (6.0, 0.2);
        let (rings, r_max) = (200_000, 50.0 * h);
        let src = Point3::new(0.0, 0.0, h);
        let mut sum = 0.0;
        for i in 0..rings {
            let r = (f64::from(i) + 0.5) / f64::from(rings) * r_max;
            let e = cosine_power_irradiance(
                2.0,
                m,
                &src,
                &-Vector3::z(),
                &Point3::new(r, 0.0, 0.0),
                &Vector3::z(),
            );
            sum += e * 2.0 * PI * r * r_max / f64::from(rings);
        }
        assert!((sum / 2.0 - 1.0).abs() < 1e-6, "{sum}");
    }

    #[test]
    fn a_point_on_an_element() {
        let src = Point3::new(0.0, 0.0, 1.0);
        let p = Point3::origin();
        // Inverse square and the receiver's cosine.
        assert!((point_irradiance(2.0, &src, &p, &Vector3::z()) - 2.0).abs() < 1e-15);
        let t = 60f64.to_radians();
        let tilted = Vector3::new(t.sin(), 0.0, t.cos());
        assert!((point_irradiance(2.0, &src, &p, &tilted) - 1.0).abs() < 1e-15);
        let far = Point3::new(0.0, 0.0, 2.0);
        assert!((point_irradiance(2.0, &far, &p, &Vector3::z()) - 0.5).abs() < 1e-15);
        // Behind or in the element's plane: nothing.
        assert_eq!(point_irradiance(2.0, &src, &p, &-Vector3::z()), 0.0);
        assert_eq!(point_irradiance(2.0, &src, &p, &Vector3::x()), 0.0);
        // An LED does not light what is behind it.
        let up = Vector3::z();
        assert_eq!(
            cosine_power_irradiance(1.0, 1.0, &src, &up, &p, &Vector3::z()),
            0.0
        );
    }
}
