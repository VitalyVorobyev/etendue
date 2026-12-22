//! One coded ring marker's image as a radial profile: how precisely its centre can be read, and
//! the white and black levels around it.
//!
//! A coded marker is two black rings of width `w` centred at the radii `r_i` and `r_o`, with the
//! code band between them on white paper. Scaled to the image by `k` px/m and blurred by a
//! Gaussian of σ, a radial cut across a white sector and one across a black sector are
//!
//! ```text
//! T_w(r) = [Φ((r−e₁)/σ) − Φ((r−e₂)/σ)] + [Φ((r−e₃)/σ) − Φ((r−e₄)/σ)],
//! T_b(r) =  Φ((r−e₁)/σ) − Φ((r−e₄)/σ),        I(r) = W − ΔI · T(r),
//! ```
//!
//! with `e₁…e₄` the ink edges, `W` the white level and `ΔI` the white-minus-black difference.
//!
//! A fit of the image for the centre is at best as precise as the Cramér–Rao bound of white
//! Gaussian pixel noise of variance `v(I)` at the pixel's own level:
//!
//! ```text
//! σ_x₀ ≥ 1/√J,     J = π ∫ I′(r)² / v(I(r)) r dr,
//! ```
//!
//! half the marker's angle taken on each cut.

use std::f64::consts::{PI, SQRT_2};

/// The ring geometry of a coded ring grid, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rings {
    pub(crate) pitch_m: f64,
    /// The ink edges: the inner ring's `[r₀, r₁]`, the outer ring's `[r₂, r₃]`.
    pub(crate) edges_m: [f64; 4],
}

impl Rings {
    /// The outermost inked radius.
    pub(crate) fn outer_ink_m(&self) -> f64 {
        self.edges_m[3]
    }

    /// The outer ring's middle radius, the marker's size in the yield model.
    pub(crate) fn outer_radius_m(&self) -> f64 {
        0.5 * (self.edges_m[2] + self.edges_m[3])
    }
}

/// One marker's levels: the paper's and the ink's, the veil included, DN.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MarkerLevels {
    pub(crate) white_dn: f64,
    pub(crate) black_dn: f64,
}

/// What a marker allows.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MarkerResult {
    /// The Cramér–Rao bound of the centre, per axis, px.
    pub(crate) bound_px: f64,
    /// The 90th and 10th percentiles of the pixels within 0.6 pitch of the centre, DN.
    pub(crate) p90_dn: f64,
    pub(crate) p10_dn: f64,
}

const SAMPLES: usize = 240;

fn phi(x: f64) -> f64 {
    0.5 * (1.0 + libm::erf(x / SQRT_2))
}

fn gauss(x: f64, sigma: f64) -> f64 {
    libm::exp(-0.5 * (x / sigma) * (x / sigma)) / (sigma * (2.0 * PI).sqrt())
}

/// A marker's blurred profile, which no light changes: `T` and its slope along both cuts.
#[derive(Debug, Clone)]
pub(crate) struct Profile {
    /// `(T, T′)` at the middle of each step, the white cut's and the black cut's in turn.
    cuts: Vec<(f64, f64)>,
    dr: f64,
    /// `T` where the level has its 90th and its 10th percentile.
    t_p90: f64,
    t_p10: f64,
}

impl Profile {
    /// Of a marker of `rings` imaged at `scale_px_per_m` (the geometric mean of the
    /// projection's two scales) with a blur of `sigma_px`, the pixel included.
    pub(crate) fn new(rings: &Rings, scale_px_per_m: f64, sigma_px: f64) -> Self {
        let k = scale_px_per_m;
        let s = sigma_px.max(0.3);
        let e = rings.edges_m.map(|r| k * r);
        let cuts_at = |r: f64| {
            let p = e.map(|edge| phi((r - edge) / s));
            [p[0] - p[1] + p[2] - p[3], p[0] - p[3]]
        };
        let slopes_at = |r: f64| {
            let g = e.map(|edge| gauss(r - edge, s));
            [g[0] - g[1] + g[2] - g[3], g[0] - g[3]]
        };
        let dr = (e[3] + 5.0 * s) / SAMPLES as f64;
        let cuts = (0..SAMPLES)
            .flat_map(|i| {
                let r = (i as f64 + 0.5) * dr;
                let (t, dt) = (cuts_at(r), slopes_at(r));
                [(t[0], dt[0]), (t[1], dt[1])]
            })
            .collect();
        // Percentiles weighted by area. The level falls as `T` rises, whatever the light.
        let dw = 0.6 * k * rings.pitch_m / SAMPLES as f64;
        let mut px: Vec<(f64, f64)> = (0..SAMPLES)
            .flat_map(|i| {
                let r = (i as f64 + 0.5) * dw;
                cuts_at(r).map(|t| (t, r))
            })
            .collect();
        px.sort_by(|a, b| b.0.total_cmp(&a.0));
        let total: f64 = px.iter().map(|p| p.1).sum();
        let quantile = |q: f64| {
            let mut sum = 0.0;
            px.iter()
                .find(|(_, w)| {
                    sum += w;
                    sum >= q * total
                })
                .or(px.last())
                .map_or(0.0, |p| p.0)
        };
        Self {
            cuts,
            dr,
            t_p90: quantile(0.9),
            t_p10: quantile(0.1),
        }
    }

    /// The marker at its `levels`, with pixel variance `variance(level)` (DN²) and full scale
    /// `max_dn`.
    pub(crate) fn analyse(
        &self,
        levels: &MarkerLevels,
        variance: &dyn Fn(f64) -> f64,
        max_dn: f64,
    ) -> MarkerResult {
        let white = levels.white_dn.min(max_dn);
        let delta = (white - levels.black_dn.min(max_dn)).max(0.0);
        let level = |t: f64| (white - delta * t).clamp(0.0, max_dn);
        let mut info = 0.0;
        for (i, &(t, dt)) in self.cuts.iter().enumerate() {
            let r = ((i / 2) as f64 + 0.5) * self.dr;
            let slope = delta * dt;
            info += 0.5 / variance(level(t)).max(1e-9) * slope * slope * r * self.dr;
        }
        MarkerResult {
            bound_px: if info > 0.0 {
                1.0 / (PI * info).sqrt()
            } else {
                f64::INFINITY
            },
            p90_dn: level(self.t_p90),
            p10_dn: level(self.t_p10),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rings() -> Rings {
        Rings {
            pitch_m: 0.004,
            edges_m: [0.328, 0.472, 0.528, 0.672].map(|f| f * 0.004),
        }
    }

    fn analyse(scale_px_per_m: f64, sigma_px: f64, variance: &dyn Fn(f64) -> f64) -> MarkerResult {
        let levels = MarkerLevels {
            white_dn: 100.0,
            black_dn: 20.0,
        };
        Profile::new(&rings(), scale_px_per_m, sigma_px).analyse(&levels, variance, 255.0)
    }

    #[test]
    fn separated_sharp_edges_match_the_closed_form() {
        // One circular edge of radius R, step ΔI, blur σ, noise v: J = π R ΔI² / (2 √π σ v).
        let v = 4.0;
        let got = analyse(10_000.0, 0.8, &|_| v).bound_px;
        let j: f64 = rings()
            .edges_m
            .iter()
            .map(|r| PI * r * 10_000.0 * 80.0_f64.powi(2) / (2.0 * PI.sqrt() * 0.8 * v))
            .sum();
        // The code band's black sectors take part of the two middle edges.
        let expected = 1.0 / j.sqrt();
        assert!(got > expected && got < 1.6 * expected, "{got} {expected}");
    }

    #[test]
    fn blur_costs_precision_and_a_sharp_marker_keeps_its_levels() {
        let noise = |l: f64| 0.03 * l + 1.0;
        let sharp = analyse(6000.0, 1.0, &noise);
        let blurred = analyse(6000.0, 6.0, &noise);
        assert!(blurred.bound_px > sharp.bound_px);
        assert!(sharp.p90_dn > 95.0 && sharp.p10_dn < 30.0);
    }
}
