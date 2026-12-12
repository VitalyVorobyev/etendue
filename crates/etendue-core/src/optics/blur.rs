//! Blur on a [`CameraOptics`]: the geometric circle of confusion, the plane of best focus, the
//! depth of field and the Airy disc.
//!
//! The geometric circle of confusion is the exit pupil (diameter `m_p · f / N`) projected from
//! the image point onto the sensor. It uses the sensor's axial position at the image's lateral
//! position (the thick-lens formulas of `docs/derivations/scheimpflug_pobf.md` do the same; with
//! `e = 0` and `g = 0` the two agree).
//!
//! - **Exact:** without tilt; and with tilt, its zero locus (the plane of best focus, the
//!   conjugate of the sensor plane) and the blur's centre (the chief ray).
//! - **First order with tilt, off that plane:** the oblique chief ray meets the tilted sensor
//!   beside the paraxial image's position. Over a ±0.2 rad field the diameter is within
//!   `0.6 · tan θ` (relative) of the traced ellipse's mean diameter, θ the sensor's tilt from the
//!   axis: about 5 % at 5°.

use nalgebra::{Point3, Vector3};

use super::camera_optics::{CameraOptics, invalid};
use super::lens::DepthOfField;
use crate::Result;

impl CameraOptics {
    /// The geometric circle-of-confusion diameter at the sensor (m) of a point in the mechanical
    /// frame: the exit pupil projected from the point's image onto the sensor, at the sensor's
    /// axial position at the image's lateral position.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a point at or inside the front focal plane (no real
    /// image).
    pub fn coc_m(&self, point: &Point3<f64>) -> Result<f64> {
        let f = self.lens().focal_length_m;
        let points = self.cardinal_points();
        if (point.z - points.front_principal).partial_cmp(&f) != Some(std::cmp::Ordering::Greater) {
            return Err(invalid(format!(
                "a point at z = {} m forms no real image (front focal plane at {} m)",
                point.z, points.front_focal
            )));
        }
        let image = self.image_of(point)?;
        let n = &self.sensor_plane().normal;
        let sensor_z = -(n.x * image.x + n.y * image.y) / n.z;
        Ok(self.exit_pupil_diameter_m() * (image.z - sensor_z).abs()
            / (points.exit_pupil - image.z))
    }

    /// [`CameraOptics::coc_m`] in pixels.
    ///
    /// # Errors
    ///
    /// As [`CameraOptics::coc_m`].
    pub fn coc_px(&self, point: &Point3<f64>) -> Result<f64> {
        Ok(self.coc_m(point)? / self.pixel_pitch_m())
    }

    /// The plane of best focus in the mechanical frame: a point on it (the focus point on the
    /// axis) and its unit normal (toward `+z`). It is the conjugate of the sensor plane, so a
    /// point on it has zero blur.
    ///
    /// # Errors
    ///
    /// Propagates [`CameraOptics::object_of`] (a sensor tilted through the rear focal plane).
    pub fn plane_of_best_focus(&self) -> Result<(Point3<f64>, Vector3<f64>)> {
        let step = 1e-3;
        let s = self.sensor_plane();
        let p0 = self.object_of(&Point3::origin())?;
        let px = self.object_of(&Point3::from(step * s.x_axis))?;
        let py = self.object_of(&Point3::from(step * s.y_axis))?;
        let normal = (px - p0).cross(&(py - p0)).normalize();
        Ok((p0, if normal.z < 0.0 { -normal } else { normal }))
    }

    /// The axial depth of field for a blur limit `coc_limit_m` (m, at the sensor), as `z` in
    /// the mechanical frame, and the hyperfocal focus distance from the datum.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a non-positive limit, or one at least the exit pupil
    /// (every depth would pass).
    pub fn depth_of_field(&self, coc_limit_m: f64) -> Result<DepthOfField> {
        let c = coc_limit_m;
        let dx = self.exit_pupil_diameter_m();
        if !(c > 0.0 && c < dx) {
            return Err(invalid(format!(
                "the blur limit must be positive and below the exit pupil diameter {dx} m, got {c}"
            )));
        }
        let f = self.lens().focal_length_m;
        let v0 = self.image_distance_m();
        let points = self.cardinal_points();
        // Distances behind H′: the exit pupil, and the image of each limit.
        let s_exit = points.rear_principal - points.exit_pupil;
        let object_z = |s: f64| points.front_principal + f * s / (s - f);
        let near = object_z((dx * v0 - c * s_exit) / (dx - c));
        let far_image = (dx * v0 + c * s_exit) / (dx + c);
        let far = (far_image > f).then(|| object_z(far_image));
        // The focus at which the far limit's image reaches the rear focal point.
        let v_h = (f * (dx + c) - c * s_exit) / dx;
        let hyperfocal = v_h + self.lens().principal_gap_m + f * v_h / (v_h - f);
        Ok(DepthOfField {
            near,
            far,
            hyperfocal,
        })
    }

    /// The diffraction blur: the Airy disc's diameter to its first zero, `2.44 · λ · N_w` (m).
    #[must_use]
    pub fn airy_diameter_m(&self, wavelength_m: f64) -> f64 {
        2.44 * wavelength_m * self.working_f_number()
    }
}
