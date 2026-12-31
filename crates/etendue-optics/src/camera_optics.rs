//! A camera's optics: a sensor behind an ideal thick lens with pupils, placed by its body.

use nalgebra::{Isometry3, Matrix3, Point2, Point3, Translation3, UnitQuaternion, Vector3};

use crate::Result;
use crate::error::invalid;
use crate::lens::{CardinalPoints, Lens, SensorPlane};
use crate::tilt::{MAX_SENSOR_TILT_RAD, to_model};

/// A sensor behind a thick lens, focused at a distance, with the sensor possibly tilted. See the
/// docs below.
///
/// [`CameraOptics`] owns every conversion between the camera's **mechanical frame** M (where a
/// scene places the camera) and the optical points that the lens and its focus setting put on
/// M's axis. Callers give points in M and get images, sensor points and blur back.
///
/// # Frames
///
/// M has its origin at the image-plane datum S (where the lens axis meets the nominal image
/// plane) and the calibration-rs/OpenCV axes: `+z` along the lens axis toward the object, `+x`
/// along the sensor rows, `+y` down. The optical points sit on M's `z` axis:
///
/// | Point | `z` in M |
/// |---|---|
/// | S, the sensor pivot | `0` |
/// | H′, the rear principal point | `v0` |
/// | H, the front principal point | `v0 + g` |
/// | E, the entrance pupil | `v0 + g + e` |
/// | E′, the exit pupil | `v0 − s′E`, `s′E = f·e / (e − f)` |
/// | F′, F, the focal points | `v0 − f`, `v0 + g + f` |
///
/// `v0` is the image distance for the focus distance `D`, which is measured from S, as lens
/// focus scales are. With `T = D − g`, the object distance `d` (from H) and `v0` (from H′) solve
/// `d + v0 = T`, `1/d + 1/v0 = 1/f`:
///
/// ```text
/// v0 = (T − √(T² − 4fT)) / 2,     d = T − v0         (T ≥ 4f)
/// ```
///
/// When `v0` is what is known (a sensor on a shim, a flange that has moved), the same two equations
/// give the focus distance: `d = f·v0 / (v0 − f)`, `D = d + g + v0`
/// ([`CameraOptics::from_image_distance`]).
///
/// The lens focuses as a unit: refocusing moves H, H′, E and E′ together, and the focal length
/// in pixels changes with them (focus breathing).
///
/// # Chief rays
///
/// The chief ray of every object point passes through the entrance pupil E, so a pinhole's
/// centre of projection is E. The projection frame P has its origin at E and M's axes. In image
/// space the chief rays leave E′ with their slopes divided by the pupil magnification
/// `m_p = f / (f − e)` and meet the sensor. The sensor is read out upright: pixel `u` grows
/// against the sensor's physical `x`, from the principal point where the axis meets it.
#[derive(Clone, Debug)]
pub struct CameraOptics {
    lens: Lens,
    pixel_pitch_m: f64,
    focus_distance_m: f64,
    tilt: [f64; 2],
    v0: f64,
    d: f64,
    pupil_magnification: f64,
    points: CardinalPoints,
    sensor: SensorPlane,
    principal_point: [f64; 2],
    mech_se3_projection: Isometry3<f64>,
}

fn finite(name: &str, x: f64) -> Result<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(invalid(format!("{name} must be finite, got {x}")))
    }
}

/// Checks what both constructors take besides the focus setting.
fn check(lens: &Lens, pixel_pitch_m: f64, tilt: [f64; 2], principal_point: [f64; 2]) -> Result<()> {
    let f = finite("focal length", lens.focal_length_m)?;
    finite("principal gap", lens.principal_gap_m)?;
    let e = finite("entrance pupil position", lens.entrance_pupil_m)?;
    finite("f-number", lens.f_number)?;
    finite("pixel pitch", pixel_pitch_m)?;
    let [tilt_x, tilt_y] = [finite("tilt x", tilt[0])?, finite("tilt y", tilt[1])?];
    finite("principal point x", principal_point[0])?;
    finite("principal point y", principal_point[1])?;
    if tilt_x.abs() > MAX_SENSOR_TILT_RAD || tilt_y.abs() > MAX_SENSOR_TILT_RAD {
        return Err(invalid(format!(
            "the sensor tilt [{tilt_x}, {tilt_y}] rad exceeds {MAX_SENSOR_TILT_RAD} rad (45°) \
             about an axis"
        )));
    }
    if f <= 0.0 || lens.f_number <= 0.0 || pixel_pitch_m <= 0.0 {
        return Err(invalid(format!(
            "focal length, f-number and pixel pitch must be positive, got {f}, {}, {pixel_pitch_m}",
            lens.f_number
        )));
    }
    if e >= f {
        return Err(invalid(format!(
            "the entrance pupil ({e} m from H) must lie inside the front focal length ({f} m)"
        )));
    }
    Ok(())
}

/// The focus setting: the distance `D` from the datum, and the conjugate pair `v0`, `d`.
struct Conjugates {
    focus_distance_m: f64,
    v0: f64,
    d: f64,
}

impl CameraOptics {
    /// The optics of `lens` on a sensor of pitch `pixel_pitch_m`, focused at `focus_distance_m`
    /// from the image-plane datum, with the sensor at physical tilt `tilt = [τx, τy]` (radians)
    /// about the datum point, and the lens axis meeting the sensor at `principal_point` (px).
    /// [`Lens::datum_focus_distance_m`] gives the focus distance for an in-focus plane measured
    /// from H or E, and [`crate::physical_tilt_from_model`] the physical tilt for a calibrated
    /// one.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a non-positive focal length, f-number or pitch, a
    /// non-finite value, a tilt beyond [`MAX_SENSOR_TILT_RAD`] about either axis, an entrance pupil
    /// at or beyond the front focal point (`e ≥ f`), or a focus closer than the lens can reach
    /// (`D − g ≤ 4f`).
    pub fn new(
        lens: Lens,
        pixel_pitch_m: f64,
        focus_distance_m: f64,
        tilt: [f64; 2],
        principal_point: [f64; 2],
    ) -> Result<Self> {
        let big_d = finite("focus distance", focus_distance_m)?;
        check(&lens, pixel_pitch_m, tilt, principal_point)?;
        let f = lens.focal_length_m;
        let t = big_d - lens.principal_gap_m;
        if t.partial_cmp(&(4.0 * f)) != Some(std::cmp::Ordering::Greater) {
            return Err(invalid(format!(
                "a focus distance of {big_d} m is closer than this lens can focus: \
                 D − g must exceed 4f = {} m",
                4.0 * f
            )));
        }
        let v0 = (t - (t * t - 4.0 * f * t).sqrt()) / 2.0;
        let conjugates = Conjugates {
            focus_distance_m: big_d,
            v0,
            d: t - v0,
        };
        Ok(Self::assemble(
            lens,
            pixel_pitch_m,
            conjugates,
            tilt,
            principal_point,
        ))
    }

    /// The optics of `lens` with its rear principal plane H′ at `image_distance_m` (`v0`) in front
    /// of the image-plane datum; the other arguments are those of [`CameraOptics::new`]. The focus
    /// distance is the result ([`CameraOptics::focus_distance_m`]). Use it when the lens or the
    /// sensor is moved by something other than the focus ring, such as a shim or thermal expansion.
    ///
    /// The mechanical frame stays on the sensor. When the lens is fixed and the sensor moves back by
    /// `δ`, the lens's points all move by `+δ` in this frame, and the frame by `−δ` in the world.
    ///
    /// For `v0 < 2f` the camera is the one that [`CameraOptics::new`] gives for the resulting focus
    /// distance; close to `2f`, where that distance barely depends on `v0`, `new` loses digits and
    /// then refuses. From `v0 = 2f` on, the magnification `v0 / d` is 1 or more, which `new` never
    /// returns: a focus distance belongs to two conjugate pairs, and `new` takes the one with the
    /// image nearer the lens. To change one input of a camera, do not rebuild it from its focus
    /// distance.
    ///
    /// Near `v0 = f` the object distance is very sensitive to the image distance,
    /// `dd/dv0 = −(d / v0)²`.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for an image distance at or inside the focal length (no real
    /// plane is in focus) or so large that the magnification overflows, and for the lens, pitch,
    /// tilt and principal point that [`CameraOptics::new`] refuses.
    pub fn from_image_distance(
        lens: Lens,
        pixel_pitch_m: f64,
        image_distance_m: f64,
        tilt: [f64; 2],
        principal_point: [f64; 2],
    ) -> Result<Self> {
        let v0 = finite("image distance", image_distance_m)?;
        check(&lens, pixel_pitch_m, tilt, principal_point)?;
        let f = lens.focal_length_m;
        if v0 <= f {
            return Err(invalid(format!(
                "an image distance of {v0} m puts no real plane in focus: it must exceed the \
                 focal length {f} m"
            )));
        }
        let d = f * v0 / (v0 - f);
        let focus_distance_m = d + lens.principal_gap_m + v0;
        if !(d > 0.0 && focus_distance_m.is_finite() && (v0 / d).is_finite()) {
            return Err(invalid(format!(
                "an image distance of {v0} m with a focal length of {f} m is beyond the range of \
                 the arithmetic"
            )));
        }
        let conjugates = Conjugates {
            focus_distance_m,
            v0,
            d,
        };
        Ok(Self::assemble(
            lens,
            pixel_pitch_m,
            conjugates,
            tilt,
            principal_point,
        ))
    }

    /// The same optics with the lens axis meeting the sensor at `principal_point` (px): the camera
    /// of a cropped or padded image.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a non-finite principal point.
    pub fn with_principal_point(mut self, principal_point: [f64; 2]) -> Result<Self> {
        finite("principal point x", principal_point[0])?;
        finite("principal point y", principal_point[1])?;
        self.principal_point = principal_point;
        Ok(self)
    }

    /// The camera for checked inputs and its conjugates: where the lens's points are in M.
    fn assemble(
        lens: Lens,
        pixel_pitch_m: f64,
        conjugates: Conjugates,
        tilt: [f64; 2],
        principal_point: [f64; 2],
    ) -> Self {
        let Conjugates {
            focus_distance_m,
            v0,
            d,
        } = conjugates;
        let f = lens.focal_length_m;
        let g = lens.principal_gap_m;
        let e = lens.entrance_pupil_m;
        let pupil_magnification = f / (f - e);
        let exit_from_rear = f * e / (e - f);
        let points = CardinalPoints {
            rear_principal: v0,
            front_principal: v0 + g,
            entrance_pupil: v0 + g + e,
            exit_pupil: v0 - exit_from_rear,
            rear_focal: v0 - f,
            front_focal: v0 + g + f,
        };
        // P is M moved to the entrance pupil, unrotated.
        let mech_se3_projection = Isometry3::from_parts(
            Translation3::new(0.0, 0.0, points.entrance_pupil),
            UnitQuaternion::identity(),
        );
        Self {
            lens,
            pixel_pitch_m,
            focus_distance_m,
            tilt,
            v0,
            d,
            pupil_magnification,
            points,
            sensor: SensorPlane::tilted(tilt[0], tilt[1]),
            principal_point,
            mech_se3_projection,
        }
    }

    /// The lens.
    #[must_use]
    pub fn lens(&self) -> &Lens {
        &self.lens
    }

    /// The pixel pitch (m).
    #[must_use]
    pub fn pixel_pitch_m(&self) -> f64 {
        self.pixel_pitch_m
    }

    /// The focus distance from the image-plane datum (m).
    #[must_use]
    pub fn focus_distance_m(&self) -> f64 {
        self.focus_distance_m
    }

    /// The physical sensor tilt `[τx, τy]` (radians): the sensor's own, as built.
    #[must_use]
    pub fn physical_tilt(&self) -> [f64; 2] {
        self.tilt
    }

    /// The calibrated (calibration-rs model) tilt `[τx′, τy′]` (radians) of this camera:
    /// [`crate::model_tilt_from_physical`] of its physical tilt and pupil magnification. Exact for
    /// a tilt about one axis or `m_p = 1`; about both axes with `m_p ≠ 1` no skew-free model holds
    /// the camera, and this is the tilt of its homography's last row.
    #[must_use]
    pub fn model_tilt(&self) -> [f64; 2] {
        to_model(self.tilt, self.pupil_magnification)
    }

    /// The image distance at the focus setting: H′ to the sensor (m).
    #[must_use]
    pub fn image_distance_m(&self) -> f64 {
        self.v0
    }

    /// The object distance at the focus setting: H to the plane in focus (m).
    #[must_use]
    pub fn object_distance_m(&self) -> f64 {
        self.d
    }

    /// The lateral magnification at the focus setting, `v0 / d` (positive; the image is
    /// inverted).
    #[must_use]
    pub fn magnification(&self) -> f64 {
        self.v0 / self.d
    }

    /// The pupil magnification `m_p = D_exit / D_entrance = f / (f − e)`.
    #[must_use]
    pub fn pupil_magnification(&self) -> f64 {
        self.pupil_magnification
    }

    /// The entrance pupil diameter `f / N` (m).
    #[must_use]
    pub fn entrance_pupil_diameter_m(&self) -> f64 {
        self.lens.focal_length_m / self.lens.f_number
    }

    /// The exit pupil diameter `m_p · f / N` (m).
    #[must_use]
    pub fn exit_pupil_diameter_m(&self) -> f64 {
        self.pupil_magnification * self.entrance_pupil_diameter_m()
    }

    /// The working (effective) f-number at the focus setting, `N · (1 + m / m_p)`.
    #[must_use]
    pub fn working_f_number(&self) -> f64 {
        self.lens.f_number * (1.0 + self.magnification() / self.pupil_magnification)
    }

    /// The optical points on the axis, in the mechanical frame.
    #[must_use]
    pub fn cardinal_points(&self) -> &CardinalPoints {
        &self.points
    }

    /// The sensor plane in the mechanical frame.
    #[must_use]
    pub fn sensor_plane(&self) -> &SensorPlane {
        &self.sensor
    }

    /// The principal point `[cx, cy]` (px): where the lens axis meets the sensor.
    #[must_use]
    pub fn principal_point(&self) -> [f64; 2] {
        self.principal_point
    }

    /// The projection frame P (origin at the entrance pupil) in the mechanical frame.
    #[must_use]
    pub fn mech_se3_projection(&self) -> &Isometry3<f64> {
        &self.mech_se3_projection
    }

    /// Where `pixel` lies on the physical sensor, in the mechanical frame: `pitch` per pixel along
    /// the sensor's axes from the principal point, which is at S, with the image read out upright.
    /// Distortion does not enter: it bends the rays that reach a pixel, but it does not move the
    /// pixel.
    #[must_use]
    pub fn sensor_point(&self, pixel: &Point2<f64>) -> Point3<f64> {
        let [cx, cy] = self.principal_point;
        let (du, dv) = (
            (pixel.x - cx) * self.pixel_pitch_m,
            (pixel.y - cy) * self.pixel_pitch_m,
        );
        Point3::from(-du * self.sensor.x_axis - dv * self.sensor.y_axis)
    }

    /// The pixel of a point on the sensor plane (in the mechanical frame): the inverse of
    /// [`CameraOptics::sensor_point`].
    #[must_use]
    pub fn sensor_pixel(&self, point: &Point3<f64>) -> Point2<f64> {
        let [cx, cy] = self.principal_point;
        Point2::new(
            cx - point.coords.dot(&self.sensor.x_axis) / self.pixel_pitch_m,
            cy - point.coords.dot(&self.sensor.y_axis) / self.pixel_pitch_m,
        )
    }

    /// The exact map from directions at the entrance pupil to pixels, as a homography `H`: a point
    /// at `(x, y, z)` in the projection frame P ([`CameraOptics::mech_se3_projection`]) is seen at
    /// `p.xy() / p.z` with `p = H · (x/z, y/z, 1)`, if `p.z > 0`: beyond, the ray leaves the lens
    /// away from a strongly tilted sensor. Distortion is not part of it.
    ///
    /// Its last row is the sensor normal with `x` and `y` divided by the pupil magnification, so
    /// without a tilt `H` is the pinhole matrix `[[fx, 0, cx], [0, fx, cy], [0, 0, 1]]` with
    /// `fx = m0 · (d − e) / pitch`, `m0 = v0 / d`. With a tilt it is not upper triangular; about
    /// both axes with `m_p ≠ 1` it holds a skew ([`crate::physical_tilt_from_model`]).
    #[must_use]
    pub fn pixel_homography(&self) -> Matrix3<f64> {
        // The chief ray leaves E′ with slopes q/m_p and meets the sensor (the image is inverted,
        // and read out upright).
        let sensor = &self.sensor;
        let [cx, cy] = self.principal_point;
        let scale = Matrix3::from_diagonal(&Vector3::new(
            1.0 / self.pupil_magnification,
            1.0 / self.pupil_magnification,
            1.0,
        ));
        let z_exit = self.points.exit_pupil;
        let dn = scale * sensor.normal;
        let n_e = z_exit * sensor.normal.z;
        let row = |c: f64, axis: &Vector3<f64>| -> Vector3<f64> {
            c * dn - (z_exit * axis.z * dn - n_e * (scale * axis)) / self.pixel_pitch_m
        };
        Matrix3::from_rows(&[
            row(cx, &sensor.x_axis).transpose(),
            row(cy, &sensor.y_axis).transpose(),
            dn.transpose(),
        ])
    }

    /// The paraxial (Gaussian) image of a point given in the mechanical frame.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a point in the front focal plane (its image is at infinity).
    pub fn image_of(&self, point: &Point3<f64>) -> Result<Point3<f64>> {
        let f = self.lens.focal_length_m;
        let d = point.z - self.points.front_principal;
        if (d - f).abs() < 1e-15 {
            return Err(invalid(
                "a point in the front focal plane images at infinity",
            ));
        }
        let s = f * d / (d - f);
        // `−s / d`, written so that a point on H (d = 0) has its unit magnification.
        let m = f / (f - d);
        Ok(Point3::new(
            m * point.x,
            m * point.y,
            self.points.rear_principal - s,
        ))
    }

    /// The object whose paraxial image is `image` (both in the mechanical frame).
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for an image point in the rear focal plane.
    pub fn object_of(&self, image: &Point3<f64>) -> Result<Point3<f64>> {
        let f = self.lens.focal_length_m;
        let s = self.points.rear_principal - image.z;
        if (s - f).abs() < 1e-15 {
            return Err(invalid(
                "an image point in the rear focal plane comes from infinity",
            ));
        }
        let d = f * s / (s - f);
        // `−d / s`, written so that a point on H′ (s = 0) has its unit magnification.
        let m = f / (f - s);
        Ok(Point3::new(
            m * image.x,
            m * image.y,
            self.points.front_principal + d,
        ))
    }
}
