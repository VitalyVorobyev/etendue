//! The reference's pupil sampling: a homography of the sharp image per pupil point.

use nalgebra::{Matrix3, Point2, Point3, Vector3};

use super::{Fill, Planar, Sharp, Tracer, parallel_rows};
use crate::{Error, Result};

/// The homography through 4 point pairs `a → b` (exact for a homography).
pub(super) fn homography(a: &[Point2<f64>; 4], b: &[Point2<f64>; 4]) -> Option<Matrix3<f64>> {
    let mut m = nalgebra::SMatrix::<f64, 8, 8>::zeros();
    let mut r = nalgebra::SVector::<f64, 8>::zeros();
    for k in 0..4 {
        let (x, y, u, v) = (a[k].x, a[k].y, b[k].x, b[k].y);
        let i = 2 * k;
        m.set_row(
            i,
            &nalgebra::RowSVector::<f64, 8>::from_row_slice(&[
                x,
                y,
                1.0,
                0.0,
                0.0,
                0.0,
                -u * x,
                -u * y,
            ]),
        );
        m.set_row(
            i + 1,
            &nalgebra::RowSVector::<f64, 8>::from_row_slice(&[
                0.0,
                0.0,
                0.0,
                x,
                y,
                1.0,
                -v * x,
                -v * y,
            ]),
        );
        r[i] = u;
        r[i + 1] = v;
    }
    let h = m.lu().solve(&r)?;
    Some(Matrix3::new(
        h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1.0,
    ))
}

/// A source's mean pupil weight W, on a grid of pixels (every [`MeanWeight::STEP`] px, a margin
/// of [`MeanWeight::MARGIN`] px around the image), read bilinearly: W varies by parts in 10⁴ per
/// pixel, smoothly.
struct MeanWeight {
    columns: usize,
    rows: usize,
    values: Vec<f64>,
}

impl MeanWeight {
    const STEP: f64 = 8.0;
    const MARGIN: f64 = 64.0;

    /// `w(q)` at the grid's pixels; a node where it is `None` takes the mean of the others.
    fn new(width: u32, height: u32, w: impl Fn(&Point2<f64>) -> Option<f64> + Sync) -> Self {
        let span =
            |n: u32| ((f64::from(n) - 1.0 + 2.0 * Self::MARGIN) / Self::STEP).ceil() as usize + 1;
        let (columns, rows) = (span(width), span(height));
        let values: Vec<Option<f64>> = parallel_rows(rows, |j| {
            (0..columns)
                .map(|i| {
                    w(&Point2::new(
                        i as f64 * Self::STEP - Self::MARGIN,
                        j as f64 * Self::STEP - Self::MARGIN,
                    ))
                })
                .collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
        let known: Vec<f64> = values.iter().flatten().copied().collect();
        let fallback = if known.is_empty() {
            1.0
        } else {
            known.iter().sum::<f64>() / known.len() as f64
        };
        Self {
            columns,
            rows,
            values: values.into_iter().map(|v| v.unwrap_or(fallback)).collect(),
        }
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        let fx = ((x + Self::MARGIN) / Self::STEP).clamp(0.0, (self.columns - 1) as f64);
        let fy = ((y + Self::MARGIN) / Self::STEP).clamp(0.0, (self.rows - 1) as f64);
        let (i, j) = (
            (fx as usize).min(self.columns - 2),
            (fy as usize).min(self.rows - 2),
        );
        let (u, t) = (fx - i as f64, fy - j as f64);
        let v = |i: usize, j: usize| self.values[j * self.columns + i];
        (1.0 - t) * ((1.0 - u) * v(i, j) + u * v(i + 1, j))
            + t * ((1.0 - u) * v(i, j + 1) + u * v(i + 1, j + 1))
    }
}

pub(super) fn apply(h: &Matrix3<f64>, x: f64, y: f64) -> (f64, f64, f64) {
    let w = h[(2, 0)] * x + h[(2, 1)] * y + h[(2, 2)];
    (
        (h[(0, 0)] * x + h[(0, 1)] * y + h[(0, 2)]) / w,
        (h[(1, 0)] * x + h[(1, 1)] * y + h[(1, 2)]) / w,
        w,
    )
}

/// The radical inverse of `i` in base `b`.
pub(super) fn halton(mut i: u64, b: u64) -> f64 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f64;
        r += f * (i % b) as f64;
        i /= b;
    }
    r
}

/// The concentric map of the unit square onto the unit disc (area-preserving).
pub(super) fn concentric(a: f64, b: f64) -> [f64; 2] {
    let (x, y) = (2.0 * a - 1.0, 2.0 * b - 1.0);
    if x == 0.0 && y == 0.0 {
        return [0.0, 0.0];
    }
    let q = std::f64::consts::FRAC_PI_4;
    let (r, phi) = if x.abs() > y.abs() {
        (x, q * (y / x))
    } else {
        (y, 2.0 * q - q * (x / y))
    };
    [r * libm::cos(phi), r * libm::sin(phi)]
}

/// Symmetry `m` (0–7) of the square applied to `p`: a quarter turn `m mod 4` times, after a
/// mirror in x if `m ≥ 4`.
pub(super) fn symmetry(p: [f64; 2], m: u64) -> [f64; 2] {
    let q = if m >= 4 { [p[0], -p[1]] } else { p };
    match m % 4 {
        0 => q,
        1 => [-q[1], q[0]],
        2 => [-q[0], -q[1]],
        _ => [q[1], -q[0]],
    }
}

impl Planar<'_> {
    /// The reference image (row-major, `width × height` of `sharp`): the pupil and the Gaussian
    /// sampled by `samples` points (module docs).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a plane the optics cannot image, or no samples.
    pub fn image(&self, sharp: &Sharp, samples: u64, gaussian_sigma_px: f64) -> Result<Vec<f64>> {
        if samples == 0 {
            return Err(Error::InvalidInput("the reference needs samples".into()));
        }
        let tracer = Tracer::new(self.optics, &self.mech_se3_plane)?;
        let optics = self.optics;
        let points = optics.cardinal_points();
        let rho_exit = optics.exit_pupil_diameter_m() / 2.0;
        let rho_entrance = optics.entrance_pupil_diameter_m() / 2.0;
        let (w, h) = (f64::from(sharp.width), f64::from(sharp.height));
        let corners = [
            Point2::new(0.0, 0.0),
            Point2::new(w - 1.0, 0.0),
            Point2::new(0.0, h - 1.0),
            Point2::new(w - 1.0, h - 1.0),
        ];
        // Each sample: the homographies q → plane point and q → chief pixel, its Gaussian offset.
        let mut rules = Vec::with_capacity(samples as usize);
        // Point k / 8 + 1 of the sequences under each of the 8 symmetries of the square (its
        // rotations by quarter turns, and their mirrors), the pupil point and the Gaussian offset
        // alike. The rule's odd moments then vanish exactly and its second moments are exactly
        // isotropic: a sample set's own centroid or anisotropy (of order log² n / n) would shift
        // or stretch the whole image along it.
        for k in 0..samples {
            let i = k / 8 + 1;
            let u = symmetry(concentric(halton(i, 2), halton(i, 3)), k % 8);
            let (a, b) = (halton(i, 5), halton(i, 7));
            let r = (-2.0 * libm::log(1.0 - a)).sqrt() * gaussian_sigma_px;
            let g = symmetry(
                [
                    r * libm::cos(std::f64::consts::TAU * b),
                    r * libm::sin(std::f64::consts::TAU * b),
                ],
                k % 8,
            );
            let pupil = Point3::new(rho_exit * u[0], rho_exit * u[1], points.exit_pupil);
            let mut plane = [Point2::origin(); 4];
            let mut chief = [Point2::origin(); 4];
            for (c, q) in corners.iter().enumerate() {
                let x = tracer.source(q, &pupil).ok_or_else(|| {
                    Error::InvalidInput("a pupil ray misses the target's plane".into())
                })?;
                plane[c] = Point2::new(x.x, x.y);
                chief[c] = tracer
                    .chief(&x)
                    .ok_or_else(|| Error::InvalidInput("a chief ray misses the sensor".into()))?;
            }
            let to_plane = homography(&corners, &plane)
                .ok_or_else(|| Error::InvalidInput("a singular pupil homography".into()))?;
            let to_chief = homography(&corners, &chief)
                .ok_or_else(|| Error::InvalidInput("a singular pupil homography".into()))?;
            let entrance = Point3::new(
                rho_entrance * u[0],
                rho_entrance * u[1],
                points.entrance_pupil,
            );
            rules.push((to_plane, to_chief, to_chief.determinant(), entrance, g));
        }
        let mech_se3_plane = self.mech_se3_plane;
        let normal = mech_se3_plane.rotation * Vector3::z();
        let entrance_centre = Point3::new(0.0, 0.0, points.entrance_pupil);
        // A Lambertian element's weight, cos θ_s cos θ_p / r², with the normal toward the lens.
        let weight = |x: &Point3<f64>, p: &Point3<f64>| -> f64 {
            match self.fill {
                Fill::Uniform => 1.0,
                Fill::Lambertian => {
                    let d = p - x;
                    let r2 = d.norm_squared();
                    let r = r2.sqrt();
                    let n = if normal.dot(&(entrance_centre - x)) < 0.0 {
                        -normal
                    } else {
                        normal
                    };
                    (n.dot(&d) / r) * (-d.z / r).abs() / r2
                }
            }
        };
        // Each source's light is normalised over the pupil by its own mean weight W (the sharp
        // image is each source's whole flux): W of the source a sample reaches is read at its
        // chief pixel from a grid of W at the chief-ray points of the pixels, by the samples' own
        // pupil points. (Normalising by the receiving pixel's W instead blurs W's gradient into
        // the image: 0.007 px of shift at σ 4 px on a plane turned 20°.)
        let mean_weight = MeanWeight::new(sharp.width, sharp.height, |q| {
            let x = tracer.source(q, &Point3::new(0.0, 0.0, points.exit_pupil))?;
            let x = mech_se3_plane * Point3::new(x.x, x.y, 0.0);
            let w = rules.iter().map(|r| weight(&x, &r.3)).sum::<f64>() / rules.len() as f64;
            (w > 0.0).then_some(w)
        });
        let rows = parallel_rows(sharp.height as usize, |j| {
            (0..sharp.width)
                .map(|i| {
                    let (qx, qy) = (f64::from(i), j as f64);
                    let mut acc = 0.0;
                    for (to_plane, to_chief, det, entrance, g) in &rules {
                        let (x, y) = (qx - g[0], qy - g[1]);
                        let (px, py, _) = apply(to_plane, x, y);
                        let (cx, cy, cw) = apply(to_chief, x, y);
                        let jac = (det / (cw * cw * cw)).abs();
                        let wt = match self.fill {
                            Fill::Uniform => 1.0,
                            Fill::Lambertian => {
                                weight(&(mech_se3_plane * Point3::new(px, py, 0.0)), entrance)
                                    / mean_weight.at(cx, cy)
                            }
                        };
                        acc += wt * jac * sharp.at(cx, cy);
                    }
                    acc / rules.len() as f64
                })
                .collect::<Vec<f64>>()
        });
        Ok(rows.into_iter().flatten().collect())
    }
}
