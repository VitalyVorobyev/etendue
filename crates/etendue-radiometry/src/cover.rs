//! A diffuse print under a clear cover: what the cover does to the print's radiance (bonded, over
//! an air gap, with absorption, with the print's own glossy front), and where refraction moves
//! the pattern seen through it (ADR 0013, A3, B4, C4).
//!
//! The factor is the print's radiance over `ρE/π`, `E` the irradiance in air on the cover and `ρ`
//! the print's diffuse reflectance; the light arrives diffuse (a light table reaches a point from
//! a wide range of angles) and is seen at `θᵥ`. `R(μ)` is [`fresnel_reflectance`], `r̄` its
//! hemispherical mean ([`fresnel_hemispherical_reflectance`]).
//!
//! # Bonded (Saunderson)
//!
//! The cover lies on the print in optical contact. Light that reaches the print has crossed the
//! top face (`T̄ = 1 − r̄ₑ` of diffuse light). The print sends it back into the glass, where only
//! the cone within the critical angle leaves: a cosine-weighted share `(1 − r̄ₑ)/n²` of it. The
//! rest, `rᵢ = 1 − (1 − r̄ₑ)/n²`, returns to the print, which reflects `ρ` of it again: the series
//! sums to `1/(1 − rᵢ ρ)`. Radiance crossing into air keeps `L/n²` and loses `R(θᵥ)`:
//!
//! ```text
//! factor = T̄ · (1 − R(θᵥ)) / (n² (1 − rᵢ ρ)).
//! ```
//!
//! A path tracer (Cycles, which renders the cover as glass on the print) gives it without being
//! told. calib-light's `LayeredDielectric` (`(1 − Rᵢ)(1 − Rₒ)`, no `1/n²`, no series) is 1.8–2.3×
//! this (ADR 0013, disagreement 6).
//!
//! **Absorption** `α` over the thickness `t` attenuates each pass at the refracted angle by
//! `τ(μₜ) = exp(−αt/μₜ)`: `T̄ = ∫ (1 − R(μ)) τ(μₜ(μ)) 2μ dμ`; the trapped share becomes
//! `rᵢ = ∫₀^{μ_c} τ² 2μ′ dμ′ + (1/n²) ∫₀¹ τ(μₜ(μ))² R(μ) 2μ dμ` (the cone beyond the critical
//! angle is totally reflected, the one within it reflected by `R`; `μ_c = √(1 − 1/n²)`); and the
//! way out `τ(μₜ(cos θᵥ))`. Without absorption these are the expressions above.
//!
//! # Over an air gap
//!
//! A plate of index `n` lies over the print with air between. Its two faces, incoherently, give
//! per direction (`τ` as above)
//!
//! ```text
//! T_p = (1 − R)² τ / (1 − R² τ²),   R_p = R + (1 − R)² R τ² / (1 − R² τ²)
//! ```
//!
//! (`(1 − R)/(1 + R)` and `2R/(1 + R)` without absorption). Diffuse light crosses it as
//! `T̄_p = ∫ T_p 2μ dμ`; the print and the plate exchange light, the plate returning `R̄_p` of the
//! print's diffuse light, and the print returning `A = ρ` of the plate's (with a front, below,
//! `A = r̄_f + ρ (1 − r̄_f)²`):
//!
//! ```text
//! factor = T̄_p · T_p(θᵥ) / (1 − A R̄_p).
//! ```
//!
//! calib-light's `AirGap` takes `(1 − r̄)/(1 + r̄) · (1 − R(θᵥ))/(1 + R(θᵥ))`: no exchange and
//! the plate's mean transmittance from the mean reflectance (together 4.6 % low at ρ = 0.2,
//! n = 1.5), and no front (ADR 0013, disagreement 5).
//!
//! # The print's own glossy front
//!
//! A print with a glossy film of index `n_f` (an e-paper's) loses its front's reflection on the
//! way in and out, as the renderer's layered material takes it, trapping nothing:
//! `(1 − r̄_f)(1 − R_f(θᵥ))` (calib-light gives the bare and air-gap prints none of this: 15 % at
//! `n_f = 1.57`, ADR 0013, disagreement 5). Under an air gap the same factor applies at the
//! print; under a bonded cover the front is the interface between cover and film, of relative
//! index `n_f / n`: the print acts as one of reflectance `ρ (1 − r̄_rel)²` (for close indices a
//! few 1e-4).
//!
//! # Refraction under the cover
//!
//! A ray seen at `θ` crosses a cover of thickness `t` at `θₜ` (`sin θₜ = sin θ / n`) and meets the
//! pattern `t (tan θ − tan θₜ)` nearer the viewer's side than the straight line would
//! ([`cover_refraction_shift`]).
//!
//! The quadratures are Gauss–Legendre on 16 panels of eight nodes, fixed order; only `sqrt` and
//! `libm::exp`: the same bits natively and in wasm.

use super::fresnel::{
    fresnel_hemispherical_reflectance, fresnel_internal_reflectance, fresnel_reflectance,
    hemispherical_mean, integrate,
};

/// How the print meets its cover.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// No cover.
    Bare,
    /// In optical contact (bonded, laminated).
    Bonded,
    /// A plate over an air gap.
    AirGap,
}

/// What the light's way to a diffuse print and back costs it: the print's radiance over `ρE/π`
/// (module docs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintTransfer {
    mode: Mode,
    /// The cover's or the plate's index (bonded, air gap).
    n: f64,
    /// `αt`, the cover's optical depth at normal incidence (0: clear).
    depth: f64,
    /// The print's glossy front: its index and the `r̄` of the face it makes (bonded: relative to
    /// the cover).
    front: Option<[f64; 2]>,
    /// Bonded: `r̄ₑ` of the top face; air gap: unused.
    hemispherical: f64,
    /// Diffuse transmittance on the way in: bonded `T̄`, air gap `T̄_p`.
    t_in: f64,
    /// Bonded: `rᵢ`; air gap: `R̄_p`.
    internal: f64,
}

impl PrintTransfer {
    /// A bare print (no interface): the factor is 1.
    #[must_use]
    pub fn bare() -> Self {
        Self {
            mode: Mode::Bare,
            n: 1.0,
            depth: 0.0,
            front: None,
            hemispherical: 0.0,
            t_in: 1.0,
            internal: 0.0,
        }
    }

    /// A print under a clear cover of index `n` in optical contact (bonded; module docs).
    #[must_use]
    pub fn covered(n: f64) -> Self {
        Self::bare().rebuild(Mode::Bonded, n, None, 0.0)
    }

    /// A print under a clear plate of index `n` over an air gap (module docs).
    #[must_use]
    pub fn air_gap(n: f64) -> Self {
        Self::bare().rebuild(Mode::AirGap, n, None, 0.0)
    }

    /// A print with its own glossy front of index `n` and no cover: `bare().with_front(n)`,
    /// `(1 − r̄)(1 − R(θᵥ))`.
    #[must_use]
    pub fn front(n: f64) -> Self {
        Self::bare().with_front(n)
    }

    /// The same cover over a print with a glossy front of index `n_front` (module docs).
    #[must_use]
    pub fn with_front(self, n_front: f64) -> Self {
        let n = self.n;
        self.rebuild(self.mode, n, Some(n_front), self.depth)
    }

    /// The same cover absorbing `alpha_per_m` (1/m, of the intensity) over its `thickness_m`
    /// (module docs); no effect without a cover.
    #[must_use]
    pub fn with_absorption(self, alpha_per_m: f64, thickness_m: f64) -> Self {
        let front = self.front.map(|[n_f, _]| n_f);
        self.rebuild(self.mode, self.n, front, alpha_per_m * thickness_m)
    }

    fn rebuild(self, mode: Mode, n: f64, front: Option<f64>, depth: f64) -> Self {
        let front = front.map(|n_f| {
            let relative = if mode == Mode::Bonded { n_f / n } else { n_f };
            [relative, fresnel_hemispherical_reflectance(relative)]
        });
        let (hemispherical, t_in, internal) = match mode {
            Mode::Bare => (0.0, 1.0, 0.0),
            Mode::Bonded if depth == 0.0 => {
                let re = fresnel_hemispherical_reflectance(n);
                (re, 1.0 - re, fresnel_internal_reflectance(n))
            }
            Mode::Bonded => {
                let tau = |mu: f64| libm::exp(-depth / refracted(mu, n));
                let t_in = hemispherical_mean(&|mu| (1.0 - fresnel_reflectance(mu, n)) * tau(mu));
                let mu_c = (1.0 - 1.0 / (n * n)).max(0.0).sqrt();
                let trapped = integrate(0.0, mu_c, &|m| libm::exp(-2.0 * depth / m) * 2.0 * m);
                let cone = hemispherical_mean(&|mu| tau(mu) * tau(mu) * fresnel_reflectance(mu, n));
                (
                    fresnel_hemispherical_reflectance(n),
                    t_in,
                    trapped + cone / (n * n),
                )
            }
            Mode::AirGap => (
                0.0,
                hemispherical_mean(&|mu| plate(mu, n, depth)[0]),
                hemispherical_mean(&|mu| plate(mu, n, depth)[1]),
            ),
        };
        Self {
            mode,
            n,
            depth,
            front,
            hemispherical,
            t_in,
            internal,
        }
    }

    /// The print's radiance over `ρE/π`, seen at `cos_v` from the interface's normal.
    #[must_use]
    pub fn factor(&self, rho: f64, cos_v: f64) -> f64 {
        let front_factor =
            |[n_f, r_f]: [f64; 2]| (1.0 - r_f) * (1.0 - fresnel_reflectance(cos_v, n_f));
        if self.mode == Mode::Bare || self.n <= 1.0 {
            return match self.front {
                Some([n_f, r_f]) if n_f > 1.0 => front_factor([n_f, r_f]),
                _ => 1.0,
            };
        }
        match self.mode {
            Mode::Bonded => {
                let (rho_eff, scale) = match self.front {
                    None => (rho, 1.0),
                    Some([_, r_rel]) => {
                        let s = (1.0 - r_rel) * (1.0 - r_rel);
                        (rho * s, s)
                    }
                };
                let tau = if self.depth == 0.0 {
                    1.0
                } else {
                    libm::exp(-self.depth / refracted(cos_v, self.n))
                };
                let through = self.t_in * (1.0 - fresnel_reflectance(cos_v, self.n)) * tau;
                scale * through / (self.n * self.n * (1.0 - self.internal * rho_eff))
            }
            Mode::AirGap => {
                let (albedo, print) = match self.front {
                    None => (rho, 1.0),
                    Some(f) => (f[1] + rho * (1.0 - f[1]) * (1.0 - f[1]), front_factor(f)),
                };
                self.t_in * plate(cos_v, self.n, self.depth)[0] * print
                    / (1.0 - albedo * self.internal)
            }
            Mode::Bare => unreachable!("handled above"),
        }
    }
}

/// `cos θₜ` of the ray refracted into a medium of index `n` from `cos θ = mu` in air.
fn refracted(mu: f64, n: f64) -> f64 {
    (1.0 - (1.0 - mu * mu) / (n * n)).sqrt()
}

/// A plate's `[T_p, R_p]` at the air-side cosine `mu` (module docs).
fn plate(mu: f64, n: f64, depth: f64) -> [f64; 2] {
    let r = fresnel_reflectance(mu, n);
    if r >= 1.0 {
        return [0.0, 1.0];
    }
    let tau = if depth == 0.0 {
        1.0
    } else {
        libm::exp(-depth / refracted(mu, n))
    };
    let den = 1.0 - r * r * tau * tau;
    let t = 1.0 - r;
    [t * t * tau / den, r + t * t * r * tau * tau / den]
}

/// How far (m) refraction in a cover of `thickness_m` and index `n` moves the point a ray seen at
/// `cos_view` meets on the pattern, towards the viewer's side, against the straight line:
/// `t (tan θ − tan θₜ)`, `sin θₜ = sin θ / n` (module docs). `cos_view` in `(0, 1]`.
#[must_use]
pub fn cover_refraction_shift(thickness_m: f64, n: f64, cos_view: f64) -> f64 {
    let c = cos_view.clamp(0.0, 1.0);
    let s = (1.0 - c * c).sqrt();
    let st = s / n;
    let ct = (1.0 - st * st).sqrt();
    thickness_m * (s / c - st / ct)
}

#[cfg(test)]
#[path = "cover_tests.rs"]
mod tests;
