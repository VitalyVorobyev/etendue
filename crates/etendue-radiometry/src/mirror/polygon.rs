//! Plane polygons for the mirror footprint: area, clipping by a half-plane and by a convex
//! window (Sutherland–Hodgman), the area a polygon shares with a disc, and its distance range from
//! the origin.
//!
//! A polygon is its vertices in order, `[x, y]` each, the last joined to the first. The subject of
//! a clip may be non-convex (a field of view with barrel distortion): Sutherland–Hodgman then can
//! leave zero-width bridges along the window's edges, which add nothing to an area.

/// A point of the plane.
pub type Pt = [f64; 2];

fn cross(a: Pt, b: Pt) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}

fn lerp(a: Pt, b: Pt, t: f64) -> Pt {
    [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
}

/// The signed area: positive for counter-clockwise vertices.
#[must_use]
pub fn polygon_area(poly: &[Pt]) -> f64 {
    let n = poly.len();
    (0..n)
        .map(|i| cross(poly[i], poly[(i + 1) % n]))
        .sum::<f64>()
        * 0.5
}

/// The part of `poly` where `a·x + b·y + c ≥ 0`.
#[must_use]
pub fn clip_half_plane(poly: &[Pt], [a, b, c]: [f64; 3]) -> Vec<Pt> {
    let side = |p: Pt| a * p[0] + b * p[1] + c;
    let n = poly.len();
    let mut out = Vec::with_capacity(n + 2);
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            out.push(lerp(p, q, sp / (sp - sq)));
        }
    }
    out
}

/// The part of `poly` inside the convex `window` (either orientation).
#[must_use]
pub fn clip_convex(poly: &[Pt], window: &[Pt]) -> Vec<Pt> {
    let flip = if polygon_area(window) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let n = window.len();
    let mut out = poly.to_vec();
    for i in 0..n {
        if out.is_empty() {
            break;
        }
        let (w0, w1) = (window[i], window[(i + 1) % n]);
        // Left of w0 → w1 (inside a counter-clockwise window): cross(w1 − w0, p − w0) ≥ 0.
        let (a, b) = (-(w1[1] - w0[1]) * flip, (w1[0] - w0[0]) * flip);
        out = clip_half_plane(&out, [a, b, -(a * w0[0] + b * w0[1])]);
    }
    out
}

/// The signed area of the triangle `(0, p, q)` inside the disc of `radius` about the origin.
fn triangle_in_disc(p: Pt, q: Pt, radius: f64) -> f64 {
    let d = sub(q, p);
    let (aa, bb, cc) = (dot(d, d), 2.0 * dot(p, d), dot(p, p) - radius * radius);
    if aa <= 0.0 {
        return 0.0;
    }
    let mut ts = [0.0, 1.0, 1.0, 1.0];
    let mut n = 1;
    let disc = bb * bb - 4.0 * aa * cc;
    if disc > 0.0 {
        let root = disc.sqrt();
        for t in [(-bb - root) / (2.0 * aa), (-bb + root) / (2.0 * aa)] {
            if t > 0.0 && t < 1.0 {
                ts[n] = t;
                n += 1;
            }
        }
    }
    ts[n] = 1.0;
    let r2 = radius * radius;
    (0..n)
        .map(|k| {
            let (a, b) = (lerp(p, q, ts[k]), lerp(p, q, ts[k + 1]));
            let mid = lerp(p, q, 0.5 * (ts[k] + ts[k + 1]));
            if dot(mid, mid) <= r2 {
                0.5 * cross(a, b)
            } else {
                0.5 * r2 * libm::atan2(cross(a, b), dot(a, b))
            }
        })
        .sum()
}

/// The signed area `poly` shares with the disc of `radius` about the origin (the sign of
/// [`polygon_area`]): the sum over its edges of each triangle with the origin cut by the disc.
#[must_use]
pub fn polygon_disc_area(poly: &[Pt], radius: f64) -> f64 {
    if radius <= 0.0 {
        return 0.0;
    }
    let n = poly.len();
    (0..n)
        .map(|i| triangle_in_disc(poly[i], poly[(i + 1) % n], radius))
        .sum()
}

/// Whether `p` is inside `poly` (even–odd rule).
#[must_use]
pub fn polygon_contains(poly: &[Pt], p: Pt) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The nearest and farthest distance of `poly`'s region from the origin: `0` nearest when the
/// origin is inside it. `None` for an empty polygon.
#[must_use]
pub fn polygon_radius_range(poly: &[Pt]) -> Option<[f64; 2]> {
    if poly.is_empty() {
        return None;
    }
    let far = poly.iter().map(|p| dot(*p, *p)).fold(0.0, f64::max).sqrt();
    if polygon_contains(poly, [0.0, 0.0]) {
        return Some([0.0, far]);
    }
    let n = poly.len();
    let near = (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let d = sub(b, a);
            let len2 = dot(d, d);
            let t = if len2 > 0.0 {
                (-dot(a, d) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let c = lerp(a, b, t);
            dot(c, c)
        })
        .fold(f64::INFINITY, f64::min)
        .sqrt();
    Some([near, far])
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f64::consts::PI;

    fn square(c: Pt, half: f64) -> Vec<Pt> {
        vec![
            [c[0] - half, c[1] - half],
            [c[0] + half, c[1] - half],
            [c[0] + half, c[1] + half],
            [c[0] - half, c[1] + half],
        ]
    }

    /// A deterministic sequence in `[0, 1)` (no `rand` in the kernel's tests).
    fn lcg(state: &mut u64) -> f64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*state >> 11) as f64 / (1u64 << 53) as f64
    }

    #[test]
    fn areas_and_clips_of_squares() {
        let s = square([0.0, 0.0], 1.0);
        assert_eq!(polygon_area(&s), 4.0);
        let rev: Vec<Pt> = s.iter().rev().copied().collect();
        assert_eq!(polygon_area(&rev), -4.0);
        // Half of it right of x = 0.5.
        assert!((polygon_area(&clip_half_plane(&s, [1.0, 0.0, -0.5])) - 1.0).abs() < 1e-15);
        // Two squares overlapping in a 1 × 1 corner, the window in either orientation.
        let w = square([1.0, 1.0], 1.0);
        let a = polygon_area(&clip_convex(&s, &w));
        assert!((a - 1.0).abs() < 1e-15, "{a} {:?}", clip_convex(&s, &w));
        let w_rev: Vec<Pt> = w.iter().rev().copied().collect();
        assert!((polygon_area(&clip_convex(&s, &w_rev)) - 1.0).abs() < 1e-15);
        assert!(clip_convex(&s, &square([5.0, 0.0], 1.0)).is_empty());
    }

    #[test]
    fn a_non_convex_subject_keeps_its_area() {
        // An L (area 3) inside a large window, and cut by x ≤ 1.
        let l = vec![
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        assert_eq!(
            polygon_area(&clip_convex(&l, &square([1.0, 1.0], 5.0))),
            3.0
        );
        let left = clip_half_plane(&l, [-1.0, 0.0, 1.0]);
        assert!((polygon_area(&left) - 2.0).abs() < 1e-15);
    }

    #[test]
    fn a_disc_and_polygons_in_closed_form() {
        let r = 0.7;
        // A square that holds the disc: the disc's area.
        assert!((polygon_disc_area(&square([0.0, 0.0], 2.0), r) - PI * r * r).abs() < 1e-14);
        // A square inside the disc: its own area.
        assert!((polygon_disc_area(&square([0.0, 0.0], 0.3), r) - 0.36).abs() < 1e-15);
        // A half-plane through the centre: half the disc.
        let half = vec![[0.0, -2.0], [2.0, -2.0], [2.0, 2.0], [0.0, 2.0]];
        assert!((polygon_disc_area(&half, r) - 0.5 * PI * r * r).abs() < 1e-14);
        // A strip x ≥ d: the circular segment r² acos(d/r) − d √(r² − d²).
        let d = 0.25;
        let strip = vec![[d, -2.0], [2.0, -2.0], [2.0, 2.0], [d, 2.0]];
        let segment = r * r * (d / r).acos() - d * (r * r - d * d).sqrt();
        assert!((polygon_disc_area(&strip, r) - segment).abs() < 1e-14);
        // Far away: nothing.
        assert!(polygon_disc_area(&square([5.0, 5.0], 0.5), r).abs() < 1e-15);
    }

    #[test]
    fn the_disc_area_matches_a_count() {
        // Random quadrilaterals (convex or not, never self-crossing: a star about an inner
        // point), against a fine grid count.
        let mut s = 7;
        for _ in 0..12 {
            let c = [lcg(&mut s) - 0.5, lcg(&mut s) - 0.5];
            let poly: Vec<Pt> = (0..5)
                .map(|k| {
                    let a = 2.0 * PI * (f64::from(k) + 0.8 * lcg(&mut s)) / 5.0;
                    let rho = 0.2 + 0.8 * lcg(&mut s);
                    [c[0] + rho * a.cos(), c[1] + rho * a.sin()]
                })
                .collect();
            let r = 0.3 + 0.6 * lcg(&mut s);
            let n = 1200;
            let h = 4.0 / f64::from(n);
            let mut count = 0.0;
            for i in 0..n {
                for j in 0..n {
                    let p = [
                        -2.0 + (f64::from(i) + 0.5) * h,
                        -2.0 + (f64::from(j) + 0.5) * h,
                    ];
                    if dot(p, p) <= r * r && polygon_contains(&poly, p) {
                        count += h * h;
                    }
                }
            }
            let closed = polygon_disc_area(&poly, r);
            assert!(
                (closed - count).abs() < 3e-3 * PI * r * r,
                "{closed} vs {count}"
            );
        }
    }

    #[test]
    fn the_radius_range() {
        assert_eq!(polygon_radius_range(&[]), None);
        let [near, far] = polygon_radius_range(&square([0.0, 0.0], 1.0)).unwrap();
        assert_eq!(near, 0.0);
        assert!((far - 2f64.sqrt()).abs() < 1e-15);
        let [near, far] = polygon_radius_range(&square([3.0, 0.0], 1.0)).unwrap();
        assert!((near - 2.0).abs() < 1e-15);
        assert!((far - 17f64.sqrt()).abs() < 1e-15);
    }
}
