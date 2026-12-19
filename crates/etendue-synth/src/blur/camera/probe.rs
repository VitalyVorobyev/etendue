//! A [`BlurCamera`]'s blur on one plane, pixel by pixel, without an image: the PSF of the point a
//! pixel sees on it, and the line along which the plane of best focus crosses it. What a preview
//! of a camera's blur draws (the studio, through `etendue-wasm`).

use etendue_core::optics::PupilWeighting;
use nalgebra::{Matrix2, Point2, Point3, Vector3};

use super::{BlurCamera, BlurSurface, hit, psd};

/// Bisection steps for where the focus line crosses the image border: a pixel's 2⁻⁴⁰ along a side
/// sample.
const BORDER_BISECTIONS: usize = 40;

/// The defocus PSF of the point a pixel sees on a plane ([`BlurCamera::psf_on_surface`]), in the
/// calibrated image's pixels (`u` right, `v` down), as [`BlurCamera::field`] gives it on a
/// surface but exact at the pixel rather than interpolated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePsf {
    /// The point, in the projection frame (m).
    pub point: Point3<f64>,
    /// Whether the point lies within the surface's bounds ([`BlurSurface::half_size_m`]).
    pub in_bounds: bool,
    /// The footprint's covariance `[xx, xy, yy]` (px²): positive semi-definite, without
    /// diffraction, the floor or the pixel.
    pub covariance_px2: [f64; 3],
    /// The footprint's centroid minus the pixel (px).
    pub centroid_px: [f64; 2],
    /// The part of `centroid_px` that the pupil's uneven fill gives
    /// ([`crate::blur::PsfField::set_with_fill`]); the rest is perspective.
    pub fill_px: [f64; 2],
}

impl BlurCamera {
    /// The defocus PSF at pixel `px` of the point its ray meets on `surface`'s plane (unbounded:
    /// [`SurfacePsf::in_bounds`] says whether the point is on the surface), the pupil filled as a
    /// Lambertian surface facing the camera fills it (uniformly where the weighted model refuses
    /// the point, as [`BlurCamera::field`] does).
    ///
    /// `None` where the ray misses the plane in front of the camera, or the defocus model refuses
    /// the point (at or inside the front focal plane).
    #[must_use]
    pub fn psf_on_surface(&self, px: &Point2<f64>, surface: &BlurSurface) -> Option<SurfacePsf> {
        let d = self.ray(px)?;
        let (point, normal) = hit(surface, &d, false)?;
        let in_bounds = hit(surface, &d, true).is_some();
        let (uniform_c, uniform_cov) = self.uniform(&point)?;
        let to_mech = self.optics.mech_se3_projection();
        let weighting = PupilWeighting::Lambertian {
            normal: to_mech * normal,
        };
        let (c, cov) = match self
            .optics
            .defocus_footprint(&(to_mech * point), &weighting)
        {
            Ok(f) => (f.centroid_offset_px, f.covariance_px2),
            Err(_) => (uniform_c, uniform_cov),
        };
        let j = self.jacobian.at(px.x, px.y);
        let j = Matrix2::new(j[0], j[1], j[2], j[3]);
        let (c, cov, fill) = (j * c, j * cov * j.transpose(), j * (c - uniform_c));
        Some(SurfacePsf {
            point,
            in_bounds,
            covariance_px2: psd([cov[(0, 0)], 0.5 * (cov[(0, 1)] + cov[(1, 0)]), cov[(1, 1)]]),
            centroid_px: [c.x, c.y],
            fill_px: [fill.x, fill.y],
        })
    }

    /// The line along which the optics' plane of best focus crosses `surface`'s (unbounded)
    /// plane, as the calibrated model images it: `samples` pixels (at least 2) from one edge of
    /// the image to the other, evenly spaced in the undistorted image, so a distorting model's
    /// curve is followed. Empty when the line does not cross the image in front of the camera
    /// (the planes are parallel, the line misses the view or passes through the projection
    /// centre, or the image holds only its vanishing end).
    ///
    /// The line's points are where the defocus footprint vanishes:
    /// [`BlurCamera::psf_on_surface`]'s covariance is zero there.
    #[must_use]
    pub fn focus_line(&self, surface: &BlurSurface, samples: usize) -> Vec<Point2<f64>> {
        let plane = self.optics.plane_of_best_focus();
        let to_projection = self.optics.mech_se3_projection().inverse();
        let (focus_point, focus_normal) = (
            to_projection * plane.point,
            to_projection.rotation * plane.normal,
        );
        let pose = &surface.camera_se3_surface;
        let (normal, origin) = (pose.rotation * Vector3::z(), pose.translation.vector);
        let direction = focus_normal.cross(&normal);
        let d2 = direction.norm_squared();
        if !d2.is_finite() || d2 <= 1e-24 {
            return Vec::new();
        }
        // A point on both planes (unit normals): ((h₁ n₂ − h₂ n₁) × L) / |L|².
        let (h1, h2) = (focus_normal.dot(&focus_point.coords), normal.dot(&origin));
        let on_line = (normal * h1 - focus_normal * h2).cross(&direction) / d2;
        // The plane through the projection centre and the line: a pixel whose ray lies in it
        // sees the line where the ray meets the surface.
        let side = on_line.cross(&direction);
        let span = side.norm();
        if !span.is_finite() || span <= 1e-12 * on_line.norm() * d2.sqrt() {
            return Vec::new();
        }
        let ends = self.border_crossings(&side, samples.max(2));
        let ends: Vec<Point3<f64>> = ends
            .iter()
            .filter_map(|px| Some(hit(surface, &self.ray(px)?, false)?.0))
            .collect();
        let pair = ends
            .iter()
            .enumerate()
            .flat_map(|(i, a)| ends[i + 1..].iter().map(move |b| (a, b)))
            .max_by(|x, y| {
                let span = |(a, b): &(&Point3<f64>, &Point3<f64>)| {
                    (a.coords / a.z - b.coords / b.z).norm_squared()
                };
                span(x).total_cmp(&span(y))
            });
        let Some((a, b)) = pair else {
            return Vec::new();
        };
        let (qa, qb) = (a.coords / a.z, b.coords / b.z);
        let n = samples.max(2);
        (0..n)
            .filter_map(|i| {
                let s = i as f64 / (n - 1) as f64;
                self.model
                    .project_point(&Point3::from(qa * (1.0 - s) + qb * s))
            })
            .collect()
    }

    /// The pixels on the image border whose rays lie in the plane through the projection centre
    /// of normal `side`: sign changes of `side · ray` around the border (`per_side` samples a
    /// side), bisected.
    fn border_crossings(&self, side: &Vector3<f64>, per_side: usize) -> Vec<Point2<f64>> {
        let (w, h) = (
            f64::from(self.width.max(1) - 1),
            f64::from(self.height.max(1) - 1),
        );
        let corners = [
            Point2::new(0.0, 0.0),
            Point2::new(w, 0.0),
            Point2::new(w, h),
            Point2::new(0.0, h),
        ];
        let at = |a: &Point2<f64>, b: &Point2<f64>, t: f64| a + (b - a) * t;
        let sign = |px: &Point2<f64>| self.ray(px).map(|d| side.dot(&d) < 0.0);
        let mut out = Vec::new();
        for k in 0..4 {
            let (a, b) = (&corners[k], &corners[(k + 1) % 4]);
            for i in 0..per_side {
                let (mut lo, mut hi) =
                    (i as f64 / per_side as f64, (i + 1) as f64 / per_side as f64);
                let (Some(s_lo), Some(s_hi)) = (sign(&at(a, b, lo)), sign(&at(a, b, hi))) else {
                    continue;
                };
                if s_lo == s_hi {
                    continue;
                }
                for _ in 0..BORDER_BISECTIONS {
                    let mid = 0.5 * (lo + hi);
                    match sign(&at(a, b, mid)) {
                        Some(s) if s == s_lo => lo = mid,
                        Some(_) => hi = mid,
                        None => break,
                    }
                }
                out.push(at(a, b, 0.5 * (lo + hi)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_core::optics::{CameraOptics, Lens};
    use nalgebra::{Isometry3, Translation3, UnitQuaternion};
    use vision_calibration_core::{
        CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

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

    /// A thin lens (m_p = 1) at f/2.8 whose pinhole is `pinhole(f_px)`, focused at `focus` m.
    fn camera(f_px: f64, focus: f64) -> BlurCamera {
        let pitch = 5e-6;
        let v0 = f_px * pitch;
        let d = focus - v0;
        let f = v0 * d / (v0 + d);
        let optics =
            CameraOptics::new(Lens::new(f, 2.8), pitch, focus, [0.0, 0.0], [63.5, 47.5]).unwrap();
        BlurCamera::new(optics, &pinhole(f_px), 128, 96).unwrap()
    }

    /// A 0.2 m square plane through `(0, 0, z)`, turned `angle` about the camera's x axis.
    fn plane(z: f64, angle: f64) -> BlurSurface {
        BlurSurface {
            camera_se3_surface: Isometry3::from_parts(
                Translation3::new(0.0, 0.0, z),
                UnitQuaternion::from_axis_angle(&Vector3::x_axis(), angle),
            ),
            half_size_m: [0.1, 0.1],
        }
    }

    #[test]
    fn the_surface_psf_is_the_fields_and_the_point_psfs() {
        let cam = camera(2000.0, 0.5);
        let surface = plane(0.6, 0.3);
        let (field, _) = cam.field(&[surface], None).unwrap();
        for (x, y) in [(63_u32, 47_u32), (10, 80), (120, 5)] {
            let px = Point2::new(f64::from(x), f64::from(y));
            let psf = cam.psf_on_surface(&px, &surface).unwrap();
            assert!(psf.in_bounds);
            // The field interpolates the weighting's correction: within a hundredth.
            let (cov, c) = field.get(x, y);
            for (a, b) in psf.covariance_px2.iter().zip(cov) {
                assert!((a - b).abs() < 1e-2 * cov[0].max(cov[2]), "{psf:?} {cov:?}");
            }
            for (a, b) in psf.centroid_px.iter().zip(c) {
                assert!((a - b).abs() < 1e-3, "{psf:?} {c:?}");
            }
            // The point's PSF, exact, is the same.
            let normal = -(surface.camera_se3_surface.rotation * Vector3::z());
            let (at, offset, one) = cam.psf_at(&psf.point, Some(&normal)).unwrap();
            assert!((at - px).norm() < 1e-9, "{at} vs {px}");
            assert!((offset.x - psf.centroid_px[0]).abs() < 1e-12);
            assert!((one[(0, 0)] - psf.covariance_px2[0]).abs() < 1e-12 * one[(0, 0)]);
        }
        // Off the surface's bounds the plane is still seen; behind the camera it is not.
        let corner = cam
            .psf_on_surface(&Point2::new(0.0, 0.0), &plane(0.6, 0.0))
            .unwrap();
        assert!(corner.in_bounds);
        let small = BlurSurface {
            half_size_m: [0.001, 0.001],
            ..plane(0.6, 0.0)
        };
        assert!(
            !cam.psf_on_surface(&Point2::new(0.0, 0.0), &small)
                .unwrap()
                .in_bounds
        );
        assert!(
            cam.psf_on_surface(&Point2::new(63.5, 47.5), &plane(-0.6, 0.0))
                .is_none()
        );
    }

    #[test]
    fn the_focus_line_is_where_the_blur_vanishes() {
        // Focused at 0.5 m from the datum (0.49 m from the pupil); a plane through 0.5 m turned
        // 1.2 rad about x crosses the focus plane along a row of the image (v ≈ 32).
        let cam = camera(2000.0, 0.5);
        let surface = plane(0.5, 1.2);
        let line = cam.focus_line(&surface, 17);
        assert_eq!(line.len(), 17);
        assert!(line[0].x.min(line[16].x) < 1e-6 && line[0].x.max(line[16].x) > 127.0 - 1e-6);
        let v = line[0].y;
        for p in &line {
            assert!((p.y - v).abs() < 1e-6, "{line:?}");
            let psf = cam.psf_on_surface(p, &surface).unwrap();
            let sigma = (0.5 * (psf.covariance_px2[0] + psf.covariance_px2[2])).sqrt();
            assert!(sigma < 1e-6, "σ {sigma} at {p}");
        }
        // Off the line the blur grows.
        let off = cam
            .psf_on_surface(&Point2::new(63.5, v + 20.0), &surface)
            .unwrap();
        assert!(
            off.covariance_px2[1].abs() < 1e-9 && off.covariance_px2[2] > 1e-3,
            "{off:?}"
        );
        // A plane parallel to the focus plane, or one whose crossing lies outside the view: none.
        assert!(cam.focus_line(&plane(0.6, 0.0), 17).is_empty());
        assert!(cam.focus_line(&plane(2.0, 0.05), 17).is_empty());
    }
}
