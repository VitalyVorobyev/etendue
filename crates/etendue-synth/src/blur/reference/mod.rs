//! The reference the blur operator is measured against (gate G25.2): the exact geometric-optics
//! image of a planar target, by sampling the pupil. Test and gate code only, behind the
//! non-default feature `blur-reference`; nothing renders with it.
//!
//! **What it shares with the production path, and what it does not.** It shares only the optics:
//! etendue-optics' [`CameraOptics`] (its conjugates `image_of` and `object_of`, its pupils, its
//! sensor plane and pixels). It computes the Lambertian pupil weight itself, from its definition
//! (`cos θ_s cos θ_p / r²`), and does not use the PSF
//! field ([`crate::blur::BlurCamera`]), the footprint's moments or their shape, the kernels, the
//! levels or the operator, nor the box remap: it traces every pupil sample's rays and resamples the
//! sharp image through them. A fault in the optics would be in both; a fault in the moments, the
//! kernel, the levels or the operator's scatter only in the production image.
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
//! Gaussian by Box–Muller), each point taken under the 8 symmetries of the square, so that the
//! rule's odd moments vanish and its second moments are isotropic exactly. `S` is integrated over
//! the pixel by the trapezoid rule on a grid of `fine` points per pixel side and read between its
//! nodes bilinearly. Its accuracy is measured by convergence in the G25.2 record.

mod aberration;
mod raster;
mod sample;
mod spot;

pub use aberration::{Aberrations, Bundle, RealLens, Seidel, Vignette};
pub use raster::{Raster, Sharp};
pub use spot::{Patch, PupilRule, Spot};

use etendue_core::optics::CameraOptics;
use nalgebra::{Isometry3, Point2, Point3, Vector3};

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
