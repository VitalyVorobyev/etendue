//! A real lens for the reference (the P29 step 3b study): the ideal lens's ray bundle with
//! third-order ray aberrations, a pupil that walks along the axis with the field angle, and a
//! pupil clipped off axis. Study and gate code only; nothing renders with it.
//!
//! The ideal lens sends every ray of an object point X through its paraxial image X′. Here the
//! ray that left the exit pupil at `E′ + ρ′ u` (`u` the pupil coordinate, the unit disc) meets
//! the plane through X′ across the axis at `X′ + ε(u)`, the transverse ray aberration of the
//! wavefront error `W` ([`Seidel`]):
//!
//! ```text
//! W(u, τ) = W040 (u·u)² + W131 (u·τ)(u·u) + W222 (u·τ)² + W220 (τ·τ)(u·u)
//! ε(u)    = −(R / ρ′) ∇_u W,          R = z_E′ − z_X′,
//! ```
//!
//! with `τ = t / t_ref` the field vector (`t` the tangents of X's chief ray to the lens axis,
//! `t_ref` the reference field, [`Aberrations::reference_tan`]). The coefficients are the
//! wavefront error at the pupil's edge and at the reference field, in metres. Signs: a positive
//! `W040` or `W220` brings the rays to a focus nearer the lens than X′ (an undercorrected lens,
//! an inward-curving field). The ray then goes on in a straight line to the sensor, tilted or
//! not: the sensor cuts the aberrated bundle wherever it lies.
//!
//! **The pupil walk** (spherical aberration of the pupil): the chief ray of a point at field
//! angle θ crosses the axis at `z_E + e_w tan²θ`, not at the paraxial entrance pupil E. In the
//! paraxial pupil's plane the bundle is then centred `−e_w tan²θ · t` off the axis, and so in the
//! exit pupil's plane. Imaging stays stigmatic: every ray still passes through X′, so an in-focus
//! point does not move, and a defocused one moves with its bundle's centre.
//!
//! **Vignetting** ([`Vignette`]): a second circular aperture, its centre moving with the field,
//! clips the pupil.

use etendue_core::optics::CameraOptics;
use nalgebra::{Point2, Point3, Vector2, Vector3};

use crate::{Error, Result};

/// Third-order wavefront errors, metres at the pupil's edge and the reference field (module
/// docs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seidel {
    /// Spherical aberration, `W040`.
    pub spherical_m: f64,
    /// Coma, `W131`.
    pub coma_m: f64,
    /// Astigmatism, `W222`.
    pub astigmatism_m: f64,
    /// Field curvature, `W220`.
    pub field_curvature_m: f64,
}

impl Seidel {
    /// `∇_u W` at pupil coordinate `u` and normalised field `tau`.
    fn gradient(&self, u: &Vector2<f64>, tau: &Vector2<f64>) -> Vector2<f64> {
        let (uu, ut, tt) = (u.norm_squared(), u.dot(tau), tau.norm_squared());
        u * (4.0 * self.spherical_m * uu)
            + (tau * uu + u * (2.0 * ut)) * self.coma_m
            + tau * (2.0 * self.astigmatism_m * ut)
            + u * (2.0 * self.field_curvature_m * tt)
    }
}

/// A second aperture that clips the pupil off axis: a circle of `radius` pupil radii whose
/// centre, in the pupil's plane, lies `shift_per_tan · t` pupil radii off the axis (`t` the
/// chief ray's tangents).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    /// The clipping circle's radius, in pupil radii.
    pub radius: f64,
    /// Its centre's shift per unit tangent of the field angle, in pupil radii.
    pub shift_per_tan: f64,
}

/// What a real lens adds to the ideal one (module docs). The default is the ideal lens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aberrations {
    /// The ray aberrations.
    pub seidel: Seidel,
    /// The pupil walk `e_w`, metres per `tan²θ`, positive toward the object.
    pub pupil_walk_m: f64,
    /// The clipped pupil, if any.
    pub vignette: Option<Vignette>,
    /// The tangent of the field angle the coefficients of [`Seidel`] are stated at.
    pub reference_tan: f64,
}

impl Default for Aberrations {
    fn default() -> Self {
        Self {
            seidel: Seidel::default(),
            pupil_walk_m: 0.0,
            vignette: None,
            reference_tan: 0.35,
        }
    }
}

/// A camera's optics with a real lens's aberrations.
#[derive(Clone, Copy, Debug)]
pub struct RealLens<'a> {
    /// The paraxial optics.
    pub optics: &'a CameraOptics,
    /// The aberrations.
    pub aberrations: Aberrations,
}

/// The ray bundle of one object point.
#[derive(Clone, Copy, Debug)]
pub struct Bundle {
    /// The paraxial image X′, mechanical frame.
    image: Point3<f64>,
    /// The chief ray's tangents `t`.
    tan: Vector2<f64>,
    /// The bundle's centre in the pupil, pupil radii (the walk).
    centre: Vector2<f64>,
    /// `R / ρ′`.
    scale: f64,
}

impl Bundle {
    /// The bundle's centre in the pupil, pupil radii: zero without a pupil walk.
    #[must_use]
    pub fn centre(&self) -> Vector2<f64> {
        self.centre
    }

    /// The tangents of the point's paraxial chief ray to the lens axis.
    #[must_use]
    pub fn field_tan(&self) -> Vector2<f64> {
        self.tan
    }
}

impl RealLens<'_> {
    /// The bundle of `point` (mechanical frame).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a point the optics cannot image or one behind the entrance
    /// pupil.
    pub fn bundle(&self, point: &Point3<f64>) -> Result<Bundle> {
        let points = self.optics.cardinal_points();
        let image = self
            .optics
            .image_of(point)
            .map_err(|e| Error::InvalidInput(e.to_string()))?;
        let dz = point.z - points.entrance_pupil;
        if dz <= 0.0 {
            return Err(Error::InvalidInput(
                "a point behind the entrance pupil".into(),
            ));
        }
        let xy = Vector2::new(point.x, point.y);
        // The walked chief ray crosses the axis `w = e_w tan²θ_w` ahead of E, θ_w its own angle.
        let e = self.aberrations.pupil_walk_m;
        let mut w = 0.0;
        for _ in 0..12 {
            w = e * (xy / (dz - w)).norm_squared();
        }
        let centre = -(xy / (dz - w)) * (w / (self.optics.entrance_pupil_diameter_m() / 2.0));
        Ok(Bundle {
            image,
            tan: xy / dz,
            centre,
            scale: (points.exit_pupil - image.z).abs()
                / (self.optics.exit_pupil_diameter_m() / 2.0),
        })
    }

    /// Where the ray of `bundle` through pupil coordinate `u` (from the axis, pupil radii) meets
    /// the sensor, with its ray aberration or without.
    fn hit(&self, bundle: &Bundle, u: &Vector2<f64>, aberrated: bool) -> Option<Point2<f64>> {
        let rho = self.optics.exit_pupil_diameter_m() / 2.0;
        let eps = if aberrated {
            let tau = bundle.tan / self.aberrations.reference_tan;
            -self.aberrations.seidel.gradient(u, &tau) * bundle.scale
        } else {
            Vector2::zeros()
        };
        let p = Vector3::new(
            rho * u.x,
            rho * u.y,
            self.optics.cardinal_points().exit_pupil,
        );
        let dir = bundle.image.coords + Vector3::new(eps.x, eps.y, 0.0) - p;
        let n = self.optics.sensor_plane().normal;
        let denom = n.dot(&dir);
        if denom == 0.0 {
            return None;
        }
        let q = p - dir * (n.dot(&p) / denom);
        Some(self.optics.sensor_pixel(&Point3::from(q)))
    }

    /// Whether the ray through `u` (from the bundle's centre, pupil radii) passes the lens.
    #[must_use]
    pub fn passes(&self, bundle: &Bundle, u: &Vector2<f64>) -> bool {
        self.aberrations.vignette.is_none_or(|v| {
            (bundle.centre + u - bundle.tan * v.shift_per_tan).norm_squared() <= v.radius * v.radius
        })
    }

    /// The pixel where the ray of `bundle` through `u` (from the bundle's centre, pupil radii)
    /// meets the sensor, whether or not the lens passes it ([`RealLens::passes`]).
    #[must_use]
    pub fn ray_pixel(&self, bundle: &Bundle, u: &Vector2<f64>) -> Option<Point2<f64>> {
        self.hit(bundle, &(bundle.centre + u), true)
    }

    /// The true projection of `point`: its chief ray, through the centre of the walked pupil,
    /// without ray aberration. With no pupil walk it is the paraxial one.
    ///
    /// # Errors
    ///
    /// As [`RealLens::bundle`], and for a ray parallel to the sensor.
    pub fn chief_pixel(&self, point: &Point3<f64>) -> Result<Point2<f64>> {
        let bundle = self.bundle(point)?;
        self.hit(&bundle, &bundle.centre, false)
            .ok_or_else(|| Error::InvalidInput("a chief ray parallel to the sensor".into()))
    }

    /// The paraxial projection of `point`: the ray through the paraxial pupils' centres.
    ///
    /// # Errors
    ///
    /// As [`RealLens::chief_pixel`].
    pub fn paraxial_pixel(&self, point: &Point3<f64>) -> Result<Point2<f64>> {
        let bundle = self.bundle(point)?;
        self.hit(&bundle, &Vector2::zeros(), false)
            .ok_or_else(|| Error::InvalidInput("a chief ray parallel to the sensor".into()))
    }
}
