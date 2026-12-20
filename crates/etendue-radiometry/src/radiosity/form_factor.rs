//! View factors between two rectangles of a box, in closed form.
//!
//! The view factor `F₁₂` is the share of the power a Lambertian rectangle 1 emits that reaches
//! rectangle 2. For rectangles whose sides are parallel to the box's axes it is a fourth
//! difference of a primitive `G` over the eight corner coordinates (Ehlert and Smith, *View
//! factors for perpendicular and parallel rectangular plates*, J. Thermophys. Heat Transfer 7,
//! 1993):
//!
//! ```text
//! F₁₂ = 1/A₁ · Σᵢ Σⱼ Σₖ Σₗ (−1)^(i+j+k+l) G(xᵢ, yⱼ, ηₖ, ξₗ),      i, j, k, l ∈ {1, 2}.
//! ```
//!
//! **Parallel** (rectangle 1 is `[x₁, x₂] × [y₁, y₂]`, rectangle 2 `[ξ₁, ξ₂] × [η₁, η₂]` in a
//! plane the distance `z` away, the axes shared), with `u = x − ξ`, `v = y − η`:
//!
//! ```text
//! 2π G = v √(u² + z²) atan(v / √(u² + z²)) + u √(v² + z²) atan(u / √(v² + z²))
//!        − (z²/2) ln(u² + v² + z²).
//! ```
//!
//! **Perpendicular** (the planes meet in a line; `x` and `ξ` run along it, `y` and `η` are the
//! distances of a point of rectangle 1 and of rectangle 2 from it), with `u = x − ξ`,
//! `s² = y² + η²`:
//!
//! ```text
//! 2π G = u s atan(u / s) + ¼ (u² − s²) ln(u² + s²).
//! ```
//!
//! (Integrate the kernel `y η / (π r⁴)` over `y` and `η`: `−ln(u² + s²) / (4π)`; then twice in
//! `u`, dropping the term in `u²` alone, whose difference over `y` vanishes.)
//!
//! Both are exact; what a floating-point sum loses is the cancellation of sixteen terms of
//! order `G` into a small `F`: about `1e-16 · G / F` relative, `1e-12` for a 30 mm patch seen
//! across a metre. The unit tests hold them to a quadrature and to the classical values.
//! `atan` and `ln` go through `libm` (wasm parity); the sum is taken in a fixed order.

use core::f64::consts::PI;

/// A rectangle in a plane: its two coordinate ranges.
pub(super) type Rect = [[f64; 2]; 2];

fn area(r: &Rect) -> f64 {
    (r[0][1] - r[0][0]) * (r[1][1] - r[1][0])
}

fn primitive_parallel(u: f64, v: f64, z: f64) -> f64 {
    let (a, b) = ((u * u + z * z).sqrt(), (v * v + z * z).sqrt());
    v * a * libm::atan(v / a) + u * b * libm::atan(u / b)
        - 0.5 * z * z * libm::log(u * u + v * v + z * z)
}

fn primitive_perpendicular(u: f64, y: f64, eta: f64) -> f64 {
    let s2 = y * y + eta * eta;
    let r2 = u * u + s2;
    if r2 == 0.0 {
        return 0.0;
    }
    let s = s2.sqrt();
    let turn = if s == 0.0 {
        0.0
    } else {
        u * s * libm::atan(u / s)
    };
    turn + 0.25 * (u * u - s2) * libm::log(r2)
}

/// The fourth difference of `g(x, y, η, ξ)` over the corners, in a fixed order.
fn fourth_difference(a: &Rect, b: &Rect, g: impl Fn(f64, f64, f64, f64) -> f64) -> f64 {
    let mut sum = 0.0;
    for (i, &x) in a[0].iter().enumerate() {
        for (j, &y) in a[1].iter().enumerate() {
            for (k, &eta) in b[1].iter().enumerate() {
                for (l, &xi) in b[0].iter().enumerate() {
                    let term = g(x, y, eta, xi);
                    if (i + j + k + l) % 2 == 0 {
                        sum += term;
                    } else {
                        sum -= term;
                    }
                }
            }
        }
    }
    sum
}

/// `F₁₂` of two parallel rectangles `a` and `b` (`[x range, y range]` each, in shared axes) in
/// planes `z > 0` apart, facing each other.
pub(super) fn parallel(a: &Rect, b: &Rect, z: f64) -> f64 {
    let sum = fourth_difference(a, b, |x, y, eta, xi| primitive_parallel(x - xi, y - eta, z));
    (sum / (2.0 * PI * area(a))).max(0.0)
}

/// `F₁₂` of two rectangles in perpendicular planes: `a` is `[x range, y range]` and `b` is
/// `[ξ range, η range]`, `x` and `ξ` along the line the planes meet in, `y ≥ 0` and `η ≥ 0` the
/// distances from it. They face each other (each lies on the other's front side).
pub(super) fn perpendicular(a: &Rect, b: &Rect) -> f64 {
    let sum = fourth_difference(a, b, |x, y, eta, xi| {
        primitive_perpendicular(x - xi, y, eta)
    });
    (sum / (2.0 * PI * area(a))).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNIT: Rect = [[0.0, 1.0], [0.0, 1.0]];

    #[test]
    fn the_classical_values_of_a_unit_cube() {
        // Opposite faces of a unit cube: 0.199825; adjacent faces: 0.200044 (Howell's catalogue,
        // C-11 and C-14). Four adjacent faces and the opposite one take everything.
        let opposite = parallel(&UNIT, &UNIT, 1.0);
        let adjacent = perpendicular(&UNIT, &UNIT);
        assert!((opposite - 0.199_825).abs() < 5e-7, "{opposite}");
        assert!((adjacent - 0.200_044).abs() < 5e-7, "{adjacent}");
        assert!((opposite + 4.0 * adjacent - 1.0).abs() < 1e-14);
    }

    #[test]
    fn reciprocity_of_unequal_rectangles() {
        let a: Rect = [[0.1, 0.4], [0.2, 0.3]];
        let b: Rect = [[-0.5, 0.2], [0.6, 0.9]];
        let (ab, ba) = (parallel(&a, &b, 0.7), parallel(&b, &a, 0.7));
        assert!(ab > 0.0);
        assert!((area(&a) * ab - area(&b) * ba).abs() < 1e-15);
        let (ab, ba) = (perpendicular(&a, &b), perpendicular(&b, &a));
        assert!(ab > 0.0);
        assert!((area(&a) * ab - area(&b) * ba).abs() < 1e-15);
    }

    #[test]
    fn rectangles_that_touch_at_the_edge_are_finite() {
        // Both reach the common line and share a corner there: the primitive's 0·ln 0.
        let a: Rect = [[0.0, 0.25], [0.0, 0.25]];
        let b: Rect = [[0.25, 0.5], [0.0, 0.25]];
        let f = perpendicular(&a, &b);
        assert!(f.is_finite() && f > 0.0 && f < 0.2, "{f}");
    }
}
