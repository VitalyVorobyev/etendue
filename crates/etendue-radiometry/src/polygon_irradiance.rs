//! The irradiance a flat polygon of uniform radiance puts on a surface element: Lambert's
//! formula, with the polygon cut at the element's horizon (ADR 0013, B3).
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
//! `n·(x − p) = 0` (Sutherland–Hodgman); what lies behind adds nothing. The cut of a non-convex
//! polygon may join its pieces along the horizon line by edges run there and back, whose terms
//! cancel, so the formula holds for any simple polygon. A polygon in the horizon plane itself is
//! the caller's to leave out (the formula gives it the solid angle it subtends there, 2π inside
//! it).
//!
//! [`polygon_irradiance`] is the one-sided emitter: it emits into the side its vertices' order
//! points to (counter-clockwise seen from the front, the Newell normal), and an element behind
//! or in its plane gets nothing. The box radiosity's walls use the formula without the facing
//! test (`contour_irradiance`), since a wall patch's facing is the box's business.

use nalgebra::{Point3, Vector3};

/// Vertices kept on the stack: a polygon of up to eight cut once has at most sixteen.
const STACK_VERTICES: usize = 16;

/// The irradiance (W/m²) a flat Lambertian polygon of uniform `radiance` (W/(m²·sr)) with the
/// `vertices` of a simple polygon in order puts on a surface element at `p` of unit `normal`
/// (module docs). The polygon emits into the side its Newell normal points to (vertices
/// counter-clockwise seen from that side); an element behind it or in its plane, or fewer than
/// three vertices, gets `0`. The part behind the element's own plane is cut off.
#[must_use]
pub fn polygon_irradiance(
    radiance: f64,
    vertices: &[Point3<f64>],
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let Some(v0) = vertices.first() else {
        return 0.0;
    };
    if vertices.len() < 3 {
        return 0.0;
    }
    let mut face = Vector3::zeros();
    for k in 0..vertices.len() {
        let (a, b) = (vertices[k] - v0, vertices[(k + 1) % vertices.len()] - v0);
        face += a.cross(&b);
    }
    if face.dot(&(p - v0)) <= 0.0 {
        return 0.0;
    }
    radiance * contour_irradiance(vertices, p, normal)
}

/// `E / L` (in sr) at `p`, on an element of unit `normal`, of the polygon `vertices` (in order,
/// either way round) of uniform radiance, cut at the element's horizon. The polygon's own facing
/// is the caller's business.
pub(crate) fn contour_irradiance(
    vertices: &[Point3<f64>],
    p: &Point3<f64>,
    normal: &Vector3<f64>,
) -> f64 {
    let n = vertices.len();
    if 2 * n <= STACK_VERTICES {
        let mut buf = [Vector3::zeros(); STACK_VERTICES];
        contour_into(vertices, p, normal, &mut buf)
    } else {
        let mut buf = vec![Vector3::zeros(); 2 * n];
        contour_into(vertices, p, normal, &mut buf)
    }
}

/// The cut and the contour sum, with `buf` of at least twice the vertices.
fn contour_into(
    vertices: &[Point3<f64>],
    p: &Point3<f64>,
    normal: &Vector3<f64>,
    buf: &mut [Vector3<f64>],
) -> f64 {
    let count = vertices.len();
    let mut n = 0;
    for k in 0..count {
        let (a, b) = (vertices[k] - p, vertices[(k + 1) % count] - p);
        let (ha, hb) = (normal.dot(&a), normal.dot(&b));
        if ha >= 0.0 {
            buf[n] = a;
            n += 1;
        }
        if (ha >= 0.0) != (hb >= 0.0) {
            buf[n] = a + (b - a) * (ha / (ha - hb));
            n += 1;
        }
    }
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0;
    for k in 0..n {
        let (a, b) = (buf[k], buf[(k + 1) % n]);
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

    /// `E/L = ∫ cos θ_e max(0, cos θ_r) / d² dA` over the polygon `[x0, x1] × [y0, y1]` at
    /// `z = 0` (emitting into +z), by the midpoint rule.
    fn quadrature(rect: [f64; 4], p: &Point3<f64>, n: &Vector3<f64>) -> f64 {
        let m = 800;
        let (dx, dy) = (
            (rect[1] - rect[0]) / f64::from(m),
            (rect[3] - rect[2]) / f64::from(m),
        );
        let mut e = 0.0;
        for i in 0..m {
            for j in 0..m {
                let q = Vector3::new(
                    rect[0] + (f64::from(i) + 0.5) * dx,
                    rect[2] + (f64::from(j) + 0.5) * dy,
                    0.0,
                );
                let d = q - p.coords;
                let d2 = d.norm_squared();
                let cos_r = n.dot(&d);
                if cos_r > 0.0 {
                    e += -d.z * cos_r / (d2 * d2) * dx * dy;
                }
            }
        }
        e
    }

    #[test]
    fn a_square_over_its_centre() {
        // A parallel element under the centre of a square of half-side a at height h:
        // E/L = 4 · a/√(a² + h²) · atan(a/√(a² + h²)).
        let (a, h): (f64, f64) = (0.3, 0.4);
        let s = a / a.hypot(h);
        let closed = 4.0 * s * s.atan();
        let e = contour_irradiance(&square(a, h), &Point3::origin(), &Vector3::z());
        assert!((e - closed).abs() < 1e-14, "{e} {closed}");
        // A huge square is the whole hemisphere: π.
        let all = contour_irradiance(&square(1e6, 1.0), &Point3::origin(), &Vector3::z());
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
        let cut = contour_irradiance(&sq, &p, &tilted);
        assert!(cut > 0.0);
        assert!((cut - contour_irradiance(&half, &p, &tilted)).abs() < 1e-14);
        // Wholly behind: nothing.
        assert_eq!(contour_irradiance(&sq, &p, &-Vector3::z()), 0.0);
    }

    #[test]
    fn a_one_sided_polygon_against_a_quadrature_with_the_horizon() {
        // A 0.2 × 0.1 m rectangle at z = 0 emitting up (counter-clockwise seen from +z);
        // elements 0.15 m above, level, tilted 20°, and tilted 70° so the horizon cuts it.
        let rect = [
            Point3::new(-0.1, -0.05, 0.0),
            Point3::new(0.1, -0.05, 0.0),
            Point3::new(0.1, 0.05, 0.0),
            Point3::new(-0.1, 0.05, 0.0),
        ];
        let tilt = |deg: f64| {
            let t = deg.to_radians();
            Vector3::new(0.0, t.sin(), -t.cos())
        };
        for (p, n) in [
            (Point3::new(0.0, 0.0, 0.15), -Vector3::z()),
            (Point3::new(0.07, -0.03, 0.15), tilt(20.0)),
            (Point3::new(0.02, 0.01, 0.05), tilt(70.0)),
            (Point3::new(-0.05, 0.12, 0.03), tilt(-60.0)),
        ] {
            let closed = polygon_irradiance(2.0, &rect, &p, &n);
            let reference = 2.0 * quadrature([-0.1, 0.1, -0.05, 0.05], &p, &n);
            assert!(
                (closed / reference - 1.0).abs() < 1e-4,
                "{p:?} {n:?}: {closed} vs {reference}"
            );
        }
        // Behind the emitting face, or the vertices reversed (it then faces down): nothing.
        let above = Point3::new(0.0, 0.0, 0.15);
        let below = Point3::new(0.0, 0.0, -0.15);
        assert_eq!(polygon_irradiance(2.0, &rect, &below, &Vector3::z()), 0.0);
        let mut reversed = rect;
        reversed.reverse();
        assert_eq!(
            polygon_irradiance(2.0, &reversed, &above, &-Vector3::z()),
            0.0
        );
        assert!(polygon_irradiance(2.0, &reversed, &below, &Vector3::z()) > 0.0);
    }

    #[test]
    fn an_n_gon_and_a_concave_one() {
        // A regular 64-gon tends to the disc: E/L = π R²/(R² + h²) on its axis.
        let (r, h) = (0.3_f64, 0.2_f64);
        let ngon: Vec<Point3<f64>> = (0..64)
            .map(|k| {
                let a = 2.0 * PI * f64::from(k) / 64.0;
                Point3::new(r * a.cos(), r * a.sin(), 0.0)
            })
            .collect();
        let e = polygon_irradiance(1.0, &ngon, &Point3::new(0.0, 0.0, h), &-Vector3::z());
        // The 64-gon's area is (64/2π) sin(2π/64) of the disc's.
        let disc = PI * r * r / (r * r + h * h);
        assert!((e / disc - 1.0).abs() < 2e-3, "{e} vs {disc}");
        // An L of three unit squares is the sum of its squares, cut by a tilted horizon or not.
        let l_shape = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
            Point3::new(2.0, 1.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(1.0, 2.0, 0.0),
            Point3::new(0.0, 2.0, 0.0),
        ];
        let sq = |x: f64, y: f64| {
            [
                Point3::new(x, y, 0.0),
                Point3::new(x + 1.0, y, 0.0),
                Point3::new(x + 1.0, y + 1.0, 0.0),
                Point3::new(x, y + 1.0, 0.0),
            ]
        };
        let p = Point3::new(1.3, 1.4, 0.6);
        for n in [-Vector3::z(), Vector3::new(0.6, 0.48, -0.64)] {
            let whole = polygon_irradiance(1.0, &l_shape, &p, &n);
            let parts: f64 = [sq(0.0, 0.0), sq(1.0, 0.0), sq(0.0, 1.0)]
                .iter()
                .map(|s| polygon_irradiance(1.0, s, &p, &n))
                .sum();
            assert!((whole - parts).abs() < 1e-13, "{n:?}: {whole} vs {parts}");
        }
    }
}
