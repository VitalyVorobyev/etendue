//! The reference the blur operator is measured against (gate G25.2): the exact geometric-optics
//! image of a planar target, by sampling the pupil. Test and gate code only; nothing renders
//! with it.
//!
//! Every ray of an ideal lens from an object point X leaves the exit pupil at `E′ + ρ′ u` (`u` in
//! the unit disc; the same `u` as its entrance-pupil point `E + ρ_E u`) and passes through X's
//! image X′. For one pupil point `u` the rays from a plane's points meet the sensor in a
//! homography of the plane: the plane's image is a plane (the lens is a collineation), and the
//! rays through one point of the exit pupil project it centrally onto the sensor. The image is the
//! sum over the pupil of these homographic copies of the target, each weighted by the flux its
//! pupil element carries ([`etendue_core::optics::PupilWeighting`]):
//!
//! ```text
//! E(q) = ∫ du  ŵ(X_u, u) · S(p_u) · |det ∂p_u/∂q|,
//! ```
//!
//! where `X_u` is the plane point whose ray through `u` lands at `q`, `p_u` its chief ray's pixel
//! (the sharp image's), `ŵ` the pupil weight normalised over the pupil, and `S` the sharp image
//! (the target's radiance at the chief ray, integrated over a pixel: what the box remap gives).
//! The Jacobian conserves each source's flux. A Gaussian of σ `gaussian_sigma_px` (diffraction
//! and a floor) is sampled with the pupil: each sample also moves by a Gaussian offset.
//!
//! The integral over the pupil and the Gaussian is a quasi-Monte-Carlo rule of `samples` points
//! (a Halton sequence: the pupil by the concentric map of the unit square onto the disc, the
//! Gaussian by Box–Muller), in antithetic pairs so that the rule's odd moments vanish exactly. `S` is integrated over the pixel by the trapezoid rule on a grid of
//! `fine` points per pixel side and read between its nodes bilinearly. Its accuracy is measured
//! by convergence (doubling both) in the G25.2 record.

use etendue_core::optics::CameraOptics;
use nalgebra::{Isometry3, Matrix3, Point2, Point3, Vector3};

use crate::{Error, Result};

/// The pupil weighting of a [`Planar`] target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// Every element of the pupil carries the same flux.
    Uniform,
    /// The target is a Lambertian surface: `cos θ_s · cos θ_p / r²`.
    Lambertian,
}

/// A planar target seen by a camera's optics: the `z = 0` plane of a frame in the camera's
/// mechanical frame, whose radiance at plane point `[x, y]` (m) is `radiance`.
pub struct Planar<'a> {
    /// The optics (the camera is the optics' own chief-ray projection, without distortion).
    pub optics: &'a CameraOptics,
    /// The plane's frame in the mechanical frame.
    pub mech_se3_plane: Isometry3<f64>,
    /// The radiance on the plane.
    pub radiance: &'a (dyn Fn([f64; 2]) -> f64 + Sync),
    /// How the target fills the pupil.
    pub fill: Fill,
}

/// A [`Planar`] target's radiance at its chief rays on a grid of nodes `k / fine` px.
pub struct Raster {
    width: u32,
    height: u32,
    fine: u32,
    /// The node index of pixel coordinate 0.
    origin: i64,
    stride: usize,
    values: Vec<f32>,
}

/// The sharp image `S` of a [`Planar`] target: its radiance integrated over a square box (a pixel,
/// or a sub-pixel), read anywhere by bilinear interpolation between the raster's nodes.
pub struct Sharp {
    width: u32,
    height: u32,
    fine: u32,
    origin: i64,
    stride: usize,
    /// The box's half width in nodes: nodes nearer the raster's edge have no whole box.
    half: i64,
    s: Vec<f32>,
}

impl Raster {
    /// The radiance integrated over a box of `box_nodes` node spacings (`fine` for a pixel; even),
    /// by the trapezoid rule.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for an odd or zero box.
    pub fn sharp(&self, box_nodes: u32) -> Result<Sharp> {
        if box_nodes == 0 || !box_nodes.is_multiple_of(2) {
            return Err(Error::InvalidInput(
                "the box must be an even number of nodes".into(),
            ));
        }
        let (nx, ny) = (self.stride, self.values.len() / self.stride);
        let half = i64::from(box_nodes / 2);
        let w = |d: i64| if d.abs() == half { 0.5 } else { 1.0 } / f64::from(box_nodes);
        let mut horizontal = vec![0.0_f32; nx * ny];
        for j in 0..ny {
            let row = &self.values[j * nx..(j + 1) * nx];
            for i in half as usize..nx - half as usize {
                horizontal[j * nx + i] = (-half..=half)
                    .map(|d| w(d) * f64::from(row[(i as i64 + d) as usize]))
                    .sum::<f64>() as f32;
            }
        }
        let mut s = vec![0.0_f32; nx * ny];
        for j in half as usize..ny - half as usize {
            for i in 0..nx {
                s[j * nx + i] = (-half..=half)
                    .map(|d| w(d) * f64::from(horizontal[(j as i64 + d) as usize * nx + i]))
                    .sum::<f64>() as f32;
            }
        }
        Ok(Sharp {
            width: self.width,
            height: self.height,
            fine: self.fine,
            origin: self.origin,
            stride: nx,
            half,
            s,
        })
    }
}

/// The image's pixel `[x, y]`'s point on the sensor, and the line from it through the exit-pupil
/// point `pupil`: where it meets the plane's image, and that point's object.
struct Tracer<'a> {
    optics: &'a CameraOptics,
    /// The image of the plane: a point on it and its normal.
    image_point: Point3<f64>,
    image_normal: Vector3<f64>,
    plane_se3_mech: Isometry3<f64>,
}

impl<'a> Tracer<'a> {
    fn new(optics: &'a CameraOptics, mech_se3_plane: &Isometry3<f64>) -> Result<Self> {
        let at = |x: f64, y: f64| -> Result<Point3<f64>> {
            optics
                .image_of(&(mech_se3_plane * Point3::new(x, y, 0.0)))
                .map_err(|e| Error::InvalidInput(e.to_string()))
        };
        let (a, b, c) = (at(0.0, 0.0)?, at(0.01, 0.0)?, at(0.0, 0.01)?);
        let image_normal = (b - a).cross(&(c - a)).normalize();
        Ok(Self {
            optics,
            image_point: a,
            image_normal,
            plane_se3_mech: mech_se3_plane.inverse(),
        })
    }

    /// The plane point (plane coordinates) whose ray through the exit-pupil point `pupil` meets
    /// the sensor at pixel `q`.
    fn source(&self, q: &Point2<f64>, pupil: &Point3<f64>) -> Option<Point3<f64>> {
        let s = self.optics.sensor_point(q);
        let d = pupil - s;
        let denom = self.image_normal.dot(&d);
        if denom == 0.0 {
            return None;
        }
        let t = self.image_normal.dot(&(self.image_point - s)) / denom;
        let image = s + d * t;
        let object = self.optics.object_of(&image).ok()?;
        Some(self.plane_se3_mech * object)
    }

    /// The chief ray's pixel of the plane point `x` (plane coordinates).
    fn chief(&self, x: &Point3<f64>) -> Option<Point2<f64>> {
        let point = self.plane_se3_mech.inverse() * x;
        let image = self.optics.image_of(&point).ok()?;
        let n = self.optics.sensor_plane().normal;
        let d0 = Vector3::new(
            image.x,
            image.y,
            image.z - self.optics.cardinal_points().exit_pupil,
        );
        let delta = n.dot(&d0);
        let h = n.dot(&image.coords);
        Some(self.optics.sensor_pixel(&(image - d0 * (h / delta))))
    }
}

/// The homography through 4 point pairs `a → b` (exact for a homography).
fn homography(a: &[Point2<f64>; 4], b: &[Point2<f64>; 4]) -> Option<Matrix3<f64>> {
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

fn apply(h: &Matrix3<f64>, x: f64, y: f64) -> (f64, f64, f64) {
    let w = h[(2, 0)] * x + h[(2, 1)] * y + h[(2, 2)];
    (
        (h[(0, 0)] * x + h[(0, 1)] * y + h[(0, 2)]) / w,
        (h[(1, 0)] * x + h[(1, 1)] * y + h[(1, 2)]) / w,
        w,
    )
}

/// The radical inverse of `i` in base `b`.
fn halton(mut i: u64, b: u64) -> f64 {
    let (mut f, mut r) = (1.0, 0.0);
    while i > 0 {
        f /= b as f64;
        r += f * (i % b) as f64;
        i /= b;
    }
    r
}

/// The concentric map of the unit square onto the unit disc (area-preserving).
fn concentric(a: f64, b: f64) -> [f64; 2] {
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

impl Planar<'_> {
    /// The target's radiance at the chief rays of a `width × height` camera, on the nodes
    /// `k / fine` px over the image and `margin` pixels around it. Each node averages the radiance
    /// over its cell by `sub × sub` points on an N-rooks lattice (every row and column of the
    /// `sub² × sub²` sub-grid once), so an edge along the pixel axes is resolved to
    /// `1 / (fine · sub²)` px.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a plane the optics cannot image, or `fine < 2`, or `sub = 0`.
    pub fn raster(
        &self,
        width: u32,
        height: u32,
        fine: u32,
        sub: u32,
        margin: u32,
    ) -> Result<Raster> {
        if fine < 2 || sub == 0 {
            return Err(Error::InvalidInput(
                "a raster needs fine ≥ 2 and sub ≥ 1".into(),
            ));
        }
        let tracer = Tracer::new(self.optics, &self.mech_se3_plane)?;
        let exit = Point3::new(0.0, 0.0, self.optics.cardinal_points().exit_pupil);
        let f = i64::from(fine);
        let lo = -(i64::from(margin) + 1) * f;
        let (nx, ny) = (
            ((i64::from(width) + i64::from(margin)) * f - lo + 1) as usize,
            ((i64::from(height) + i64::from(margin)) * f - lo + 1) as usize,
        );
        let n = f64::from(sub);
        let offsets: Vec<[f64; 2]> = (0..sub)
            .flat_map(|a| (0..sub).map(move |b| (a, b)))
            .map(|(a, b)| {
                let (a, b) = (f64::from(a), f64::from(b));
                [
                    ((a + (b + 0.5) / n) / n - 0.5) / fine as f64,
                    ((b + (a + 0.5) / n) / n - 0.5) / fine as f64,
                ]
            })
            .collect();
        let rows: Vec<Vec<f32>> = parallel_rows(ny, |j| {
            let y = (lo + j as i64) as f64 / fine as f64;
            (0..nx)
                .map(|i| {
                    let x = (lo + i as i64) as f64 / fine as f64;
                    let sum: f64 = offsets
                        .iter()
                        .map(|o| {
                            tracer
                                .source(&Point2::new(x + o[0], y + o[1]), &exit)
                                .map_or(0.0, |p| (self.radiance)([p.x, p.y]))
                        })
                        .sum();
                    (sum / offsets.len() as f64) as f32
                })
                .collect()
        });
        Ok(Raster {
            width,
            height,
            fine,
            origin: -lo,
            stride: nx,
            values: rows.into_iter().flatten().collect(),
        })
    }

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
        // Antithetic pairs: point k + 1 of the sequences, then its mirror through the pupil's and
        // the Gaussian's centre. The sample set's odd moments are then exactly zero: a pupil set's
        // own centroid (of order log² n / n of the pupil's radius) would shift the whole image.
        for k in 0..samples {
            let i = k / 2 + 1;
            let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
            let u = concentric(halton(i, 2), halton(i, 3)).map(|v| sign * v);
            let (a, b) = (halton(i, 5), halton(i, 7));
            let r = sign * (-2.0 * libm::log(1.0 - a)).sqrt() * gaussian_sigma_px;
            let g = [
                r * libm::cos(std::f64::consts::TAU * b),
                r * libm::sin(std::f64::consts::TAU * b),
            ];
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

impl Sharp {
    /// `S` at pixel `(x, y)` (bilinear between the nodes; clamped to the nodes with a whole box).
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let f = f64::from(self.fine);
        let rows = self.s.len() / self.stride;
        let half = self.half as f64;
        let gx = (x * f + self.origin as f64).clamp(half, (self.stride - 2) as f64 - half);
        let gy = (y * f + self.origin as f64).clamp(half, (rows - 2) as f64 - half);
        let (i, j) = (gx.floor() as usize, gy.floor() as usize);
        let (s, t) = (gx - i as f64, gy - j as f64);
        let v = |i: usize, j: usize| f64::from(self.s[j * self.stride + i]);
        (1.0 - t) * ((1.0 - s) * v(i, j) + s * v(i + 1, j))
            + t * ((1.0 - s) * v(i, j + 1) + s * v(i + 1, j + 1))
    }

    /// The image at `scale` samples per pixel side (row-major, `scale·width × scale·height`):
    /// `S` at the centres of the sub-pixels, `(a + ½)/scale − ½` px from each pixel's centre.
    /// With a box of a pixel and `scale` 1, what the box remap gives the operator; with a box of
    /// `1/scale` px, the sub-pixel image of a supersampled render.
    #[must_use]
    pub fn pixels(&self, scale: u32) -> Vec<f64> {
        let s = f64::from(scale);
        let mut out = Vec::with_capacity(
            (scale * scale) as usize * self.width as usize * self.height as usize,
        );
        for y in 0..self.height * scale {
            for x in 0..self.width * scale {
                out.push(self.at(
                    (f64::from(x) + 0.5) / s - 0.5,
                    (f64::from(y) + 0.5) / s - 0.5,
                ));
            }
        }
        out
    }
}

/// `f(row)` for `rows` rows, on every core, in row order.
fn parallel_rows<T: Send>(rows: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: std::sync::Mutex<Vec<Option<T>>> =
        std::sync::Mutex::new((0..rows).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads.min(rows.max(1)) {
            s.spawn(|| {
                loop {
                    let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if j >= rows {
                        break;
                    }
                    let v = f(j);
                    out.lock().expect("no panics holding it")[j] = Some(v);
                }
            });
        }
    });
    out.into_inner()
        .expect("no panics holding it")
        .into_iter()
        .map(|v| v.expect("every row ran"))
        .collect()
}
