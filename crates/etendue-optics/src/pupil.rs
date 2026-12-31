//! How an object point fills the entrance pupil: the radiometric weight of each pupil element.

use std::sync::OnceLock;

use nalgebra::{Matrix2, Point3, Vector2, Vector3};

use crate::Result;
use crate::error::invalid;

/// The radial nodes of the pupil rule ([`PupilWeighting`]).
pub(crate) const RADIAL_NODES: usize = 16;
/// The angular nodes of the pupil rule ([`PupilWeighting`]).
pub(crate) const ANGULAR_NODES: usize = 32;

/// The radiometric weight of each element of the entrance pupil.
///
/// The defocus footprint is the density of a point's rays on the sensor; each ray carries the
/// flux that enters the lens through its element `dA` of the entrance pupil. With `P` the element's
/// centre, `r = |P − X|` its distance from the object point X and `θ_p` the ray's angle to the
/// pupil's normal (the lens axis), the weights are
///
/// | [`PupilWeighting`] | Source at X | Weight of `dA` |
/// |---|---|---|
/// | `Uniform` | any, in the far-field limit | `1` |
/// | `PointSource` | an isotropic point emitter (constant radiant intensity) | `cos θ_p / r²`, the solid angle of `dA` |
/// | `Lambertian` | a small Lambertian surface element with unit normal `n_s` | `cos θ_s · cos θ_p / r²`, `cos θ_s = n_s · (P − X) / r` |
///
/// The lens is ideal: what enters through `dA` reaches the sensor along that element's ray
/// (no vignetting, no transmission falloff). Over the pupil the weights vary about linearly, by a
/// relative `≈ 3 ρ_E sin θ / L` across its radius `ρ_E` for a point source at distance `L` and
/// field angle θ (`4 ρ_E sin θ / L` for a Lambertian element facing the lens). That moves the
/// footprint's centroid at first order, by `≈ (3/2) (ρ_E sin θ / L) σ` for a point source and
/// `≈ 2 (ρ_E sin θ / L) σ` for a Lambertian element facing the lens (σ the footprint's
/// second-moment σ), and its σ only at second order.
///
/// # The weighted moments
///
/// In the pupil coordinate `u` (the unit disc; [`crate::DefocusFootprint`]'s docs give the
/// ray map `B u / (1 − γ · u)`), the footprint's moments are `E_w[u / (1 − γ·u)]` and
/// `E_w[u uᵀ / (1 − γ·u)²]` under the normalised weight. `Uniform` has them in closed form. The
/// others are integrated by a fixed product rule: Gauss–Legendre in the radius
/// (16 nodes, with the area weight `r dr`) by the trapezoid rule in the angle
/// (32 points). The integrands are analytic in `u` out to the radius
/// `R₀ = min(1/|γ|, |X − E| / ρ_E)`; the model refuses `|γ| > 1/2` and `|X − E| < 4 ρ_E`, and
/// then the rule is exact to rounding (below `1e-14` relative) (the radial rule's error falls as
/// `(3 + √8)^(−2·16)`, the angular one's as `e^(−32·acosh 2)`; a test checks it against a rule
/// four times finer). Both refusals are far outside the working range of a camera that reduces; a
/// fast lens at magnification 2 or more can have its plane in focus within `4 ρ_E`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
#[non_exhaustive]
pub enum PupilWeighting {
    /// Every element of the entrance pupil carries the same weight: the far-field limit, and the
    /// usual defocus model. The moments are in closed form.
    #[default]
    Uniform,
    /// An isotropic point emitter: each element carries its solid angle from the point,
    /// `cos θ_p / r²`.
    PointSource,
    /// A small Lambertian surface element: `cos θ_s · cos θ_p / r²`.
    Lambertian {
        /// The surface's normal, in the camera's mechanical frame, on its emitting side (toward
        /// the lens; any length). The whole entrance pupil must lie on that side.
        normal: Vector3<f64>,
    },
}

/// The pupil weight as a function of the pupil coordinate, normalised to 1 at the centre.
pub(crate) struct Weight {
    /// `X − E`.
    a: Vector3<f64>,
    /// The entrance pupil's radius `ρ_E`.
    rho: f64,
    /// `|X − E|²`.
    a2: f64,
    /// The power of `|X − E| / r`: 3 for a point source, 4 for a Lambertian element.
    power: i32,
    /// For a Lambertian element: the unit normal, and `n_s · (E − X)`.
    surface: Option<(Vector3<f64>, f64)>,
}

impl Weight {
    /// The weight of `weighting` for the object point `x` and the entrance pupil at `z_e` of
    /// radius `rho`; `None` for [`PupilWeighting::Uniform`].
    pub(crate) fn new(
        weighting: &PupilWeighting,
        x: &Point3<f64>,
        z_e: f64,
        rho: f64,
    ) -> Result<Option<Self>> {
        let a = Vector3::new(x.x, x.y, x.z - z_e);
        let a2 = a.norm_squared();
        let near = || {
            invalid(format!(
                "a point {} m from the entrance pupil is within 4 pupil radii ({} m) of it",
                a2.sqrt(),
                4.0 * rho
            ))
        };
        let surface = match weighting {
            PupilWeighting::Uniform => return Ok(None),
            PupilWeighting::PointSource => None,
            PupilWeighting::Lambertian { normal } => {
                let len = normal.norm();
                if !(len.is_finite() && len > 0.0) {
                    return Err(invalid(format!(
                        "a Lambertian surface needs a finite, non-zero normal, got {normal:?}"
                    )));
                }
                let n = normal / len;
                let facing = -n.dot(&a);
                // The pupil's nearest point to the surface's plane must lie in front of it.
                if facing - rho * n.xy().norm() <= 0.0 {
                    return Err(invalid(format!(
                        "the entrance pupil is not wholly on the emitting side of the surface with \
                         normal {n:?}"
                    )));
                }
                Some((n, facing))
            }
        };
        if a2.partial_cmp(&(16.0 * rho * rho)) != Some(std::cmp::Ordering::Greater) {
            return Err(near());
        }
        Ok(Some(Self {
            a,
            rho,
            a2,
            power: if surface.is_some() { 4 } else { 3 },
            surface,
        }))
    }

    /// The weight at pupil coordinate `u` (unit disc), relative to the centre's.
    fn at(&self, u: [f64; 2]) -> f64 {
        // P − X = −a + ρ (u, 0); `cos θ_p = a_z / r` is common to both, so the weight is
        // `(|a| / r)^power` times the surface's `cos θ_s` ratio. Scalars: this is the inner loop.
        let d = [
            self.rho * u[0] - self.a.x,
            self.rho * u[1] - self.a.y,
            -self.a.z,
        ];
        let ratio = self.a2 / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
        let w = match self.power {
            3 => ratio * ratio.sqrt(),
            _ => ratio * ratio,
        };
        match &self.surface {
            Some((n, facing)) => w * (n.x * d[0] + n.y * d[1] + n.z * d[2]) / facing,
            None => w,
        }
    }
}

/// A rule's nodes: `(node, weight)` radially, `(cos φ, sin φ)` in the angle.
type Nodes = Vec<(f64, f64)>;

/// Gauss–Legendre nodes and weights on `[0, 1]` (the weights sum to 1), by Newton's method on the
/// Legendre polynomial.
fn legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let mut x = libm::cos(std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5));
            let mut dp = 1.0;
            for _ in 0..100 {
                let (mut p0, mut p1) = (1.0, x);
                for k in 2..=n {
                    let k = k as f64;
                    (p0, p1) = (p1, ((2.0 * k - 1.0) * x * p1 - (k - 1.0) * p0) / k);
                }
                dp = n as f64 * (x * p1 - p0) / (x * x - 1.0);
                let step = p1 / dp;
                x -= step;
                if step.abs() < 1e-16 {
                    break;
                }
            }
            ((1.0 - x) / 2.0, 1.0 / ((1.0 - x * x) * dp * dp))
        })
        .collect()
}

/// `(cos φ_j, sin φ_j)` at `φ_j = 2π (j + ½) / n`.
fn circle(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|j| {
            let phi = std::f64::consts::TAU * (j as f64 + 0.5) / n as f64;
            (libm::cos(phi), libm::sin(phi))
        })
        .collect()
}

/// The pupil rule: [`RADIAL_NODES`] radii by [`ANGULAR_NODES`] angles ([`PupilWeighting`]).
fn rule() -> &'static (Nodes, Nodes) {
    static RULE: OnceLock<(Nodes, Nodes)> = OnceLock::new();
    RULE.get_or_init(|| (legendre(RADIAL_NODES), circle(ANGULAR_NODES)))
}

/// `E_w[u / (1 − γ·u)]` and `E_w[u uᵀ / (1 − γ·u)²]` over the unit disc by the product rule of
/// `radial` (Gauss–Legendre on `[0, 1]`) and `angles`.
fn moments_by(
    radial: &[(f64, f64)],
    angles: &[(f64, f64)],
    gamma: &Vector2<f64>,
    weight: impl Fn([f64; 2]) -> f64,
) -> (Vector2<f64>, Matrix2<f64>) {
    // Scalars in the loop: it runs 512 times per footprint.
    let (gx, gy) = (gamma.x, gamma.y);
    let (mut m0, mut m1x, mut m1y, mut mxx, mut mxy, mut myy) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for &(r, wr) in radial {
        for &(c, s) in angles {
            let (ux, uy) = (r * c, r * s);
            let w = wr * r * weight([ux, uy]);
            let k = 1.0 / (1.0 - gx * ux - gy * uy);
            let (qx, qy) = (ux * k, uy * k);
            m0 += w;
            m1x += qx * w;
            m1y += qy * w;
            mxx += qx * qx * w;
            mxy += qx * qy * w;
            myy += qy * qy * w;
        }
    }
    (
        Vector2::new(m1x, m1y) / m0,
        Matrix2::new(mxx, mxy, mxy, myy) / m0,
    )
}

/// The weighted moments `E_w[u / (1 − γ·u)]` and `E_w[u uᵀ / (1 − γ·u)²]` over the unit disc
/// ([`PupilWeighting`]), by the pupil rule.
pub(crate) fn weighted_moments(
    gamma: &Vector2<f64>,
    weight: impl Fn([f64; 2]) -> f64,
) -> (Vector2<f64>, Matrix2<f64>) {
    let (radial, angles) = rule();
    moments_by(radial, angles, gamma, weight)
}

impl Weight {
    /// The weighted moments of [`weighted_moments`] under this weight.
    pub(crate) fn moments(&self, gamma: &Vector2<f64>) -> (Vector2<f64>, Matrix2<f64>) {
        weighted_moments(gamma, |u| self.at(u))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The closed-form uniform moments (`psf`'s).
    fn uniform(gamma: &Vector2<f64>) -> (Vector2<f64>, Matrix2<f64>) {
        let s = (1.0 - gamma.norm_squared()).sqrt();
        let a = 1.0 / ((1.0 + s) * (1.0 + s));
        let second =
            (Matrix2::identity() + gamma * gamma.transpose() * (2.0 / (s * (1.0 + s)))) * a;
        (gamma * a, second)
    }

    /// The same moments by a rule `k` times finer in both directions.
    fn finer(gamma: &Vector2<f64>, weight: &Weight, k: usize) -> (Vector2<f64>, Matrix2<f64>) {
        moments_by(
            &legendre(RADIAL_NODES * k),
            &circle(ANGULAR_NODES * k),
            gamma,
            |u| weight.at(u),
        )
    }

    #[test]
    fn the_rule_reproduces_the_closed_form_uniform_moments() {
        for gamma in [
            Vector2::new(0.0, 0.0),
            Vector2::new(0.1, -0.05),
            Vector2::new(-0.3, 0.4),
            Vector2::new(0.5, 0.0),
        ] {
            let (m1, m2) = weighted_moments(&gamma, |_| 1.0);
            let (e1, e2) = uniform(&gamma);
            assert!((m1 - e1).norm() < 1e-14, "{gamma:?}: {m1:?} vs {e1:?}");
            assert!((m2 - e2).norm() < 1e-14, "{gamma:?}: {m2:?} vs {e2:?}");
        }
    }

    #[test]
    fn the_rule_converges_at_the_refusal_limits() {
        // A point just over 4 pupil radii from the pupil, far off axis, and |γ| = 1/2: the rule
        // against one four times finer in both directions.
        let rho = 1.0;
        let x = Point3::new(2.8, 1.5, 2.2);
        for weighting in [
            PupilWeighting::PointSource,
            PupilWeighting::Lambertian {
                normal: Vector3::new(-0.3, -0.2, -1.0),
            },
        ] {
            let x = x * (4.0001 / x.coords.norm());
            let weight = Weight::new(&weighting, &x, 0.0, rho).unwrap().unwrap();
            for gamma in [Vector2::new(0.0, 0.0), Vector2::new(0.3, -0.4)] {
                let (m1, m2) = weight.moments(&gamma);
                let (f1, f2) = finer(&gamma, &weight, 4);
                assert!(
                    (m1 - f1).norm() < 1e-14,
                    "{weighting:?} {gamma:?}: {m1:?} vs {f1:?}"
                );
                assert!(
                    (m2 - f2).norm() < 1e-14,
                    "{weighting:?} {gamma:?}: {m2:?} vs {f2:?}"
                );
            }
        }
    }

    #[test]
    fn points_too_close_and_surfaces_facing_away_are_refused() {
        let rho = 0.002;
        let close = Point3::new(0.0, 0.0, 3.9 * rho);
        assert!(Weight::new(&PupilWeighting::PointSource, &close, 0.0, rho).is_err());
        let far = Point3::new(0.0, 0.0, 0.2);
        for normal in [
            Vector3::new(0.0, 0.0, 1.0),
            Vector3::zeros(),
            Vector3::new(1.0, 0.0, -0.001),
        ] {
            let lambertian = PupilWeighting::Lambertian { normal };
            assert!(
                Weight::new(&lambertian, &far, 0.0, rho).is_err(),
                "{normal:?}"
            );
        }
        assert!(
            Weight::new(&PupilWeighting::Uniform, &close, 0.0, rho)
                .unwrap()
                .is_none()
        );
    }
}
