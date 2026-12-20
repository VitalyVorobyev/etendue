//! The irradiance a flat polygon of uniform radiance puts on a surface element: Lambert's
//! formula, with the polygon cut at the element's horizon.
//!
//! For an element at `p` with unit normal `n` and a polygon with vertices `vₖ` that lies wholly
//! in front of it,
//!
//! ```text
//! E / L = ½ | Σₖ γₖ · n·Γₖ |,     Γₖ = (rₖ × rₖ₊₁) / |rₖ × rₖ₊₁|,   rₖ = vₖ − p,
//! ```
//!
//! `γₖ` the angle the edge `k` subtends at `p`. It is exact (the contour integral of the
//! cosine-weighted solid angle), at any distance: no quadrature, so a thin strip next to a wall
//! is not a special case. A polygon that crosses the element's horizon is first cut by the plane
//! `n·(x − p) = 0` (Sutherland–Hodgman); what lies behind adds nothing. A polygon in the horizon
//! plane itself is the caller's to leave out (the formula gives it the solid angle it subtends
//! there, 2π inside it).

use nalgebra::{Point3, Vector3};

/// The most vertices a quadrilateral has after one cut.
const MAX_VERTICES: usize = 6;

/// `E / L` (in sr) at `p`, on an element of unit `normal`, of the convex quadrilateral
/// `corners` (in order, either way round) of uniform radiance. The polygon's own facing is the
/// caller's business.
pub(super) fn quad_irradiance(
    corners: &[Point3<f64>; 4],
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let mut r = [Vector3::zeros(); MAX_VERTICES];
    let mut n = 0;
    for k in 0..4 {
        let (a, b) = (corners[k] - p, corners[(k + 1) % 4] - p);
        let (ha, hb) = (normal.dot(&a), normal.dot(&b));
        if ha >= 0.0 {
            r[n] = a;
            n += 1;
        }
        if (ha >= 0.0) != (hb >= 0.0) {
            r[n] = a + (b - a) * (ha / (ha - hb));
            n += 1;
        }
    }
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for k in 0..n {
        let (a, b) = (r[k], r[(k + 1) % n]);
        let cross = a.cross(&b);
        let len = cross.norm();
        if len > 0.0 {
            sum += libm::atan2(len, a.dot(&b)) * normal.dot(&cross) / len;
        }
    }
    0.5 * sum.abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::PI;

    fn square(half: f64, z: f64) -> [Point3<f64>; 4] {
        [
            Point3::new(-half, -half, z),
            Point3::new(half, -half, z),
            Point3::new(half, half, z),
            Point3::new(-half, half, z),
        ]
    }

    #[test]
    fn a_square_over_its_centre() {
        // A parallel element under the centre of a square of half-side a at height h:
        // E/L = 4 · a/√(a² + h²) · atan(a/√(a² + h²)).
        let (a, h): (f64, f64) = (0.3, 0.4);
        let s = a / a.hypot(h);
        let closed = 4.0 * s * s.atan();
        let e = quad_irradiance(&square(a, h), &Point3::origin(), &Vector3::z());
        assert!((e - closed).abs() < 1e-14, "{e} {closed}");
        // A huge square is the whole hemisphere: π.
        let all = quad_irradiance(&square(1e6, 1.0), &Point3::origin(), &Vector3::z());
        assert!((all - PI).abs() < 1e-5);
    }

    #[test]
    fn the_horizon_cuts_the_polygon() {
        // An element whose normal is horizontal sees half of a square overhead, and the two
        // halves of any split add up for an element that sees both.
        let sq = square(0.5, 0.2);
        let p = Point3::origin();
        let tilted = Vector3::new(1.0, 0.0, 0.0);
        let half = [
            Point3::new(0.0, -0.5, 0.2),
            Point3::new(0.5, -0.5, 0.2),
            Point3::new(0.5, 0.5, 0.2),
            Point3::new(0.0, 0.5, 0.2),
        ];
        let cut = quad_irradiance(&sq, &p, &tilted);
        assert!(cut > 0.0);
        assert!((cut - quad_irradiance(&half, &p, &tilted)).abs() < 1e-14);
        // Wholly behind: nothing.
        assert_eq!(quad_irradiance(&sq, &p, &-Vector3::z()), 0.0);
    }
}
