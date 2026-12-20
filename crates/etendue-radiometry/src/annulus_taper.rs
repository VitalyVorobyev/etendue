//! A Lambertian annulus with soft edges (P27): the light table whose radiance rolls off towards
//! its edges instead of ending at them.
//!
//! The radiance is `L · t(r)` between radii `a < b`. Over a width `w_in` from the inner edge and
//! `w_out` from the outer one, `t` rises from 0 at the edge to 1 as a raised cosine,
//! `t = (1 − cos(π d / w)) / 2` at the distance `d ≤ w` from the edge; between the ramps `t = 1`.
//! The ramps do not overlap: `w_in + w_out ≤ b − a`.
//!
//! **Power.** `P = π L · 2π ∫ t(r) r dr`. A ramp of width `w` weighs half its width, and its
//! first moment is closed too (`∫₀ʷ u cos(πu/w) du = −2w²/π²`), so the ring emits as a uniform
//! one of the area
//!
//! ```text
//! A_eff = π(b² − a²) − π w_in (a + w_in (1/2 − 2/π²)) − π w_out (b − w_out (1/2 − 2/π²)).
//! ```
//!
//! **Irradiance.** The ring is a stack of thin uniform rings, each a difference of two discs:
//! `E = ∫ t(R) dE_disc(R)`. By parts, with `t = 0` at both edges and `1` between the ramps,
//!
//! ```text
//! E = ⟨E_disc⟩_outer − ⟨E_disc⟩_inner,   ⟨E_disc⟩ = ∫₀ʷ (π / 2w) sin(π d / w) · E_disc(R(d)) dd,
//! ```
//!
//! the disc's irradiance ([`disc_irradiance`]) averaged over each ramp with the ramp's slope as
//! the weight (which integrates to 1). A ramp of zero width is the disc at the edge itself, so
//! hard edges give back [`super::annulus::annulus_irradiance`]'s two terms. The average is a Gauss–Legendre
//! quadrature on 16 panels of eight nodes; the integrand is analytic above the ring's
//! plane, and the tests check it against a two-dimensional quadrature of
//! `E = ∫ L t cos θ cos θ' / d² dA`.
//!
//! The sine is `libm`'s, so the result is the same bits natively and in wasm (G0.1's rule).

use core::f64::consts::PI;

use super::annulus::disc_irradiance;

/// `1/2 − 2/π²`: what a ramp of width `w` takes from the ring's area is `π w (r_edge ± w k)`
/// with this `k`, `+` at the inner edge and `−` at the outer one (module docs).
const RAMP_MOMENT: f64 = 0.5 - 2.0 / (PI * PI);

/// Panels of the ramp quadrature: the disc's irradiance varies over a ramp on the scale of the
/// height above the ring, so panels narrower than the lowest height in use keep it at rounding.
const PANELS: usize = 16;

/// Eight-point Gauss–Legendre nodes on `[-1, 1]` (positive half) and their weights.
pub(crate) const GL8: [(f64, f64); 4] = [
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_48),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];

/// The relative radiance `t ∈ [0, 1]` at radius `r_m` of a ring between `inner_m < outer_m` with
/// ramps of `taper_m = [w_in, w_out]` (module docs); `0` outside the ring.
#[must_use]
pub fn taper_profile(inner_m: f64, outer_m: f64, taper_m: [f64; 2], r_m: f64) -> f64 {
    if !(inner_m..=outer_m).contains(&r_m) {
        return 0.0;
    }
    raised_cosine_ramp(r_m - inner_m, taper_m[0]) * raised_cosine_ramp(outer_m - r_m, taper_m[1])
}

/// The raised-cosine ramp behind [`taper_profile`]: `(1 − cos(π d / w)) / 2` at the distance
/// `d_m` from an edge into a ramp of width `width_m`, `0` at and before the edge (`d ≤ 0`), `1`
/// from `d = w` on, and `1` everywhere for a hard edge (`w ≤ 0`).
#[must_use]
pub fn raised_cosine_ramp(d_m: f64, width_m: f64) -> f64 {
    if width_m <= 0.0 || d_m >= width_m {
        1.0
    } else if d_m <= 0.0 {
        0.0
    } else {
        0.5 * (1.0 - libm::cos(PI * d_m / width_m))
    }
}

/// The area (m²) of the uniform ring that emits what the tapered one does at the same radiance:
/// `2π ∫ t(r) r dr` (module docs). With no taper, `π(b² − a²)`.
#[must_use]
pub fn tapered_annulus_area(inner_m: f64, outer_m: f64, taper_m: [f64; 2]) -> f64 {
    let [w_in, w_out] = taper_m;
    PI * (outer_m * outer_m - inner_m * inner_m)
        - PI * w_in * (inner_m + w_in * RAMP_MOMENT)
        - PI * w_out * (outer_m - w_out * RAMP_MOMENT)
}

/// The radiance (W/(m²·sr)) of the untapered part of a soft-edged Lambertian annulus that emits
/// `power_w` in all: `P / (π · A_eff)`.
#[must_use]
pub fn tapered_annulus_radiance(
    power_w: f64,
    inner_m: f64,
    outer_m: f64,
    taper_m: [f64; 2],
) -> f64 {
    power_w / (PI * tapered_annulus_area(inner_m, outer_m, taper_m))
}

/// `disc(R)`, the irradiance of a uniform disc of radius `R`, averaged over a ramp that starts at
/// `edge_m` and runs `width_m` in the direction `sign` (`+1` outwards, `−1` inwards), weighted by
/// the ramp's slope; `disc(edge_m)` for a hard edge. The parallel element here and the tilted one
/// (`tilted`) share it.
pub(crate) fn ramp_mean_by(edge_m: f64, width_m: f64, sign: f64, disc: &dyn Fn(f64) -> f64) -> f64 {
    if width_m <= 0.0 {
        return disc(edge_m);
    }
    let panel = width_m / PANELS as f64;
    let mut sum = 0.0;
    for k in 0..PANELS {
        let mid = (k as f64 + 0.5) * panel;
        for (x, w) in GL8 {
            for s in [-1.0, 1.0] {
                let d = mid + s * x * 0.5 * panel;
                let slope = 0.5 * PI / width_m * libm::sin(PI * d / width_m);
                sum += w * slope * disc(edge_m + sign * d);
            }
        }
    }
    sum * 0.5 * panel
}

/// The irradiance (W/m²) a soft-edged Lambertian annulus of flat-part `radiance` puts on a
/// surface element parallel to it at `height_m` above its plane and `offset_m` from its axis
/// (module docs). `0` at `height_m ≤ 0`.
#[must_use]
pub fn tapered_annulus_irradiance(
    radiance: f64,
    inner_m: f64,
    outer_m: f64,
    taper_m: [f64; 2],
    height_m: f64,
    offset_m: f64,
) -> f64 {
    if height_m <= 0.0 {
        return 0.0;
    }
    let disc = |radius: f64| disc_irradiance(radiance, radius, height_m, offset_m);
    ramp_mean_by(outer_m, taper_m[1], -1.0, &disc) - ramp_mean_by(inner_m, taper_m[0], 1.0, &disc)
}

#[cfg(test)]
mod tests {
    use super::super::annulus::{annulus_irradiance, annulus_radiance};
    use super::*;

    /// `E = L ∫ t h² / d⁴ dA` over the ring, by the midpoint rule on a polar grid.
    fn quadrature(l: f64, a: f64, b: f64, taper: [f64; 2], h: f64, rho: f64) -> f64 {
        let (nr, nphi) = (2000, 3000);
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
            e += taper_profile(a, b, taper, r) * ring * r * dr * dphi;
        }
        l * e
    }

    #[test]
    fn hard_edges_are_the_uniform_ring_bit_for_bit() {
        let (a, b) = (0.125, 0.35);
        assert_eq!(
            tapered_annulus_radiance(40.0, a, b, [0.0, 0.0]).to_bits(),
            annulus_radiance(40.0, a, b).to_bits()
        );
        for h in [0.05, 0.175, 0.3] {
            for rho in [0.0, 0.131, 0.5] {
                assert_eq!(
                    tapered_annulus_irradiance(3.0, a, b, [0.0, 0.0], h, rho).to_bits(),
                    annulus_irradiance(3.0, a, b, h, rho).to_bits()
                );
            }
        }
    }

    #[test]
    fn the_area_is_the_profiles_integral() {
        for (a, b, taper) in [
            (0.09, 0.35, [0.1, 0.1]),
            (0.0, 0.3, [0.0, 0.3]),
            (0.125, 0.35, [0.06, 0.0]),
            (0.09, 0.35, [0.13, 0.13]),
        ] {
            let n = 200_000;
            let dr = (b - a) / f64::from(n);
            let numeric: f64 = (0..n)
                .map(|i| {
                    let r = a + (f64::from(i) + 0.5) * dr;
                    2.0 * PI * r * taper_profile(a, b, taper, r) * dr
                })
                .sum();
            let closed = tapered_annulus_area(a, b, taper);
            assert!(
                (closed / numeric - 1.0).abs() < 1e-9,
                "{closed} vs {numeric}"
            );
        }
    }

    #[test]
    fn the_irradiance_matches_a_quadrature() {
        // The station's table (r 90–350 mm, 100 mm ramps) and two lopsided ones.
        for (a, b, taper) in [
            (0.09, 0.35, [0.1, 0.1]),
            (0.125, 0.35, [0.0, 0.06]),
            (0.0, 0.25, [0.0, 0.25]),
        ] {
            for h in [0.05, 0.175, 0.3] {
                for rho in [0.0, 0.07, 0.131, 0.25, 0.5] {
                    let closed = tapered_annulus_irradiance(3.0, a, b, taper, h, rho);
                    let numeric = quadrature(3.0, a, b, taper, h, rho);
                    assert!(
                        (closed / numeric - 1.0).abs() < 1e-5,
                        "{a}–{b} {taper:?} h {h} ρ {rho}: {closed} vs {numeric}"
                    );
                }
            }
        }
    }

    #[test]
    fn soft_edges_dim_the_ring_at_equal_radiance_and_keep_its_power() {
        let (a, b, taper) = (0.09, 0.35, [0.1, 0.1]);
        let hard = annulus_irradiance(1.0, a, b, 0.15, 0.0);
        let soft = tapered_annulus_irradiance(1.0, a, b, taper, 0.15, 0.0);
        assert!(soft < hard && soft > 0.5 * hard, "{soft} vs {hard}");
        let l = tapered_annulus_radiance(7.0, a, b, taper);
        assert!((PI * l * tapered_annulus_area(a, b, taper) / 7.0 - 1.0).abs() < 1e-15);
        // calib-light's table: 9.870894391223953 W/(m²·sr) emits 6.85849631993238 W (its export,
        // a 1 mm midpoint rule).
        let p = PI * 9.870_894_391_223_953 * tapered_annulus_area(a, b, taper);
        assert!((p / 6.858_496_319_932_38 - 1.0).abs() < 1e-5, "{p}");
    }
}
