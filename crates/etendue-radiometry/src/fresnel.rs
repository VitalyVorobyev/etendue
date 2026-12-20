//! Fresnel reflection at a flat interface: a dielectric's s and p amplitudes and reflectances,
//! their unpolarised mean and its hemispherical and internal averages, and a conductor's
//! reflectances (ADR 0013, A1, A2, B1, C2).
//!
//! # A dielectric
//!
//! Light arrives at `θᵢ` from a medium of index 1 on one of relative index `n`; with
//! `sin θₜ = sin θᵢ / n`,
//!
//! ```text
//! rₛ = (cos θᵢ − n cos θₜ) / (cos θᵢ + n cos θₜ),   rₚ = (n cos θᵢ − cos θₜ) / (n cos θᵢ + cos θₜ),
//! Rₛ = rₛ²,  Rₚ = rₚ²,  R = (Rₛ + Rₚ) / 2,
//! ```
//!
//! `((n − 1)/(n + 1))²` at normal incidence (the amplitudes in Hecht's convention, `rₛ = −rₚ`
//! there). `n < 1` is the face seen from inside the denser medium (index ratio `1/n_glass`):
//! beyond the critical angle `sin θᵢ = n` the light is totally reflected, `R = 1`. Only `sqrt`
//! is used, so the values are the same bits natively and in wasm.
//!
//! # A conductor
//!
//! For a complex index `n + ik` (from air), with `a² + b² = √((n² − k² − sin²θ)² + 4n²k²)` and
//! `a = √((a² + b² + n² − k² − sin²θ)/2)` (Born & Wolf §14.2),
//!
//! ```text
//! Rₛ = (a² + b² − 2a cos θ + cos²θ) / (a² + b² + 2a cos θ + cos²θ),
//! Rₚ = Rₛ · (a² + b² − 2a sin θ tan θ + sin²θ tan²θ) / (a² + b² + 2a sin θ tan θ + sin²θ tan²θ),
//! ```
//!
//! written with `cos²θ` multiplied through so that it holds at normal and grazing incidence. With
//! `k = 0` it is the dielectric's.

use super::annulus_taper::GL8;

/// The s and p amplitude reflection coefficients `[rₛ, rₚ]` (signed, Hecht's convention, module
/// docs) of light arriving at `cos_i = cos θᵢ` (clamped to `[0, 1]`) on an interface of relative
/// index `n`; `None` under total internal reflection (`n < 1` beyond the critical angle), where
/// the coefficients are complex of modulus 1.
#[must_use]
pub fn fresnel_amplitudes_sp(cos_i: f64, n: f64) -> Option<[f64; 2]> {
    let cos_i = cos_i.clamp(0.0, 1.0);
    let sin2_t = (1.0 - cos_i * cos_i) / (n * n);
    if sin2_t >= 1.0 {
        return None;
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    let rs = (cos_i - n * cos_t) / (cos_i + n * cos_t);
    let rp = (n * cos_i - cos_t) / (n * cos_i + cos_t);
    Some([rs, rp])
}

/// The s and p power reflectances `[Rₛ, Rₚ]` of light arriving at `cos_i` on an interface of
/// relative index `n` (module docs); `[1, 1]` under total internal reflection.
#[must_use]
pub fn fresnel_reflectance_sp(cos_i: f64, n: f64) -> [f64; 2] {
    match fresnel_amplitudes_sp(cos_i, n) {
        Some([rs, rp]) => [rs * rs, rp * rp],
        None => [1.0, 1.0],
    }
}

/// The reflectance of unpolarised light arriving at `cos_i = cos θᵢ` (in `[0, 1]`) on an
/// interface of relative index `n` (module docs): the mean of [`fresnel_reflectance_sp`].
#[must_use]
pub fn fresnel_reflectance(cos_i: f64, n: f64) -> f64 {
    let [rs, rp] = fresnel_reflectance_sp(cos_i, n);
    0.5 * (rs + rp)
}

/// `r̄ₑ`: the cosine-weighted mean of [`fresnel_reflectance`] over the hemisphere,
/// `∫₀¹ R(μ) 2μ dμ` (`μ = cos θ`), by Gauss–Legendre on 16 panels: the reflectance of the face
/// for diffuse light. About 0.0918 for `n = 1.5`.
#[must_use]
pub fn fresnel_hemispherical_reflectance(n: f64) -> f64 {
    hemispherical_mean(&|mu| fresnel_reflectance(mu, n))
}

/// `rᵢ = 1 − (1 − r̄ₑ)/n²`: the share of diffuse light inside a slab of index `n` that its face to
/// air sends back (about 0.596 for `n = 1.5`).
#[must_use]
pub fn fresnel_internal_reflectance(n: f64) -> f64 {
    1.0 - (1.0 - fresnel_hemispherical_reflectance(n)) / (n * n)
}

/// The s and p power reflectances `[Rₛ, Rₚ]` of a conductor of complex index `n + ik` for light
/// arriving from air at `cos_i` (clamped to `[0, 1]`; module docs).
#[must_use]
pub fn fresnel_conductor_sp(cos_i: f64, n: f64, k: f64) -> [f64; 2] {
    let c = cos_i.clamp(0.0, 1.0);
    let c2 = c * c;
    let s2 = 1.0 - c2;
    let t0 = n * n - k * k - s2;
    let ab = (t0 * t0 + 4.0 * n * n * k * k).sqrt();
    let a = (0.5 * (ab + t0)).max(0.0).sqrt();
    let rs = (ab - 2.0 * a * c + c2) / (ab + 2.0 * a * c + c2);
    // Rₚ/Rₛ with cos²θ multiplied through: (a²+b²)cos²θ ∓ 2a cos θ sin²θ + sin⁴θ.
    let (num, den) = (
        ab * c2 - 2.0 * a * c * s2 + s2 * s2,
        ab * c2 + 2.0 * a * c * s2 + s2 * s2,
    );
    let rp = if den > 0.0 { rs * num / den } else { rs };
    [rs, rp]
}

/// `∫₀¹ f(μ) 2μ dμ` by Gauss–Legendre on 16 panels of eight nodes (fixed order; the order of
/// the products is the one `fresnel_hemispherical_reflectance` always had).
pub(crate) fn hemispherical_mean(f: &dyn Fn(f64) -> f64) -> f64 {
    const PANELS: usize = 16;
    let panel = 1.0 / PANELS as f64;
    let mut sum = 0.0;
    for k in 0..PANELS {
        let mid = (k as f64 + 0.5) * panel;
        for (x, w) in GL8 {
            for s in [-1.0, 1.0] {
                let mu = mid + s * x * 0.5 * panel;
                sum += w * f(mu) * 2.0 * mu;
            }
        }
    }
    sum * 0.5 * panel
}

/// `∫ₐᵇ f` by Gauss–Legendre on 16 panels of eight nodes (fixed order).
pub(crate) fn integrate(a: f64, b: f64, f: &dyn Fn(f64) -> f64) -> f64 {
    const PANELS: usize = 16;
    let panel = (b - a) / PANELS as f64;
    let mut sum = 0.0;
    for k in 0..PANELS {
        let mid = a + (k as f64 + 0.5) * panel;
        for (x, w) in GL8 {
            for s in [-1.0, 1.0] {
                sum += w * f(mid + s * x * 0.5 * panel);
            }
        }
    }
    sum * 0.5 * panel
}

#[cfg(test)]
#[path = "fresnel_tests.rs"]
mod tests;
