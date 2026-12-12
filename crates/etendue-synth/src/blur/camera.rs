//! The PSF field of a calibrated camera over its scene: planar surfaces, and a depth map for the
//! rest.

use etendue_core::optics::{AIRY_SIGMA_PER_LAMBDA_N, CameraOptics, PupilWeighting};
use nalgebra::{Isometry3, Matrix2, Point2, Point3, Vector2, Vector3};
use vision_calibration_core::{CameraModel, CameraParams};

use super::PsfField;
use crate::{Error, Result};

/// The spacing of the grids the field interpolates (the pixel map's Jacobian, the pupil
/// weighting's correction), px.
pub(crate) const GRID_STEP_PX: u32 = 16;

/// How far in front of a surface a depth-map point must lie to hide it: 5 mm and 1 % of the
/// surface's depth (more than a cover's thickness, which the depth pass sees first).
const OCCLUSION_M: f64 = 5e-3;
const OCCLUSION_FRACTION: f64 = 0.01;

/// A planar Lambertian surface the camera sees: a target's print. The surface is the `z = 0`
/// plane of its frame, bounded at `±half_size_m` along its `x` and `y` axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurSurface {
    /// The surface's frame in the camera's projection frame (calibration-rs's camera frame,
    /// centred on the entrance pupil).
    pub camera_se3_surface: Isometry3<f64>,
    /// Half the surface's extent along its frame's `x` and `y` axes, m.
    pub half_size_m: [f64; 2],
}

/// Where the pixels of a [`PsfField`] took their depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldSources {
    /// Pixels that see a [`BlurSurface`]: an exact depth, and the pupil filled as a Lambertian
    /// surface fills it.
    pub surface: usize,
    /// Pixels whose depth came from the depth map, with a uniformly filled pupil.
    pub depth_map: usize,
    /// Pixels left sharp: no surface and no usable depth, or a point the defocus model refuses
    /// (at or inside the front focal plane, or too close to the lens).
    pub sharp: usize,
}

/// A camera that projects with its calibrated model and blurs with [`CameraOptics`].
///
/// The calibration gives where a scene point lands (its chief ray, distortion included); the
/// optics give how its light spreads about that pixel. The optics' own pixels are mapped onto the
/// calibrated ones by the Jacobian of the map between them along a chief ray (which does not
/// depend on depth: both are central projections from the entrance pupil), so a footprint of the
/// optics' sensor is read out in the calibrated image's pixels, distortion included.
#[derive(Clone, Debug)]
pub struct BlurCamera {
    optics: CameraOptics,
    model: CameraModel,
    width: u32,
    height: u32,
    /// `∂u_cal / ∂u_opt` at every grid node, `[a, b, c, d]` row-major.
    jacobian: Grid<[f64; 4]>,
}

/// Values on the nodes `(GRID_STEP_PX · i, GRID_STEP_PX · j)`, the last row and column at the
/// image's last pixel.
#[derive(Clone, Debug)]
struct Grid<T> {
    xs: Vec<f64>,
    ys: Vec<f64>,
    values: Vec<T>,
}

fn nodes(n: u32) -> Vec<f64> {
    let last = f64::from(n.max(1) - 1);
    let mut v: Vec<f64> = (0..)
        .map(|i| f64::from(i * GRID_STEP_PX))
        .take_while(|x| *x < last)
        .collect();
    v.push(last);
    v
}

/// The cell and weight of `x` among `nodes`.
fn locate(nodes: &[f64], x: f64) -> (usize, f64) {
    if nodes.len() == 1 {
        return (0, 0.0);
    }
    let i = nodes.partition_point(|n| *n <= x).clamp(1, nodes.len() - 1) - 1;
    let t = ((x - nodes[i]) / (nodes[i + 1] - nodes[i])).clamp(0.0, 1.0);
    (i, t)
}

impl<T: Copy> Grid<T> {
    fn build(width: u32, height: u32, mut f: impl FnMut(f64, f64) -> T) -> Self {
        let (xs, ys) = (nodes(width), nodes(height));
        let mut values = Vec::with_capacity(xs.len() * ys.len());
        for &y in &ys {
            for &x in &xs {
                values.push(f(x, y));
            }
        }
        Self { xs, ys, values }
    }

    /// The four nodes around `(x, y)` and their bilinear weights.
    fn corners(&self, x: f64, y: f64) -> [(T, f64); 4] {
        let (i, s) = locate(&self.xs, x);
        let (j, t) = locate(&self.ys, y);
        let n = self.xs.len();
        let (i1, j1) = ((i + 1).min(n - 1), (j + 1).min(self.ys.len() - 1));
        [
            (self.values[j * n + i], (1.0 - s) * (1.0 - t)),
            (self.values[j * n + i1], s * (1.0 - t)),
            (self.values[j1 * n + i], (1.0 - s) * t),
            (self.values[j1 * n + i1], s * t),
        ]
    }
}

impl<const N: usize> Grid<[f64; N]> {
    fn at(&self, x: f64, y: f64) -> [f64; N] {
        let mut out = [0.0; N];
        for (v, w) in self.corners(x, y) {
            for (o, a) in out.iter_mut().zip(v) {
                *o += w * a;
            }
        }
        out
    }
}

/// The pixel where the chief ray of `point` (mechanical frame) meets the optics' sensor: the line
/// from its image through the exit pupil's centre.
fn chief_ray_pixel(optics: &CameraOptics, point: &Point3<f64>) -> Option<Point2<f64>> {
    let image = optics.image_of(point).ok()?;
    let n = optics.sensor_plane().normal;
    let d0 = Vector3::new(
        image.x,
        image.y,
        image.z - optics.cardinal_points().exit_pupil,
    );
    let delta = n.dot(&d0);
    if delta == 0.0 {
        return None;
    }
    let h = n.dot(&image.coords);
    Some(optics.sensor_pixel(&(image - d0 * (h / delta))))
}

/// The σ of the blur's Gaussian part for `optics`, px: diffraction's best-fit Gaussian at
/// `wavelength_m` (`AIRY_SIGMA_PER_LAMBDA_N · λ · N_w`, the working f-number's) and the camera's
/// floor `floor_sigma_px`, in quadrature, without the pixel aperture (`etendue-optics`'
/// `BlurBudget`).
#[must_use]
pub fn gaussian_sigma_px(optics: &CameraOptics, wavelength_m: f64, floor_sigma_px: f64) -> f64 {
    let airy =
        AIRY_SIGMA_PER_LAMBDA_N * wavelength_m * optics.working_f_number() / optics.pixel_pitch_m();
    (airy * airy + floor_sigma_px * floor_sigma_px).sqrt()
}

impl BlurCamera {
    /// The camera whose image is `width × height` pixels of the calibrated model `calibrated`,
    /// blurred by `optics` (whose principal point should be the calibration's, its focal length
    /// about the calibration's: [`etendue_core::optics::blur_optics`]).
    ///
    /// # Errors
    ///
    /// [`Error::Camera`] for a model calibration-rs cannot build; [`Error::InvalidInput`] when the
    /// optics and the model do not map a pixel onto one another (a chief ray the optics cannot
    /// image, or a singular map).
    pub fn new(
        optics: CameraOptics,
        calibrated: &CameraParams,
        width: u32,
        height: u32,
    ) -> Result<Self> {
        let model = calibrated.build()?;
        let depth = optics.focus_distance_m();
        let to_mech = *optics.mech_se3_projection();
        let opt = |px: Point2<f64>| -> Option<Point2<f64>> {
            let ray = model.backproject_pixel(&px);
            let d = ray.direction;
            if d.z <= 0.0 {
                return None;
            }
            chief_ray_pixel(&optics, &(to_mech * Point3::from(d * (depth / d.z))))
        };
        let mut failed = None;
        let jacobian = Grid::build(width, height, |x, y| {
            let h = 0.5;
            let diff = |a: Point2<f64>, b: Point2<f64>| -> Option<Vector2<f64>> {
                Some((opt(b)? - opt(a)?) / (2.0 * h))
            };
            let (du, dv) = (
                diff(Point2::new(x - h, y), Point2::new(x + h, y)),
                diff(Point2::new(x, y - h), Point2::new(x, y + h)),
            );
            let inv = du
                .zip(dv)
                .and_then(|(du, dv)| Matrix2::from_columns(&[du, dv]).try_inverse());
            match inv {
                Some(j) if j.iter().all(|v| v.is_finite()) => {
                    [j[(0, 0)], j[(0, 1)], j[(1, 0)], j[(1, 1)]]
                }
                _ => {
                    failed.get_or_insert((x, y));
                    [1.0, 0.0, 0.0, 1.0]
                }
            }
        });
        if let Some((x, y)) = failed {
            return Err(Error::InvalidInput(format!(
                "the blur optics and the calibrated camera do not map pixel ({x}, {y}) onto one \
                 another"
            )));
        }
        Ok(Self {
            optics,
            model,
            width,
            height,
            jacobian,
        })
    }

    /// [`BlurCamera::new`] over the image and `margin` pixels around it: the camera of the
    /// `(width + 2·margin) × (height + 2·margin)` image whose pixel `(x + margin, y + margin)` is
    /// the image's `(x, y)` (both principal points moved by the margin). Its field holds the light
    /// that the blur brings into the image from beyond it
    /// ([`crate::blur::BlurOperator::apply_with_margin`]).
    ///
    /// # Errors
    ///
    /// As [`BlurCamera::new`].
    pub fn with_margin(
        optics: &CameraOptics,
        calibrated: &CameraParams,
        width: u32,
        height: u32,
        margin: u32,
    ) -> Result<Self> {
        let m = f64::from(margin);
        let [u, v] = optics.principal_point();
        let shifted = CameraOptics::new(
            *optics.lens(),
            optics.pixel_pitch_m(),
            optics.focus_distance_m(),
            optics.physical_tilt(),
            [u + m, v + m],
        )
        .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let mut params = calibrated.clone();
        params.intrinsics.cx += m;
        params.intrinsics.cy += m;
        Self::new(shifted, &params, width + 2 * margin, height + 2 * margin)
    }

    /// The optics.
    #[must_use]
    pub fn optics(&self) -> &CameraOptics {
        &self.optics
    }

    /// The σ of the blur's Gaussian part, px: diffraction's best-fit Gaussian at `wavelength_m`
    /// (`AIRY_SIGMA_PER_LAMBDA_N · λ · N_w`, the working f-number's) and the camera's floor
    /// `floor_sigma_px`, in quadrature, without the pixel aperture (`etendue-optics`'
    /// `BlurBudget`).
    #[must_use]
    pub fn gaussian_sigma_px(&self, wavelength_m: f64, floor_sigma_px: f64) -> f64 {
        gaussian_sigma_px(&self.optics, wavelength_m, floor_sigma_px)
    }

    /// The image size.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height]
    }

    /// The defocus PSF field of the image: every pixel's scene point is the nearest of
    /// `surfaces` its ray meets within their bounds, unless `depth` puts something in front of it
    /// (by more than 5 mm and 1 % of its depth), else `depth`'s (row-major, the distance along
    /// the camera's +Z axis, m; a value that is not finite and positive is none), else none (the
    /// pixel stays sharp).
    ///
    /// A surface fills the pupil as a Lambertian element facing the camera
    /// ([`PupilWeighting::Lambertian`]): the uniform footprint is exact at every pixel, and the
    /// weighting's correction to it is interpolated bilinearly from a grid of
    /// [`GRID_STEP_PX`]; the correction's centroid shift is the field's fill offset
    /// ([`PsfField::set_with_fill`]). A depth-map point fills it uniformly (its normal is
    /// unknown).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a depth map of the wrong size.
    pub fn field(
        &self,
        surfaces: &[BlurSurface],
        depth: Option<&[f32]>,
    ) -> Result<(PsfField, FieldSources)> {
        let n = self.width as usize * self.height as usize;
        if let Some(d) = depth
            && d.len() != n
        {
            return Err(Error::InvalidInput(format!(
                "a depth map of {} values for a {}×{} image",
                d.len(),
                self.width,
                self.height
            )));
        }
        let corrections: Vec<Grid<Option<[f64; 5]>>> = surfaces
            .iter()
            .map(|s| {
                Grid::build(self.width, self.height, |x, y| {
                    self.correction(s, &Point2::new(x, y))
                })
            })
            .collect();
        let mut field = PsfField::sharp(self.width, self.height);
        let mut sources = FieldSources::default();
        for y in 0..self.height {
            for x in 0..self.width {
                let px = Point2::new(f64::from(x), f64::from(y));
                let ray = self.ray(&px);
                let z = depth.map(|d| f64::from(d[y as usize * self.width as usize + x as usize]));
                let hit = ray
                    .and_then(|d| {
                        surfaces
                            .iter()
                            .enumerate()
                            .filter_map(|(k, s)| Some((k, hit(s, &d, true)?)))
                            .min_by(|a, b| a.1.0.z.total_cmp(&b.1.0.z))
                    })
                    // A surface hidden by what the depth pass sees in front of it is not seen.
                    .filter(|(_, (point, _))| {
                        z.is_none_or(|z| {
                            !(z.is_finite()
                                && z > 0.0
                                && z < point.z * (1.0 - OCCLUSION_FRACTION) - OCCLUSION_M)
                        })
                    });
                let psf = if let Some((k, (point, _))) = hit {
                    let mut psf = self
                        .uniform(&point)
                        .map(|(c, cov)| (c, cov, Vector2::zeros()));
                    if let Some((c, cov, fill)) = psf.as_mut() {
                        let corners = corrections[k].corners(px.x, px.y);
                        if corners.iter().all(|(v, _)| v.is_some()) {
                            for (v, w) in corners {
                                let v = v.expect("checked");
                                c[0] += w * v[0];
                                c[1] += w * v[1];
                                fill[0] += w * v[0];
                                fill[1] += w * v[1];
                                cov[(0, 0)] += w * v[2];
                                cov[(0, 1)] += w * v[3];
                                cov[(1, 0)] += w * v[3];
                                cov[(1, 1)] += w * v[4];
                            }
                        }
                    }
                    psf.map(|p| (p, true))
                } else {
                    match (ray, z) {
                        (Some(d), Some(z)) if z.is_finite() && z > 0.0 => self
                            .uniform(&Point3::from(d * (z / d.z)))
                            .map(|(c, cov)| ((c, cov, Vector2::zeros()), false)),
                        _ => None,
                    }
                };
                match psf {
                    Some(((c, cov, fill), on_surface)) => {
                        let j = self.jacobian.at(px.x, px.y);
                        let j = Matrix2::new(j[0], j[1], j[2], j[3]);
                        let (c, cov, fill) = (j * c, j * cov * j.transpose(), j * fill);
                        // The interpolated weighting correction can leave a covariance that is
                        // a rounding below zero where the footprint vanishes (the plane of best
                        // focus): the nearest positive semi-definite one.
                        let cov =
                            psd([cov[(0, 0)], 0.5 * (cov[(0, 1)] + cov[(1, 0)]), cov[(1, 1)]]);
                        field.set_with_fill(x, y, cov, [c.x, c.y], [fill.x, fill.y])?;
                        if on_surface {
                            sources.surface += 1;
                        } else {
                            sources.depth_map += 1;
                        }
                    }
                    None => sources.sharp += 1,
                }
            }
        }
        Ok((field, sources))
    }

    /// The ray of pixel `px` in the projection frame, scaled to `z = 1`.
    fn ray(&self, px: &Point2<f64>) -> Option<Vector3<f64>> {
        let d = self.model.backproject_pixel(px).direction;
        (d.z > 0.0).then(|| d / d.z)
    }

    /// The uniform footprint of a point in the projection frame, in the optics' pixels.
    fn uniform(&self, point: &Point3<f64>) -> Option<(Vector2<f64>, Matrix2<f64>)> {
        let m = self.optics.mech_se3_projection() * point;
        let f = self
            .optics
            .defocus_footprint(&m, &PupilWeighting::Uniform)
            .ok()?;
        Some((f.centroid_offset_px, f.covariance_px2))
    }

    /// The Lambertian weighting's correction to the uniform footprint at pixel `px` on the
    /// (unbounded) plane of `surface`: `[Δc_u, Δc_v, ΔΣ_uu, ΔΣ_uv, ΔΣ_vv]`, optics pixels.
    fn correction(&self, surface: &BlurSurface, px: &Point2<f64>) -> Option<[f64; 5]> {
        let (point, normal) = hit(surface, &self.ray(px)?, false)?;
        let to_mech = self.optics.mech_se3_projection();
        let m = to_mech * point;
        let weighting = PupilWeighting::Lambertian {
            normal: to_mech * normal,
        };
        let w = self.optics.defocus_footprint(&m, &weighting).ok()?;
        let (c, cov) = self.uniform(&point)?;
        let (dc, dcov) = (w.centroid_offset_px - c, w.covariance_px2 - cov);
        Some([dc.x, dc.y, dcov[(0, 0)], dcov[(0, 1)], dcov[(1, 1)]])
    }
}

/// The positive semi-definite covariance nearest `[xx, xy, yy]`: its negative eigenvalues set to
/// zero.
fn psd(c: [f64; 3]) -> [f64; 3] {
    let [a, b, d] = c;
    let mean = 0.5 * (a + d);
    let r = (0.25 * (a - d) * (a - d) + b * b).sqrt();
    let (l1, l2) = (mean + r, mean - r);
    if l2 >= 0.0 {
        return c;
    }
    if l1 <= 0.0 {
        return [0.0; 3];
    }
    // Keep the first eigen-direction only: l1 v vᵀ.
    let (vx, vy) = if b != 0.0 {
        (b, l1 - a)
    } else if a >= d {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    let n = vx * vx + vy * vy;
    [l1 * vx * vx / n, l1 * vx * vy / n, l1 * vy * vy / n]
}

/// Where the ray `d` (from the projection centre) meets `surface`'s plane, in front of the camera
/// (within its bounds if `bounded`), and the plane's normal turned toward the camera.
fn hit(
    surface: &BlurSurface,
    d: &Vector3<f64>,
    bounded: bool,
) -> Option<(Point3<f64>, Vector3<f64>)> {
    let pose = &surface.camera_se3_surface;
    let normal = pose.rotation * Vector3::z();
    let origin = pose.translation.vector;
    let denom = normal.dot(d);
    if denom == 0.0 {
        return None;
    }
    let t = normal.dot(&origin) / denom;
    if !(t.is_finite() && t > 0.0) {
        return None;
    }
    let point = Point3::from(d * t);
    if bounded {
        let local = pose.inverse_transform_point(&point);
        let [hx, hy] = surface.half_size_m;
        if local.x.abs() > hx || local.y.abs() > hy {
            return None;
        }
    }
    // Toward the camera: against the ray.
    let normal = if denom > 0.0 { -normal } else { normal };
    Some((point, normal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_core::optics::Lens;
    use nalgebra::{Translation3, UnitQuaternion};
    use vision_calibration_core::{DistortionParams, FxFyCxCy, ProjectionParams, SensorParams};

    fn pinhole(f_px: f64) -> CameraParams {
        CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: f_px,
                fy: f_px,
                cx: 63.5,
                cy: 47.5,
            },
        )
    }

    /// A thin lens (m_p = 1) whose pinhole is `pinhole(f_px)` (`v0 = f_px · pitch`).
    fn optics(f_px: f64, focus: f64) -> CameraOptics {
        let pitch = 5e-6;
        let v0 = f_px * pitch;
        let d = focus - v0;
        let f = v0 * d / (v0 + d);
        CameraOptics::new(Lens::new(f, 2.8), pitch, focus, [0.0, 0.0], [63.5, 47.5]).unwrap()
    }

    #[test]
    fn a_matching_camera_maps_pixels_one_to_one_and_blurs_by_depth() {
        let cam = BlurCamera::new(optics(2000.0, 0.5), &pinhole(2000.0), 128, 96).unwrap();
        let j = cam.jacobian.at(10.0, 90.0);
        for (a, b) in j.iter().zip([1.0, 0.0, 0.0, 1.0]) {
            assert!((a - b).abs() < 1e-6, "{j:?}");
        }
        // A plane facing the camera at 0.6 m, wider than the view: every pixel sees it.
        let surface = BlurSurface {
            camera_se3_surface: Isometry3::from_parts(
                Translation3::new(0.0, 0.0, 0.6),
                UnitQuaternion::identity(),
            ),
            half_size_m: [1.0, 1.0],
        };
        let (field, sources) = cam.field(&[surface], None).unwrap();
        assert_eq!(
            sources,
            FieldSources {
                surface: 128 * 96,
                depth_map: 0,
                sharp: 0
            }
        );
        // The centre pixel: on axis, the disc's σ is the thin lens's c / 4.
        let (cov, c) = field.get(63, 47);
        let want = cam
            .uniform(&Point3::new(-0.5 * 0.6 / 2000.0, -0.5 * 0.6 / 2000.0, 0.6))
            .unwrap();
        assert!(
            (cov[0] - want.1[(0, 0)]).abs() < 1e-3 * want.1[(0, 0)],
            "{cov:?} {want:?}"
        );
        assert!(c[0].abs() < 1e-3);
        // A depth map gives the same where no surface is.
        let depth = vec![0.6_f32; 128 * 96];
        let (from_depth, sources) = cam.field(&[], Some(&depth)).unwrap();
        assert_eq!(sources.depth_map, 128 * 96);
        let (dcov, _) = from_depth.get(63, 47);
        assert!((dcov[0] - cov[0]).abs() < 1e-3 * cov[0]);
        // The depth pass hides the surface where something stands well in front of it (an
        // occluder at 0.3 m), not where it sees the surface itself or a cover on it (1 mm above).
        let mut depth = vec![0.599_f32; 128 * 96];
        depth[..128 * 10].fill(0.3);
        let (_, sources) = cam.field(&[surface], Some(&depth)).unwrap();
        assert_eq!((sources.surface, sources.depth_map), (128 * 86, 128 * 10));
        // Nothing at all: sharp.
        let (sharp, sources) = cam.field(&[], None).unwrap();
        assert_eq!(sources.sharp, 128 * 96);
        assert_eq!(sharp, PsfField::sharp(128, 96));
    }
}
