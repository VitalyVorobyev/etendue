//! A flat Lambertian annulus (the light table, P24): its radiance from its power, and the
//! irradiance it puts on a surface element parallel to it.
//!
//! The annulus lies in a plane, centred on an axis, between radii `a < b`, and emits radiance `L`
//! (W/(m²·sr)) the same in every direction into one side. A surface element faces it, parallel to
//! its plane, at height `h` above it and lateral offset `ρ` from its axis.
//!
//! A Lambertian disc of radius `R` gives that element the irradiance (the configuration factor of
//! a parallel disc times `πL`)
//!
//! ```text
//! E_disc(R) = (πL/2) · (1 − (h² + ρ² − R²) / √((h² + ρ² + R²)² − 4R²ρ²)),
//! ```
//!
//! which on the axis (`ρ = 0`) is `πL · R²/(R² + h²)`. An annulus is a disc of radius `b` less one
//! of radius `a`: `E = E_disc(b) − E_disc(a)`, on the axis `πL·(b²/(b² + h²) − a²/(a² + h²))`.
//! The tests check both against a numerical quadrature of `E = L ∫ cos θ cos θ' / d² dA`.

use core::f64::consts::PI;

/// The radiance (W/(m²·sr)) of a Lambertian annulus between radii `inner_m < outer_m` that emits
/// `power_w` into one side: `P / (π · π(b² − a²))`, since a Lambertian emitter of area `A` and
/// radiance `L` emits `πLA`.
#[must_use]
pub fn annulus_radiance(power_w: f64, inner_m: f64, outer_m: f64) -> f64 {
    power_w / (PI * PI * (outer_m * outer_m - inner_m * inner_m))
}

/// Strip height (metres) and radial offset (metres) of the recessed LED ring inside an
/// `IndirectAnnular` reflector station (etendue-scene's `LightShape`).
/// Kept in sync with `etendue_blender::shapes::indirect_annular_led_band`.
pub const INDIRECT_LED_BAND_OFFSET_M: f64 = 0.008;
/// The LED band's height (metres); see [`INDIRECT_LED_BAND_OFFSET_M`].
pub const INDIRECT_LED_BAND_HEIGHT_M: f64 = 0.012;

/// Total emitting area (m²) of the recessed LED band inside an indirect annular station.
#[must_use]
pub fn indirect_annular_led_area(inner_m: f64, outer_m: f64) -> f64 {
    let r_led = (inner_m + INDIRECT_LED_BAND_OFFSET_M).min(0.5 * (inner_m + outer_m));
    2.0 * PI * r_led * INDIRECT_LED_BAND_HEIGHT_M
}

/// Mean Lambertian radiance (W/(m²·sr)) of the recessed LED band inside an indirect annular
/// station emitting total radiant power `power_w`.
#[must_use]
pub fn indirect_annular_radiance(power_w: f64, inner_m: f64, outer_m: f64) -> f64 {
    power_w / (PI * indirect_annular_led_area(inner_m, outer_m))
}

/// The irradiance (W/m²) a Lambertian disc of `radius_m` and `radiance` puts on a surface element
/// parallel to it at `height_m` above its plane and `offset_m` from its axis (module docs). `0`
/// at `height_m ≤ 0`: in the disc's plane the element sees it edge on, and behind it the disc,
/// which emits into one side only, sends it nothing.
#[must_use]
pub fn disc_irradiance(radiance: f64, radius_m: f64, height_m: f64, offset_m: f64) -> f64 {
    if height_m <= 0.0 {
        return 0.0;
    }
    let (r2, h2, p2) = (
        radius_m * radius_m,
        height_m * height_m,
        offset_m * offset_m,
    );
    let s = h2 + p2 + r2;
    let root = (s * s - 4.0 * r2 * p2).sqrt();
    0.5 * PI * radiance * (1.0 - (h2 + p2 - r2) / root)
}

/// The irradiance (W/m²) a Lambertian annulus between radii `inner_m < outer_m` of `radiance` puts
/// on a surface element parallel to it at `height_m` above its plane and `offset_m` from its axis:
/// the disc of the outer radius less the disc of the inner one.
#[must_use]
pub fn annulus_irradiance(
    radiance: f64,
    inner_m: f64,
    outer_m: f64,
    height_m: f64,
    offset_m: f64,
) -> f64 {
    disc_irradiance(radiance, outer_m, height_m, offset_m)
        - disc_irradiance(radiance, inner_m, height_m, offset_m)
}

/// [`annulus_irradiance`] on the axis: `πL·(b²/(b² + h²) − a²/(a² + h²))`; `0` at
/// `height_m ≤ 0`.
#[must_use]
pub fn annulus_irradiance_on_axis(radiance: f64, inner_m: f64, outer_m: f64, height_m: f64) -> f64 {
    if height_m <= 0.0 {
        return 0.0;
    }
    let h2 = height_m * height_m;
    let (a2, b2) = (inner_m * inner_m, outer_m * outer_m);
    PI * radiance * (b2 / (b2 + h2) - a2 / (a2 + h2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `E = L ∫ cos θ cos θ' / d² dA = L ∫ h² / d⁴ dA` over the annulus, by the midpoint rule on a
    /// polar grid centred on the annulus's axis.
    fn quadrature(radiance: f64, a: f64, b: f64, h: f64, rho: f64) -> f64 {
        let (nr, nphi) = (1500, 3000);
        let (dr, dphi) = ((b - a) / f64::from(nr), 2.0 * PI / f64::from(nphi));
        let mut e = 0.0;
        for i in 0..nr {
            let r = a + (f64::from(i) + 0.5) * dr;
            let mut ring = 0.0;
            for j in 0..nphi {
                let phi = (f64::from(j) + 0.5) * dphi;
                let (x, y) = (r * phi.cos() - rho, r * phi.sin());
                let d2 = h * h + x * x + y * y;
                ring += h * h / (d2 * d2);
            }
            e += ring * r * dr * dphi;
        }
        radiance * e
    }

    #[test]
    fn the_disc_reduces_to_its_on_axis_form() {
        for (r, h) in [(0.35, 0.05), (0.125, 0.3), (1.0, 1.0)] {
            let off = disc_irradiance(2.0, r, h, 0.0);
            let on = 2.0 * PI * r * r / (r * r + h * h);
            assert!((off / on - 1.0).abs() < 1e-14, "{off} vs {on}");
        }
        let (a, b) = (0.125, 0.35);
        for h in [0.05, 0.175, 0.3] {
            let e = annulus_irradiance(1.0, a, b, h, 0.0);
            assert!((e / annulus_irradiance_on_axis(1.0, a, b, h) - 1.0).abs() < 1e-13);
        }
    }

    #[test]
    fn nothing_reaches_the_plane_of_the_disc_or_behind_it() {
        for h in [0.0, -0.1] {
            assert_eq!(disc_irradiance(1.0, 0.35, h, 0.0), 0.0);
            assert_eq!(disc_irradiance(1.0, 0.35, h, 0.2), 0.0);
            assert_eq!(annulus_irradiance(1.0, 0.125, 0.35, h, 0.2), 0.0);
            assert_eq!(annulus_irradiance_on_axis(1.0, 0.125, 0.35, h), 0.0);
        }
    }

    #[test]
    fn the_light_table_on_its_axis() {
        // The P24 table, r 125–350 mm: E/(πL) at 50, 175 and 300 mm.
        let expected = [(0.05, 0.118), (0.175, 0.462), (0.3, 0.429)];
        for (h, ratio) in expected {
            let e = annulus_irradiance_on_axis(1.0, 0.125, 0.35, h) / PI;
            assert!((e - ratio).abs() < 5e-4, "h {h}: {e}");
        }
    }

    #[test]
    fn the_closed_form_matches_a_quadrature() {
        let (a, b, l) = (0.125, 0.35, 3.0);
        for h in [0.05, 0.175, 0.3] {
            for rho in [0.0, 0.131, 0.25, 0.5] {
                let closed = annulus_irradiance(l, a, b, h, rho);
                let numeric = quadrature(l, a, b, h, rho);
                assert!(
                    (closed / numeric - 1.0).abs() < 1e-5,
                    "h {h}, ρ {rho}: closed {closed}, quadrature {numeric}"
                );
            }
        }
    }

    #[test]
    fn the_radiance_gives_back_the_power() {
        // P = π L A.
        let (p, a, b) = (40.0, 0.125, 0.35);
        let l = annulus_radiance(p, a, b);
        assert!((PI * l * PI * (b * b - a * a) / p - 1.0).abs() < 1e-15);
    }
}
