//! Fresnel reflection of unpolarised light at an air–dielectric interface, and what a clear cover
//! in optical contact with a diffuse print does to the print's radiance.
//!
//! # Fresnel
//!
//! At incidence `θᵢ` on a medium of index `n` (from air), with `sin θₜ = sin θᵢ / n`,
//!
//! ```text
//! rₛ = (cos θᵢ − n cos θₜ) / (cos θᵢ + n cos θₜ),   rₚ = (n cos θᵢ − cos θₜ) / (n cos θᵢ + cos θₜ),
//! R  = (rₛ² + rₚ²) / 2,
//! ```
//!
//! `((n − 1)/(n + 1))²` at normal incidence. Only `sqrt` is used, so the value is the same bits
//! natively and in wasm.
//!
//! # A diffuse print under a cover (Saunderson)
//!
//! Light that reaches the print has crossed the cover's top face (`1 − R` of it at each
//! incidence; the cover's other face lies on the print, in optical contact, with no air between).
//! The print, Lambertian of reflectance `ρ`, sends it back into the glass, where only the cone
//! within the critical angle leaves: a cosine-weighted share `(1 − r̄ₑ)/n²` of it, `r̄ₑ` the
//! hemispherical (cosine-weighted) external reflectance. The rest, `rᵢ = 1 − (1 − r̄ₑ)/n²`, is
//! reflected back onto the print, which reflects `ρ` of it again: the series sums to
//! `1/(1 − rᵢ ρ)`. Radiance crossing into air in a direction `θᵥ` keeps `L/n²` and loses
//! `R(θᵥ)`, so a print under irradiance `E` (measured in air) has, seen from `θᵥ`,
//!
//! ```text
//! L = (ρ / π) · E · T̄ · (1 − R(θᵥ)) / (n² (1 − rᵢ ρ)),
//! ```
//!
//! with `T̄ = 1 − r̄ₑ` the transmission of the light on its way in, taken as diffuse (the light
//! table reaches a point from a wide range of angles). This is Saunderson's correction of a
//! print under a glossy layer; a path tracer (Cycles, which renders the cover as glass on the
//! print) gives it without being told. Without a cover the print is `ρE/π`.

use super::super::annulus_taper::GL8;

/// The reflectance of unpolarised light arriving at `cos_i = cos θᵢ` (in `(0, 1]`) on a
/// dielectric of index `n` from air (module docs).
#[must_use]
pub fn reflectance(cos_i: f64, n: f64) -> f64 {
    let cos_i = cos_i.clamp(0.0, 1.0);
    let sin2_t = (1.0 - cos_i * cos_i) / (n * n);
    if sin2_t >= 1.0 {
        return 1.0;
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    let rs = (cos_i - n * cos_t) / (cos_i + n * cos_t);
    let rp = (n * cos_i - cos_t) / (n * cos_i + cos_t);
    0.5 * (rs * rs + rp * rp)
}

/// `r̄ₑ`: the cosine-weighted mean of [`reflectance`] over the hemisphere,
/// `∫₀¹ R(μ) 2μ dμ` (`μ = cos θ`), by Gauss–Legendre on 16 panels. About 0.092 for `n = 1.5`.
#[must_use]
pub fn hemispherical_reflectance(n: f64) -> f64 {
    const PANELS: usize = 16;
    let panel = 1.0 / PANELS as f64;
    let mut sum = 0.0;
    for k in 0..PANELS {
        let mid = (k as f64 + 0.5) * panel;
        for (x, w) in GL8 {
            for s in [-1.0, 1.0] {
                let mu = mid + s * x * 0.5 * panel;
                sum += w * reflectance(mu, n) * 2.0 * mu;
            }
        }
    }
    sum * 0.5 * panel
}

/// `rᵢ = 1 − (1 − r̄ₑ)/n²`: the share of diffuse light inside a slab of index `n` that its face to
/// air sends back (about 0.596 for `n = 1.5`).
#[must_use]
pub fn internal_reflectance(n: f64) -> f64 {
    1.0 - (1.0 - hemispherical_reflectance(n)) / (n * n)
}

/// What the light's way to a diffuse print and back costs it: the print's radiance over `ρE/π`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintTransfer {
    n: f64,
    covered: bool,
    hemispherical: f64,
    internal: f64,
}

impl PrintTransfer {
    /// A bare print (no interface): the factor is 1.
    #[must_use]
    pub fn bare() -> Self {
        Self {
            n: 1.0,
            covered: false,
            hemispherical: 0.0,
            internal: 0.0,
        }
    }

    /// A print under a clear cover of index `n` (module docs).
    #[must_use]
    pub fn covered(n: f64) -> Self {
        Self {
            n,
            covered: true,
            hemispherical: hemispherical_reflectance(n),
            internal: internal_reflectance(n),
        }
    }

    /// A print with its own glossy front of index `n` (an e-paper's film), as the renderer's
    /// layered material takes it: `(1 − r̄ₑ)(1 − R(θᵥ))`, no light trapped.
    #[must_use]
    pub fn front(n: f64) -> Self {
        Self {
            n,
            covered: false,
            hemispherical: hemispherical_reflectance(n),
            internal: 0.0,
        }
    }

    /// The print's radiance over `ρE/π`, seen at `cos_v` from the interface's normal.
    #[must_use]
    pub fn factor(&self, rho: f64, cos_v: f64) -> f64 {
        if self.n <= 1.0 {
            return 1.0;
        }
        let through = (1.0 - self.hemispherical) * (1.0 - reflectance(cos_v, self.n));
        if self.covered {
            through / (self.n * self.n * (1.0 - self.internal * rho))
        } else {
            through
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The textbook form, through the refraction angle.
    fn textbook(theta_i: f64, n: f64) -> (f64, f64) {
        let theta_t = (theta_i.sin() / n).asin();
        let rs = ((theta_i - theta_t).sin() / (theta_i + theta_t).sin()).powi(2);
        let rp = ((theta_i - theta_t).tan() / (theta_i + theta_t).tan()).powi(2);
        (rs, rp)
    }

    #[test]
    fn fresnel_at_0_45_and_60_degrees() {
        assert!((reflectance(1.0, 1.5) - 0.04).abs() < 1e-15);
        // n = 1.5: 45° 0.05024, 60° 0.08919.
        for (deg, expected) in [(45.0_f64, 0.050_24), (60.0, 0.089_19)] {
            let t = deg.to_radians();
            let r = reflectance(t.cos(), 1.5);
            assert!((r - expected).abs() < 5e-6, "{deg}°: {r}");
            let (rs, rp) = textbook(t, 1.5);
            assert!((r - 0.5 * (rs + rp)).abs() < 1e-14, "{deg}°");
        }
        // At 45° rₚ = rₛ², for any index.
        for n in [1.33, 1.5, 1.52, 2.4] {
            let c = 0.5f64.sqrt();
            let sin2_t: f64 = 0.5 / (n * n);
            let cos_t = (1.0 - sin2_t).sqrt();
            let rs = ((c - n * cos_t) / (c + n * cos_t)).powi(2);
            let rp = ((n * c - cos_t) / (n * c + cos_t)).powi(2);
            assert!((rp - rs * rs).abs() < 1e-15, "{n}");
        }
        // Brewster's angle: rₚ vanishes, R = rₛ/2; grazing: R → 1.
        let b = 1.5f64.atan();
        let (rs, _) = textbook(b, 1.5);
        assert!((reflectance(b.cos(), 1.5) - 0.5 * rs).abs() < 1e-14);
        assert_eq!(reflectance(0.0, 1.5), 1.0);
    }

    #[test]
    fn the_hemispherical_means_of_glass() {
        // n = 1.5: r̄ₑ = 0.0918 and rᵢ = 0.596 (Judd's values, Saunderson's correction).
        let re = hemispherical_reflectance(1.5);
        assert!((re - 0.0918).abs() < 2e-4, "{re}");
        let ri = internal_reflectance(1.5);
        assert!((ri - 0.596).abs() < 1e-3, "{ri}");
        // A midpoint rule on 200 000 panels agrees.
        let n = 200_000;
        let mid: f64 = (0..n)
            .map(|k| {
                let mu = (f64::from(k) + 0.5) / f64::from(n);
                reflectance(mu, 1.5) * 2.0 * mu / f64::from(n)
            })
            .sum();
        assert!((re - mid).abs() < 1e-9, "{re} vs {mid}");
    }

    #[test]
    fn the_print_transfer() {
        assert_eq!(PrintTransfer::bare().factor(0.8, 0.3), 1.0);
        assert_eq!(PrintTransfer::covered(1.0).factor(0.8, 0.3), 1.0);
        // Under n = 1.5 at normal view, white 0.2: 0.9082 · 0.96 / (2.25 · (1 − 0.596 · 0.2)).
        let k = PrintTransfer::covered(1.5).factor(0.2, 1.0);
        let expected = (1.0 - 0.0918) * 0.96 / (2.25 * (1.0 - 0.596 * 0.2));
        assert!((k / expected - 1.0).abs() < 1e-3, "{k} vs {expected}");
        // The trapped light favours the white: the print's contrast rises a little.
        let t = PrintTransfer::covered(1.5);
        let contrast = 0.2 * t.factor(0.2, 1.0) / (0.025 * t.factor(0.025, 1.0));
        assert!(contrast > 8.0 && contrast < 9.0, "{contrast}");
        // A glossy front alone traps nothing.
        let f = PrintTransfer::front(1.57);
        assert_eq!(f.factor(0.2, 0.7), f.factor(0.025, 0.7));
    }
}
