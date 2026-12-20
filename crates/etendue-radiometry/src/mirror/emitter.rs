//! A flat emitter in its own frame (`z = 0`, emitting along +Z): where it emits and how much, the
//! area a footprint shares with it, where its hard edges are, and the irradiance it puts on a
//! point.

use core::f64::consts::{PI, TAU};

use nalgebra::{Point3, Vector3};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::super::annulus_taper::taper_profile;
use super::super::polygon_irradiance::polygon_irradiance;
use super::super::tilted::tapered_annulus_irradiance_at;
use super::polygon::{Pt, clip_convex, polygon_area, polygon_disc_area, polygon_radius_range};

/// Sectors of the polygons an annulus's share of a footprint is drawn with.
const SECTORS: usize = 96;

/// A flat Lambertian emitter's shape, in its frame's `z = 0` plane, centred on the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
#[non_exhaustive]
pub enum EmitterShape {
    /// A ring between `inner_m < outer_m`, its radiance rolling off over `taper_m` =
    /// `[inner, outer]` widths at its edges (`0`: a hard edge; `annulus_taper`).
    Annulus {
        /// Inner radius, metres.
        inner_m: f64,
        /// Outer radius, metres.
        outer_m: f64,
        /// Ramp widths at the inner and the outer edge, metres.
        taper_m: [f64; 2],
    },
    /// A rectangle of `size_m` = `[x, y]`, hard-edged.
    Rectangle {
        /// Extent along x and y, metres.
        size_m: [f64; 2],
    },
}

impl EmitterShape {
    /// A ring between `inner_m < outer_m` with ramps of `taper_m` = `[inner, outer]` widths.
    #[must_use]
    pub const fn annulus(inner_m: f64, outer_m: f64, taper_m: [f64; 2]) -> Self {
        Self::Annulus {
            inner_m,
            outer_m,
            taper_m,
        }
    }

    /// A hard-edged rectangle of `size_m` = `[x, y]`.
    #[must_use]
    pub const fn rectangle(size_m: [f64; 2]) -> Self {
        Self::Rectangle { size_m }
    }

    /// The radiance at `uv` relative to the shape's full radiance, in `[0, 1]`.
    #[must_use]
    pub fn relative_radiance(&self, uv: Pt) -> f64 {
        match *self {
            Self::Annulus {
                inner_m,
                outer_m,
                taper_m,
            } => taper_profile(
                inner_m,
                outer_m,
                taper_m,
                (uv[0] * uv[0] + uv[1] * uv[1]).sqrt(),
            ),
            Self::Rectangle { size_m } => f64::from(u8::from(
                uv[0].abs() <= 0.5 * size_m[0] && uv[1].abs() <= 0.5 * size_m[1],
            )),
        }
    }

    fn corners(size_m: [f64; 2]) -> [Pt; 4] {
        let [hx, hy] = [0.5 * size_m[0], 0.5 * size_m[1]];
        [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
    }

    /// The area `footprint` shares with the emitting region (`|·|`, either orientation).
    #[must_use]
    pub fn overlap_area(&self, footprint: &[Pt]) -> f64 {
        match *self {
            Self::Annulus {
                inner_m, outer_m, ..
            } => match polygon_radius_range(footprint) {
                // Wholly in the hole or beyond the ring (the sums below would leave rounding).
                Some([near, far]) if far > inner_m && near < outer_m => {
                    (polygon_disc_area(footprint, outer_m) - polygon_disc_area(footprint, inner_m))
                        .abs()
                }
                _ => 0.0,
            },
            Self::Rectangle { size_m } => {
                polygon_area(&clip_convex(footprint, &Self::corners(size_m))).abs()
            }
        }
    }

    /// `footprint`'s share of the emitting region as convex pieces, for drawing: an annulus is cut
    /// into 96 sectors (chords for arcs).
    #[must_use]
    pub fn overlap_pieces(&self, footprint: &[Pt]) -> Vec<Vec<Pt>> {
        let keep = |p: Vec<Pt>| (p.len() >= 3 && polygon_area(&p).abs() > 1e-12).then_some(p);
        match *self {
            Self::Annulus {
                inner_m, outer_m, ..
            } => (0..SECTORS)
                .filter_map(|k| {
                    let at = |r: f64, j: usize| {
                        let a = TAU * j as f64 / SECTORS as f64;
                        [r * libm::cos(a), r * libm::sin(a)]
                    };
                    let mut quad = vec![at(inner_m, k), at(outer_m, k), at(outer_m, k + 1)];
                    // A disc's sectors are triangles from its centre.
                    if inner_m > 0.0 {
                        quad.push(at(inner_m, k + 1));
                    }
                    keep(clip_convex(footprint, &quad))
                })
                .collect(),
            Self::Rectangle { size_m } => keep(clip_convex(footprint, &Self::corners(size_m)))
                .into_iter()
                .collect(),
        }
    }

    /// Whether a hard edge of the emitter (a step of its radiance) crosses a footprint whose
    /// distance from the axis spans `radius_range` and that shares `overlap` of its `total` area
    /// with the emitter.
    #[must_use]
    pub fn hard_edge_inside(&self, radius_range: [f64; 2], overlap: f64, total: f64) -> bool {
        match *self {
            Self::Annulus {
                inner_m,
                outer_m,
                taper_m,
            } => {
                let crosses = |r: f64| radius_range[0] < r && r < radius_range[1];
                (inner_m > 0.0 && taper_m[0] <= 0.0 && crosses(inner_m))
                    || (taper_m[1] <= 0.0 && crosses(outer_m))
            }
            // Every edge is hard: one crosses unless the footprint is all in or all out.
            Self::Rectangle { .. } => overlap > 0.0 && overlap < total * (1.0 - 1e-9),
        }
    }

    /// The irradiance (W/m²) the emitter, of full `radiance`, puts on a surface element at `p`
    /// (its frame) with unit `normal`, exactly, at the element's true normal: an annulus by
    /// Lambert's contour around its circles (`tapered_annulus_irradiance_at`), a rectangle by
    /// Lambert's polygon formula (`polygon_irradiance`). The part of either behind the element's
    /// plane is cut off; an element behind the emitter's plane gets nothing.
    #[must_use]
    pub fn irradiance(&self, radiance: f64, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
        match *self {
            Self::Annulus {
                inner_m,
                outer_m,
                taper_m,
            } => tapered_annulus_irradiance_at(radiance, inner_m, outer_m, taper_m, p, normal),
            Self::Rectangle { size_m } => {
                let corners = Self::corners(size_m).map(|c| Point3::new(c[0], c[1], 0.0));
                polygon_irradiance(radiance, &corners, p, normal)
            }
        }
    }
}

/// The arc of azimuths (degrees, counter-clockwise from the emitter frame's +x, in `[0, 360)`,
/// `[start, end]` with `end` possibly past 360) that the vertices of `pieces` span: the
/// complement of the widest gap between them. `None` without pieces.
#[must_use]
pub fn azimuth_arc(pieces: &[Vec<Pt>]) -> Option<[f64; 2]> {
    let mut a: Vec<f64> = pieces
        .iter()
        .flatten()
        .filter(|p| p[0] != 0.0 || p[1] != 0.0)
        .map(|p| {
            let deg = libm::atan2(p[1], p[0]) * 180.0 / PI;
            if deg < 0.0 { deg + 360.0 } else { deg }
        })
        .collect();
    if a.is_empty() {
        return None;
    }
    a.sort_by(f64::total_cmp);
    // The widest gap, the one across 360° included.
    let mut gap = (a[0] + 360.0 - a[a.len() - 1], 0);
    for i in 1..a.len() {
        if a[i] - a[i - 1] > gap.0 {
            gap = (a[i] - a[i - 1], i);
        }
    }
    // Sectors are 3.75° wide: a gap no wider than two of them is the ring all round.
    if gap.0 <= 2.0 * 360.0 / SECTORS as f64 {
        return Some([0.0, 360.0]);
    }
    let start = a[gap.1];
    let end = if gap.1 == 0 {
        a[a.len() - 1]
    } else {
        a[gap.1 - 1] + 360.0
    };
    Some([start, end])
}

#[cfg(test)]
mod tests {
    use super::*;

    const RING: EmitterShape = EmitterShape::Annulus {
        inner_m: 0.09,
        outer_m: 0.35,
        taper_m: [0.0, 0.0],
    };

    fn square(c: Pt, half: f64) -> Vec<Pt> {
        vec![
            [c[0] - half, c[1] - half],
            [c[0] + half, c[1] - half],
            [c[0] + half, c[1] + half],
            [c[0] - half, c[1] + half],
        ]
    }

    #[test]
    fn the_overlap_of_an_annulus() {
        // A footprint in the hole: none; one holding the ring: the ring's area.
        assert!(RING.overlap_area(&square([0.0, 0.0], 0.05)) < 1e-15);
        let whole = PI * (0.35f64.powi(2) - 0.09f64.powi(2));
        assert!((RING.overlap_area(&square([0.0, 0.0], 1.0)) - whole).abs() < 1e-12);
        // The pieces cover the same area, up to the chords of 96 sectors.
        let f = square([0.1, 0.05], 0.12);
        let pieces: f64 = RING
            .overlap_pieces(&f)
            .iter()
            .map(|p| polygon_area(p).abs())
            .sum();
        let exact = RING.overlap_area(&f);
        assert!((pieces / exact - 1.0).abs() < 2e-3, "{pieces} vs {exact}");
    }

    #[test]
    fn hard_edges_and_tapers() {
        assert!(RING.hard_edge_inside([0.05, 0.12], 1.0, 2.0));
        assert!(!RING.hard_edge_inside([0.0, 0.08], 0.0, 1.0));
        let soft = EmitterShape::Annulus {
            inner_m: 0.09,
            outer_m: 0.35,
            taper_m: [0.1, 0.1],
        };
        assert!(!soft.hard_edge_inside([0.05, 0.4], 1.0, 2.0));
        assert_eq!(soft.relative_radiance([0.09, 0.0]), 0.0);
        assert!((soft.relative_radiance([0.14, 0.0]) - 0.5).abs() < 1e-15);
        assert_eq!(soft.relative_radiance([0.0, 0.22]), 1.0);
        let rect = EmitterShape::Rectangle { size_m: [0.2, 0.1] };
        assert!(rect.hard_edge_inside([0.0, 1.0], 0.5, 1.0));
        assert!(!rect.hard_edge_inside([0.0, 1.0], 1.0, 1.0));
    }

    #[test]
    fn lamberts_formula_against_a_quadrature() {
        // A 0.2 × 0.1 m rectangle, elements at 0.15 m, level and tilted 20° about x.
        let rect = EmitterShape::Rectangle { size_m: [0.2, 0.1] };
        let t = 20f64.to_radians();
        for (p, n) in [
            (Point3::new(0.0, 0.0, 0.15), Vector3::new(0.0, 0.0, -1.0)),
            (Point3::new(0.07, -0.03, 0.15), Vector3::new(0.0, 0.0, -1.0)),
            (
                Point3::new(0.02, 0.01, 0.15),
                Vector3::new(0.0, t.sin(), -t.cos()),
            ),
        ] {
            let m = 600;
            let (dx, dy) = (0.2 / f64::from(m), 0.1 / f64::from(m));
            let mut e = 0.0;
            for i in 0..m {
                for j in 0..m {
                    let q = Vector3::new(
                        -0.1 + (f64::from(i) + 0.5) * dx,
                        -0.05 + (f64::from(j) + 0.5) * dy,
                        0.0,
                    );
                    let d = q - p.coords;
                    let d2 = d.norm_squared();
                    let cos_e = -d.z / d2.sqrt();
                    let cos_r = n.dot(&d) / d2.sqrt();
                    e += cos_e * cos_r / d2 * dx * dy;
                }
            }
            let closed = rect.irradiance(1.0, &p, &n);
            assert!((closed / e - 1.0).abs() < 1e-5, "{closed} vs {e}");
        }
    }

    #[test]
    fn a_rectangle_crossing_the_horizon_is_cut() {
        // A 0.4 × 0.4 m panel, an element 0.1 m above it tilted 70° about y: the strip
        // x > 0.136 m is below the element's horizon. Lambert's formula without the cut (the
        // criterion's before ADR 0013's B3) counts that strip with a negative cosine; the
        // brute-force quadrature with the cosine clipped is the reference.
        let rect = EmitterShape::Rectangle { size_m: [0.4, 0.4] };
        let t = 70f64.to_radians();
        let (p, n) = (
            Point3::new(0.1, 0.0, 0.1),
            Vector3::new(-t.sin(), 0.0, -t.cos()),
        );
        let m = 1000;
        let d = 0.4 / f64::from(m);
        let mut reference = 0.0;
        for i in 0..m {
            for j in 0..m {
                let q = Vector3::new(
                    -0.2 + (f64::from(i) + 0.5) * d,
                    -0.2 + (f64::from(j) + 0.5) * d,
                    0.0,
                );
                let r = q - p.coords;
                let d2 = r.norm_squared();
                let cos_r = n.dot(&r);
                if cos_r > 0.0 {
                    reference += -r.z * cos_r / (d2 * d2) * d * d;
                }
            }
        }
        let closed = rect.irradiance(1.0, &p, &n);
        assert!(
            (closed / reference - 1.0).abs() < 1e-4,
            "{closed} vs {reference}"
        );
        // The uncut formula, as the criterion had it.
        let v: Vec<Vector3<f64>> = EmitterShape::corners([0.4, 0.4])
            .iter()
            .map(|c| Vector3::new(c[0] - p.x, c[1] - p.y, -p.z).normalize())
            .collect();
        let sum: f64 = (0..4)
            .map(|i| {
                let c = v[i].cross(&v[(i + 1) % 4]);
                libm::acos(v[i].dot(&v[(i + 1) % 4])) * n.dot(&c) / c.norm()
            })
            .sum();
        let uncut = (-0.5 * sum).max(0.0);
        assert!(uncut < 0.99 * closed, "uncut {uncut} vs {closed}");
    }

    #[test]
    fn a_tilted_element_under_the_ring() {
        // A tilted element takes the exact tilted form, a level one the parallel closed form.
        let soft = EmitterShape::Annulus {
            inner_m: 0.09,
            outer_m: 0.35,
            taper_m: [0.1, 0.1],
        };
        let p = Point3::new(0.05, 0.02, 0.15);
        let level = soft.irradiance(2.0, &p, &-Vector3::z());
        let parallel = super::super::super::annulus_taper::tapered_annulus_irradiance(
            2.0,
            0.09,
            0.35,
            [0.1, 0.1],
            0.15,
            (0.05f64 * 0.05 + 0.02 * 0.02).sqrt(),
        );
        assert_eq!(level.to_bits(), parallel.to_bits());
        let t = 30f64.to_radians();
        let n = Vector3::new(t.sin(), 0.0, -t.cos());
        let tilted = soft.irradiance(2.0, &p, &n);
        assert_eq!(
            tilted.to_bits(),
            tapered_annulus_irradiance_at(2.0, 0.09, 0.35, [0.1, 0.1], &p, &n).to_bits()
        );
        assert!(tilted < 0.95 * level, "{tilted} vs {level}");
    }

    #[test]
    fn the_azimuth_arc() {
        assert_eq!(azimuth_arc(&[]), None);
        let pieces = RING.overlap_pieces(&square([0.2, 0.0], 0.05));
        let [a, b] = azimuth_arc(&pieces).unwrap();
        // ±18.4° (atan(0.05/0.15), at the square's near corners), across 0°.
        assert!(a > 340.0 && a < 350.0 && b > 370.0 && b < 380.0, "{a}–{b}");
        let all = RING.overlap_pieces(&square([0.0, 0.0], 1.0));
        assert_eq!(azimuth_arc(&all), Some([0.0, 360.0]));
    }
}
