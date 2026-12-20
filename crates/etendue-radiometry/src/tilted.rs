//! A Lambertian disc, annulus or soft-edged annulus on a surface element of **any** orientation:
//! the exact irradiance, with the part of the ring below the element's horizon cut off (ADR 0013,
//! C1).
//!
//! The ring lies in its frame's `z = 0` plane, centred on the origin, and emits radiance `L` into
//! `+z`. The element sits at `p` (`p.z = h > 0`) with the unit normal `n`; only the part of the
//! ring in front of it, `n·(s − p) ≥ 0`, lights it. [`super::annulus`] and
//! [`super::annulus_taper`] take the element parallel to the ring (`n = −z`); these functions
//! take its true normal, and give back those results bit for bit when `n` is exactly `−z`.
//!
//! # Lambert's contour around a circle
//!
//! For a uniform Lambertian region `D` wholly in front of the element, Stokes's theorem turns the
//! cosine-weighted solid angle into a contour integral (Lambert's polygon formula is its
//! straight-edged case):
//!
//! ```text
//! E / L = −½ ∮_∂D n·(r × dr) / |r|²,   r = s − p,   ∂D counter-clockwise seen from +z.
//! ```
//!
//! Turn the frame about `z` so that `p = (ρ, 0, h)`, with `n = (n_u, n_v, n_z)` in it. On the
//! circle `s = R(cos φ, sin φ, 0)`,
//!
//! ```text
//! n·(r × dr)/|r|² = R [h (n_u cos φ + n_v sin φ) + n_z (R − ρ cos φ)] / (A − B cos φ) dφ,
//! A = R² + ρ² + h²,   B = 2Rρ,   S = √(A² − B²) = √(((R − ρ)² + h²)((R + ρ)² + h²)).
//! ```
//!
//! Over the whole circle the `sin φ` term vanishes, `∮ dφ/(A − B cos φ) = 2π/S` and
//! `∮ cos φ dφ/(A − B cos φ) = 2πB/(S(A + S))`, so
//!
//! ```text
//! E = (−n_z) · E_∥(R, h, ρ) − 2π L R² ρ h n_u / (S (A + S)),
//! ```
//!
//! `E_∥` the parallel element's closed form ([`disc_irradiance`]); the second term is the tilt's,
//! zero on the axis and for a level element.
//!
//! **The horizon.** The element's plane meets the ring's plane in the line `n_u x + n_v y = c`,
//! `c = n_u ρ + n_z h` (in the turned frame); the side `≥ c` is in front. With `m = √(n_u² + n_v²)`
//! the disc is wholly in front when `c ≤ −Rm`, wholly behind when `c ≥ Rm`, and otherwise cut by
//! a chord: the region is the arc `φ ∈ [ψ − α, ψ + α]` (`ψ = atan2(n_v, n_u)`,
//! `α = acos(c/(mR))`) closed by the chord back to its start. The arc integrals are closed:
//!
//! ```text
//! ∫ dφ/(A − B cos φ)       = θ(φ)/S,   θ(φ) = φ + 2 atan2((A + B − S) sin φ, (A + B + S) − (A + B − S) cos φ),
//! ∫ cos φ dφ/(A − B cos φ) = (A θ(φ)/S − φ)/B,
//! ∫ sin φ dφ/(A − B cos φ) = ln(A − B cos φ)/B,
//! ```
//!
//! `θ` continuous and increasing (the eccentric-anomaly substitution, written without branch
//! cuts), and the cosine's integral written without the cancellation at small `B`. The chord lies
//! in the element's own plane, so it adds `±γ`, the angle it subtends at `p` (the polygon
//! formula's term for one edge).
//!
//! **An annulus** is the outer disc less the inner one, the horizon cut included (the cut is
//! pointwise, so the difference is exact). **A soft-edged annulus** is the stack of thin rings of
//! [`super::annulus_taper`]: by parts, the disc's irradiance averaged over each ramp with the
//! ramp's slope as the weight, on the same 16 panels of eight Gauss–Legendre nodes. Where the
//! horizon starts to cut the disc (`R = |c|/m`) the disc's irradiance has a kink of order
//! `(R − |c|/m)^{5/2}`, which the rule integrates to well below the gate's 1e-4 (the tests check
//! it against a two-dimensional quadrature with the cosine clipped).
//!
//! Every transcendental is `libm`'s and the operation order is fixed: native and wasm agree to the
//! bit (G0.1).

use core::f64::consts::PI;

use nalgebra::{Point3, Vector3};

use super::annulus::disc_irradiance;
use super::annulus_taper::ramp_mean_by;

/// The irradiance (W/m²) a Lambertian disc of `radius_m` and `radiance`, in its frame's `z = 0`
/// plane and centred on the origin, emitting into `+z`, puts on a surface element at `p` (that
/// frame) with unit `normal` (module docs). The part of the disc behind the element's plane adds
/// nothing; `0` at `p.z ≤ 0`. Exactly [`disc_irradiance`] when `normal` is `−z`.
#[must_use]
pub fn disc_irradiance_at(
    radiance: f64,
    radius_m: f64,
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let h = p.z;
    if h <= 0.0 {
        return 0.0;
    }
    let rho = (p.x * p.x + p.y * p.y).sqrt();
    let (ux, uy) = if rho > 0.0 {
        (p.x / rho, p.y / rho)
    } else {
        (1.0, 0.0)
    };
    // The normal in the frame turned so that p lies on +u.
    let n_u = normal.x * ux + normal.y * uy;
    let n_v = normal.y * ux - normal.x * uy;
    let n_z = normal.z;
    let r = radius_m;
    let m = (n_u * n_u + n_v * n_v).sqrt();
    let c = n_u * rho + n_z * h;
    if c >= r * m {
        return 0.0;
    }
    let a = r * r + rho * rho + h * h;
    let b = 2.0 * r * rho;
    let (dm, dp) = ((r - rho) * (r - rho) + h * h, (r + rho) * (r + rho) + h * h);
    let s = (dm * dp).sqrt();
    if c <= -r * m {
        // Wholly in front: the parallel closed form and the tilt's term.
        let tilt = 2.0 * PI * radiance * r * r * rho * h * n_u / (s * (a + s));
        return -n_z * disc_irradiance(radiance, r, h, rho) - tilt;
    }
    let psi = libm::atan2(n_v, n_u);
    let alpha = libm::acos((c / (m * r)).clamp(-1.0, 1.0));
    let (phi1, phi2) = (psi - alpha, psi + alpha);
    let (s1, c1) = (libm::sin(phi1), libm::cos(phi1));
    let (s2, c2) = (libm::sin(phi2), libm::cos(phi2));
    let span = phi2 - phi1;
    // ∫ dφ/(A − B cos φ), ∫ cos φ dφ/(…), ∫ sin φ dφ/(…) over the arc.
    let (k0, k1, k2) = if b > 0.0 {
        let (sp, sm) = (dp.sqrt(), dm.sqrt());
        // A + B − S without cancellation.
        let q = sp * 2.0 * b / (sp + sm);
        let big = dp + s;
        let g = |sin: f64, cos: f64| libm::atan2(q * sin, big - q * cos);
        let dg = g(s2, c2) - g(s1, c1);
        let k0 = (span + 2.0 * dg) / s;
        let k1 = (2.0 * a * dg / b + b * span / (a + s)) / s;
        let k2 = libm::log1p(b * (c1 - c2) / (a - b * c1)) / b;
        (k0, k1, k2)
    } else {
        (span / a, (s2 - s1) / a, (c1 - c2) / a)
    };
    let arc = r * h * n_u * k1 + r * h * n_v * k2 + r * n_z * (r * k0 - rho * k1);
    // The chord, from the arc's end back to its start, in the element's plane.
    let ra = Vector3::new(r * c2 - rho, r * s2, -h);
    let rb = Vector3::new(r * c1 - rho, r * s1, -h);
    let cross = ra.cross(&rb);
    let len = cross.norm();
    let chord = if len > 0.0 {
        let n = Vector3::new(n_u, n_v, n_z);
        libm::atan2(len, ra.dot(&rb)) * n.dot(&cross) / len
    } else {
        0.0
    };
    (-0.5 * radiance * (arc + chord)).max(0.0)
}

/// The irradiance (W/m²) a Lambertian annulus between radii `inner_m < outer_m` of `radiance`
/// (frame as [`disc_irradiance_at`]) puts on a surface element at `p` with unit `normal`: the
/// outer disc less the inner one, each cut at the element's horizon. Exactly
/// [`annulus_irradiance`](super::annulus::annulus_irradiance) when `normal` is `−z`.
#[must_use]
pub fn annulus_irradiance_at(
    radiance: f64,
    inner_m: f64,
    outer_m: f64,
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    disc_irradiance_at(radiance, outer_m, p, normal)
        - disc_irradiance_at(radiance, inner_m, p, normal)
}

/// The irradiance (W/m²) a soft-edged Lambertian annulus of flat-part `radiance` (ramps of
/// `taper_m = [w_in, w_out]`, as [`tapered_annulus_irradiance`](super::annulus_taper::tapered_annulus_irradiance))
/// puts on a surface element at `p` with unit `normal`, the part below the element's horizon cut
/// off (module docs). `0` at `p.z ≤ 0`. Bit for bit the parallel form when `normal` is `−z`.
#[must_use]
pub fn tapered_annulus_irradiance_at(
    radiance: f64,
    inner_m: f64,
    outer_m: f64,
    taper_m: [f64; 2],
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    if p.z <= 0.0 {
        return 0.0;
    }
    let disc = |radius: f64| disc_irradiance_at(radiance, radius, p, normal);
    ramp_mean_by(outer_m, taper_m[1], -1.0, &disc) - ramp_mean_by(inner_m, taper_m[0], 1.0, &disc)
}

#[cfg(test)]
#[path = "tilted_tests.rs"]
mod tests;
