//! Blur on a [`CameraOptics`]: the circle of confusion, the plane of best focus, the depth of
//! field and the Airy disc. These are the design tool's diameters; [`crate::BlurBudget`]
//! gives the same blur as a covariance, in the detectors' vocabulary.
//!
//! - **The circle of confusion** ([`CameraOptics::coc_m`]) is the diameter of the uniform disc
//!   with the defocus footprint's second moment, `4 σ` ([`crate::DefocusFootprint`]).
//!   It is the uniformly filled pupil's ([`crate::PupilWeighting::Uniform`]); a point near the
//!   lens changes σ only at second order. Without tilt the footprint is that disc: the exit pupil
//!   (diameter `m_p · f / N`) projected from the image point onto the sensor. With tilt it is an
//!   ellipse-like footprint, and `4 σ` is its second moment's, exactly for an ideal lens with a
//!   uniformly filled pupil. (Until P25a it was the disc at the sensor's axial position under
//!   the image, first order in the tilt: as σ, with `m_p = 1`, 3.9 % RMS (5.2 % max) at ≤ 5°,
//!   and 11.9 % RMS (16.6 % max) about one axis and 13.4 % RMS (26.4 % max) about both at
//!   10–15°; worse for a wider exit cone, 13.7 % RMS and 47.6 % max over gate G25.1's set.)
//! - **The plane of best focus** ([`CameraOptics::plane_of_best_focus`]) is the conjugate of the
//!   sensor plane, in closed form: the Scheimpflug and hinge rule. It depends on the conjugates
//!   only, not on the pupils.
//! - **The depth of field** ([`CameraOptics::depth_of_field`]) is along the axis, for the
//!   untilted disc. With a sensor tilted by θ the footprint on the axis is larger by about
//!   `θ² / 4` (relative; 1.7 % at 15°).
//! - **The Airy disc** ([`CameraOptics::airy_diameter_m`]) is the diameter to its first zero,
//!   `2.44 λ N_w`. It is a design-tool size, not a σ: the blur budget takes diffraction as the
//!   Airy pattern's best-fit Gaussian instead ([`crate::AIRY_SIGMA_PER_LAMBDA_N`]).

use nalgebra::{Point3, Vector3};

use crate::error::invalid;
use crate::lens::DepthOfField;
use crate::pupil::PupilWeighting;
use crate::{CameraOptics, Result};

/// The plane of best focus, in the mechanical frame (m): where the sensor plane's conjugate lies,
/// so that a point on it has no defocus.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct FocusPlane {
    /// Where it crosses the lens axis: the focus point, `focus_distance_m` from the datum.
    pub point: Point3<f64>,
    /// Its unit normal, toward `+z`.
    pub normal: Vector3<f64>,
}

impl FocusPlane {
    /// The signed distance of `point` from the plane (m), positive on the far side (`+z`).
    #[must_use]
    pub fn signed_distance(&self, point: &Point3<f64>) -> f64 {
        self.normal.dot(&(point - self.point))
    }
}

impl CameraOptics {
    /// The circle-of-confusion diameter at the sensor (m) of a point in the mechanical frame:
    /// `4 σ` of its defocus footprint with a uniformly filled pupil, the diameter of the uniform
    /// disc with the same second moment (the circle of confusion).
    ///
    /// # Errors
    ///
    /// As [`CameraOptics::defocus_footprint`].
    pub fn coc_m(&self, point: &Point3<f64>) -> Result<f64> {
        let footprint = self.footprint(point, &PupilWeighting::Uniform)?;
        Ok(4.0 * (footprint.covariance.trace() / 2.0).sqrt())
    }

    /// [`CameraOptics::coc_m`] in pixels.
    ///
    /// # Errors
    ///
    /// As [`CameraOptics::coc_m`].
    pub fn coc_px(&self, point: &Point3<f64>) -> Result<f64> {
        Ok(self.coc_m(point)? / self.pixel_pitch_m())
    }

    /// The plane of best focus: the conjugate of the sensor plane.
    ///
    /// The sensor `n · Q = 0` meets the rear principal plane `z = v0` in the line
    /// `n_x x + n_y y = −n_z v0`. The principal planes are conjugate at unit magnification, so
    /// the plane of best focus meets the front principal plane in the same line (the hinge
    /// rule), and it passes through the focus point `(0, 0, z_H + d)`. Hence its normal is
    /// `(−n_x, −n_y, n_z · m0)` normalised, `m0 = v0 / d`.
    #[must_use]
    pub fn plane_of_best_focus(&self) -> FocusPlane {
        let n = &self.sensor_plane().normal;
        let normal = Vector3::new(-n.x, -n.y, n.z * self.magnification()).normalize();
        FocusPlane {
            point: Point3::new(
                0.0,
                0.0,
                self.cardinal_points().front_principal + self.object_distance_m(),
            ),
            normal,
        }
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
