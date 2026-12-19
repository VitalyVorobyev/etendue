//! The shape of a defocus kernel from its first two moments: the projective image of a uniform
//! disc.
//!
//! An ideal lens's defocus footprint is the exit pupil, a uniform disc, projected from the image
//! point onto the (tilted) sensor: `x = B u / (1 − γ · u)` for `u` uniform in the unit disc
//! (`etendue-optics`'s `DefocusFootprint` docs). The projection both moves the footprint's edge
//! toward `γ` (by `≈ a |γ|`, `a` its semi-axis) and thins its density there (`∝ (1 − γ·u)³`).
//! Its centroid moves by `B γ / (1 + s)²`, `s = √(1 − |γ|²)`, a quarter of the edge's move, so a
//! kernel with the right moments but a centred uniform ellipse puts its edges `≈ 3/4 · a|γ|` off:
//! 0.3 px for a 6 px semi-axis behind a sensor tilted 15° at f/2.
//!
//! The family has five parameters (`B Bᵀ` and `γ`; a rotation of `u` changes neither the
//! footprint nor the moments) for the five of a covariance and a centroid, and the moments fix
//! them: with the covariance `Σ`, the centroid's offset `c` from the chief ray and, in the frame
//! of `u` where `γ = g e₁`, `m = γ/(1 + s)²` and `M = E[u uᵀ/(1 − γ·u)²] − m mᵀ` (diagonal),
//! `Σ = B M Bᵀ` and `c = B m` give `|M^(−½) m| = |Σ^(−½) c|` (one equation in `g`) and
//! `B = Σ^(½) R M^(−½)` with `R` the rotation turning `e₁` onto `Σ^(−½) c`.
//!
//! A pupil filled unevenly (a Lambertian target, a point source) moves the centroid too, by a
//! density ramp without the edge's move. Read as perspective it would move the edge by `≈ 4|c|`;
//! so the shape is built from the perspective part of the offset only, and the kernel adds the
//! fill's part as a ramp ([`crate::blur::PsfField::set_with_fill`]). On an untilted sensor the
//! offset is all fill: G25.2 measured 0.006 px of ring-centre bias at σ 4 px before the split.

/// The largest `|γ|` the shape takes: a centroid offset beyond it gets this `|γ|` (and its
/// moments from the affine correction of [`crate::blur::kernel`]).
const MAX_GAMMA: f64 = 0.9;

/// The map `u ↦ B u / (1 − g u₁)` of the unit disc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    /// `B`, row-major.
    b: [f64; 4],
    g: f64,
}

/// `(m₁, M_∥, M_⊥)` of `γ = g e₁` (module docs).
fn moments(g: f64) -> (f64, f64, f64) {
    let s = (1.0 - g * g).sqrt();
    let a = 1.0 / ((1.0 + s) * (1.0 + s));
    let m = g * a;
    let along = (1.0 + 2.0 * g * g / (s * (1.0 + s))) * a - m * m;
    (m, along, a)
}

/// The symmetric square root of `[xx, xy, yy]` and of its inverse (`None` if singular).
fn roots(c: [f64; 3]) -> Option<([f64; 4], [f64; 4])> {
    let [a, b, d] = c;
    let mean = 0.5 * (a + d);
    let r = (0.25 * (a - d) * (a - d) + b * b).sqrt();
    let (l1, l2) = (mean + r, mean - r);
    // Not `l2 <= …`: a NaN is singular too.
    if l2.partial_cmp(&(1e-12 * l1.max(1e-300))) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    // Eigenvectors (cos θ, sin θ) of l1 and (−sin θ, cos θ) of l2.
    let theta = 0.5 * libm::atan2(2.0 * b, a - d);
    let (ct, st) = (libm::cos(theta), libm::sin(theta));
    let make = |f1: f64, f2: f64| {
        [
            f1 * ct * ct + f2 * st * st,
            (f1 - f2) * ct * st,
            (f1 - f2) * ct * st,
            f1 * st * st + f2 * ct * ct,
        ]
    };
    Some((
        make(l1.sqrt(), l2.sqrt()),
        make(1.0 / l1.sqrt(), 1.0 / l2.sqrt()),
    ))
}

/// The symmetric square root of a 2 × 2 covariance `[xx, xy, yy]` (clamped to positive
/// semi-definite), and its largest eigenvalue.
pub(crate) fn sqrt_psd(c: [f64; 3]) -> ([f64; 3], f64) {
    let [a, b, d] = c;
    let mean = 0.5 * (a + d);
    let diff = 0.5 * (a - d);
    let r = (diff * diff + b * b).sqrt();
    let (l1, l2) = ((mean + r).max(0.0), (mean - r).max(0.0));
    let (s1, s2) = (l1.sqrt(), l2.sqrt());
    if r == 0.0 {
        return ([s1, 0.0, s1], l1);
    }
    // Eigenvector of l1: (cos θ, sin θ) with tan 2θ = 2b / (a − d).
    let (c2, s2t) = (diff / r, b / r);
    // cos²θ = (1 + cos 2θ)/2, sin²θ = (1 − cos 2θ)/2, sinθ cosθ = sin 2θ / 2.
    let (cc, ss, cs) = (0.5 * (1.0 + c2), 0.5 * (1.0 - c2), 0.5 * s2t);
    ([s1 * cc + s2 * ss, (s1 - s2) * cs, s1 * ss + s2 * cc], l1)
}

fn mul(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
    ]
}

impl Shape {
    /// The projective disc with covariance `cov` (`[xx, xy, yy]`, px²) whose centroid lies
    /// `centroid` (px) from the chief ray. A singular covariance gets a centred uniform ellipse
    /// (`g = 0`, `B = 2 √Σ`).
    pub(crate) fn from_moments(cov: [f64; 3], centroid: [f64; 2]) -> Self {
        let Some((root, inv_root)) = roots(cov) else {
            let (r, _) = sqrt_psd(cov);
            return Self {
                b: [2.0 * r[0], 2.0 * r[1], 2.0 * r[1], 2.0 * r[2]],
                g: 0.0,
            };
        };
        let v = [
            inv_root[0] * centroid[0] + inv_root[1] * centroid[1],
            inv_root[2] * centroid[0] + inv_root[3] * centroid[1],
        ];
        let kappa = libm::hypot(v[0], v[1]);
        let f = |g: f64| {
            let (m, along, _) = moments(g);
            m / along.sqrt()
        };
        let g = if kappa == 0.0 {
            0.0
        } else if kappa >= f(MAX_GAMMA) {
            MAX_GAMMA
        } else {
            let (mut lo, mut hi) = (0.0, MAX_GAMMA);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if f(mid) < kappa {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let (_, along, across) = moments(g);
        let (c, s) = if kappa == 0.0 {
            (1.0, 0.0)
        } else {
            (v[0] / kappa, v[1] / kappa)
        };
        let rotation = [c, -s, s, c];
        let m_inv_root = [1.0 / along.sqrt(), 0.0, 0.0, 1.0 / across.sqrt()];
        Self {
            b: mul(mul(root, rotation), m_inv_root),
            g,
        }
    }

    /// The image of the unit-disc point `u`, relative to the chief ray.
    #[inline]
    pub(crate) fn map(&self, u: [f64; 2]) -> [f64; 2] {
        let k = 1.0 / (1.0 - self.g * u[0]);
        [
            k * (self.b[0] * u[0] + self.b[1] * u[1]),
            k * (self.b[2] * u[0] + self.b[3] * u[1]),
        ]
    }

    /// A bound on the distance of the shape's edge from the chief ray, px: `B`'s largest
    /// singular value over `1 − g` (exact where `B`'s major axis lies along `γ`). The node counts
    /// are set from it.
    #[cfg(feature = "images")]
    pub(crate) fn extent(&self) -> f64 {
        let [a, b, c, d] = self.b;
        // The largest eigenvalue of Bᵀ B.
        let (p, q, r) = (a * a + c * c, a * b + c * d, b * b + d * d);
        let mean = 0.5 * (p + r);
        let l1 = mean + (0.25 * (p - r) * (p - r) + q * q).sqrt();
        l1.max(0.0).sqrt() / (1.0 - self.g)
    }
}

/// The outline of the defocus kernel the blur operator draws for a PSF of covariance
/// `covariance_px2` (`[xx, xy, yy]`, px²), centroid offset `centroid_px` and fill offset `fill_px`
/// (px; [`crate::blur::PsfField::set_with_fill`]): `points` points of the rim of the projective
/// disc that shape recovers from them (module docs), as offsets from the chief ray (px), in
/// order around it. The fill's part of the offset brightens the disc toward it without moving the
/// rim. A singular covariance gives the rim of a centred ellipse (a segment, or the chief ray).
#[must_use]
pub fn kernel_outline(
    covariance_px2: [f64; 3],
    centroid_px: [f64; 2],
    fill_px: [f64; 2],
    points: u32,
) -> Vec<[f64; 2]> {
    let shape = Shape::from_moments(
        covariance_px2,
        [centroid_px[0] - fill_px[0], centroid_px[1] - fill_px[1]],
    );
    (0..points)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / f64::from(points);
            shape.map([libm::cos(t), libm::sin(t)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_core::optics::{CameraOptics, Lens, PupilWeighting};
    use nalgebra::Point3;

    /// The moments of the shape, by a fine polar rule.
    #[cfg(feature = "images")]
    fn measured(shape: &Shape) -> ([f64; 3], [f64; 2]) {
        let rule = crate::blur::kernel::DiscRule::new(64, 256);
        let mut m = [0.0; 5];
        for (u, w) in rule.points.iter().zip(&rule.weight) {
            let x = shape.map(*u);
            m[0] += w * x[0];
            m[1] += w * x[1];
            m[2] += w * x[0] * x[0];
            m[3] += w * x[0] * x[1];
            m[4] += w * x[1] * x[1];
        }
        (
            [m[2] - m[0] * m[0], m[3] - m[0] * m[1], m[4] - m[1] * m[1]],
            [m[0], m[1]],
        )
    }

    #[test]
    #[cfg(feature = "images")]
    fn the_shape_has_the_moments_it_was_built_from() {
        for (cov, c) in [
            ([4.0, 0.0, 4.0], [0.0, 0.0]),
            ([9.0, 1.5, 4.0], [0.2, -0.1]),
            ([2.0, -0.3, 2.5], [-0.08, 0.05]),
        ] {
            let (mc, mm) = measured(&Shape::from_moments(cov, c));
            for (a, b) in mc.iter().zip(cov) {
                assert!((a - b).abs() < 1e-9, "{cov:?}, {c:?}: {mc:?}");
            }
            for (a, b) in mm.iter().zip(c) {
                assert!((a - b).abs() < 1e-9, "{cov:?}, {c:?}: {mm:?}");
            }
        }
    }

    #[test]
    #[cfg(feature = "images")]
    fn the_extent_bounds_the_edge_and_meets_it() {
        for (cov, c) in [
            ([4.0, 0.0, 4.0], [0.0, 0.0]),
            ([9.0, 1.5, 4.0], [0.2, -0.1]),
            ([16.0, 0.0, 17.0], [0.0, 0.4]),
        ] {
            let shape = Shape::from_moments(cov, c);
            let edge = (0..3600)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 3600.0;
                    let x = shape.map([libm::cos(t), libm::sin(t)]);
                    x[0].hypot(x[1])
                })
                .fold(0.0, f64::max);
            let e = shape.extent();
            assert!(edge <= e * (1.0 + 1e-12) && edge > 0.9 * e, "{edge} vs {e}");
        }
    }

    #[test]
    fn a_tilted_sensors_footprint_is_recovered_from_its_moments() {
        // The footprint of a point behind a sensor tilted 15°: rebuilt from its moments, the
        // shape's edge is the projected pupil's (its extent along the tilt within a hundredth of a
        // pixel of the true one, which the centred ellipse misses by tenths).
        let optics =
            CameraOptics::new(Lens::new(0.012, 2.0), 5e-6, 0.5, [0.26, 0.0], [0.0, 0.0]).unwrap();
        let point = Point3::new(0.01, 0.02, 0.35);
        let f = optics
            .defocus_footprint(&point, &PupilWeighting::Uniform)
            .unwrap();
        let cov = f.covariance_px2;
        let shape = Shape::from_moments(
            [cov[(0, 0)], cov[(0, 1)], cov[(1, 1)]],
            [f.centroid_offset_px.x, f.centroid_offset_px.y],
        );
        // The true footprint's extent along v (the tilt is about x): trace the pupil's rim.
        let image = optics.image_of(&point).unwrap();
        let exit = optics.cardinal_points().exit_pupil;
        let rho = optics.exit_pupil_diameter_m() / 2.0;
        let n = optics.sensor_plane().normal;
        let hit = |w: [f64; 2]| {
            let p = Point3::new(w[0], w[1], exit);
            let d = image - p;
            let t = -n.dot(&p.coords) / n.dot(&d);
            optics.sensor_pixel(&(p + d * t))
        };
        let chief = {
            let d0 = nalgebra::Vector3::new(image.x, image.y, image.z - exit);
            optics.sensor_pixel(&(image - d0 * (n.dot(&image.coords) / n.dot(&d0))))
        };
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let (mut slo, mut shi) = (f64::MAX, f64::MIN);
        for k in 0..3600 {
            let t = std::f64::consts::TAU * f64::from(k) / 3600.0;
            let (c, s) = (libm::cos(t), libm::sin(t));
            let q = hit([rho * c, rho * s]);
            lo = lo.min(q.y - chief.y);
            hi = hi.max(q.y - chief.y);
            let x = shape.map([c, s]);
            slo = slo.min(x[1]);
            shi = shi.max(x[1]);
        }
        assert!(hi - lo > 5.0, "a footprint of {} px", hi - lo);
        assert!(
            (slo - lo).abs() < 0.01 && (shi - hi).abs() < 0.01,
            "{lo}..{hi} vs {slo}..{shi}"
        );
    }

    #[test]
    fn the_outline_is_the_shapes_rim() {
        // A uniform disc of σ 2 px has radius 4 px; centred, the fill moves no rim.
        for fill in [[0.0, 0.0], [0.3, -0.2]] {
            let rim = kernel_outline([4.0, 0.0, 4.0], fill, fill, 64);
            assert_eq!(rim.len(), 64);
            for p in &rim {
                assert!((p[0].hypot(p[1]) - 4.0).abs() < 1e-12, "{p:?}");
            }
        }
        // Off-centre by perspective: the rim is the shape's, pushed toward the offset.
        let (cov, c) = ([9.0, 1.5, 4.0], [0.2, -0.1]);
        let shape = Shape::from_moments(cov, c);
        let rim = kernel_outline(cov, c, [0.0, 0.0], 8);
        assert_eq!(rim[0], shape.map([1.0, 0.0]));
        let mean = rim
            .iter()
            .fold([0.0, 0.0], |m, p| [m[0] + p[0] / 8.0, m[1] + p[1] / 8.0]);
        assert!(mean[0] * c[0] + mean[1] * c[1] > 0.0, "{mean:?}");
    }
}
