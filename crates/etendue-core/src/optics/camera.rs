//! A physical camera: a [`CameraOptics`] and its equivalent calibration-rs pinhole.
//!
//! This is the camera model of ADR 0008. The optics (the lens, its points in the camera's
//! mechanical frame M, the sensor, the blur) are `etendue-optics`'s [`CameraOptics`] (ADR 0012),
//! which [`PhysicalCamera::optics`] gives. This module adds the bridge to calibration-rs: the
//! equivalent pinhole about the entrance pupil, and projection through it.
//!
//! # Projection
//!
//! The chief ray of every object point passes through the entrance pupil E, so the pinhole's
//! centre of projection is E. The projection frame P has its origin at E and M's axes. In image
//! space the chief rays leave E′ with their slopes divided by the pupil magnification
//! `m_p = f / (f − e)` and meet the sensor `L′ = z_E′` behind E′. For an untilted sensor that is
//! the pinhole
//!
//! ```text
//! fx = fy = L′ / (m_p · pitch) = m0 · (d − e) / pitch,     m0 = v0 / d.
//! ```
//!
//! A tilted sensor makes the exact map from P's normalised coordinates to pixels a homography.
//! It is decomposed into calibration-rs's `K · H(τ′)` (OpenCV's tilted-sensor model):
//! - the model tilt τ′ comes from the homography's last row;
//! - `K = H_phys · H(τ′)⁻¹`.
//!
//! With `m_p = 1` the model tilt is the physical one, and K is the plain pinhole. With
//! `m_p ≠ 1`:
//! - for a tilt about one axis, `tan τ′ = tan τ / m_p`, and that axis's focal length scales by
//!   `cos τ′ / cos τ`;
//! - for a tilt about both axes, the camera has a skew, and calibration-rs's intrinsics have
//!   none (since 0.10). With `H_phys = K_A · R_s · diag(1/m_p, 1/m_p, 1)` (`R_s` the sensor's
//!   rotation, `K_A` skew-free), `Ω = H_phys H_physᵀ` has the skew term
//!   `(1 − 1/m_p²) · u · v / m_p²`, `(u, v)` the lens axis's components along the sensor's rows
//!   and columns. Ω does not change when P is rotated, and calibration-rs's `K · H(τ′)` is a
//!   skew-free K times a rotation, so by the uniqueness of the RQ decomposition no frame and no
//!   tilt reproduce the camera. [`PhysicalCamera::new`] refuses it. Its optics, blur included,
//!   are still [`CameraOptics`]'s, which accepts any tilt.
//!
//! The decomposition is exact for every camera it accepts. The tests compare it with an
//! independent paraxial trace ([`crate::optics::paraxial`]).

use nalgebra::{Matrix3, Point2, Point3, Vector3};
use vision_calibration_core::{
    CameraModel, CameraParams, FxFyCxCy, ScheimpflugParams, SensorParams,
};

pub use etendue_optics::{CameraOptics, CardinalPoints, DepthOfField, Focusing, Lens, SensorPlane};

use crate::{Error, Result};

fn invalid(reason: impl Into<String>) -> Error {
    Error::InvalidInput {
        reason: reason.into(),
    }
}

/// A camera body with a sensor and a thick lens, focused at a distance, and its equivalent
/// calibration-rs pinhole. Its optics are [`PhysicalCamera::optics`]. See the module docs.
#[derive(Clone, Debug)]
pub struct PhysicalCamera {
    optics: CameraOptics,
    pinhole: CameraParams,
    model: CameraModel,
}

/// The model tilt τ′ whose tilted-sensor homography has `row` as its last row (up to scale), and
/// `K = h · H(τ′)⁻¹` normalised to `K[2,2] = 1`.
fn decompose(h: &Matrix3<f64>) -> Result<([f64; 2], Matrix3<f64>)> {
    let row = h.row(2).transpose();
    let n = row.norm();
    let r = if row.z < 0.0 { -row / n } else { row / n };
    let tilt_y = libm::asin(r.x.clamp(-1.0, 1.0));
    let tilt_x = libm::atan2(-r.y, r.z);
    let sensor = ScheimpflugParams { tilt_x, tilt_y }.compile();
    let k = h * sensor.h_inv;
    if k[(2, 2)].abs() < f64::EPSILON || !k.iter().all(|x| x.is_finite()) {
        return Err(Error::Numerical(format!(
            "degenerate sensor homography {h}"
        )));
    }
    Ok(([tilt_x, tilt_y], k / k[(2, 2)]))
}

/// The exact map from M's normalised coordinates at E, q = (x/z, y/z, 1), to pixels: the chief
/// ray leaves E′ with slopes q/m_p and meets the sensor (the image is inverted, and read out
/// upright).
fn sensor_homography(optics: &CameraOptics) -> Matrix3<f64> {
    let pupil_magnification = optics.pupil_magnification();
    let pixel_pitch_m = optics.pixel_pitch_m();
    let sensor = optics.sensor_plane();
    let [cx, cy] = optics.principal_point();
    let scale = Matrix3::from_diagonal(&Vector3::new(
        1.0 / pupil_magnification,
        1.0 / pupil_magnification,
        1.0,
    ));
    let z_exit = optics.cardinal_points().exit_pupil;
    let dn = scale * sensor.normal;
    let n_e = z_exit * sensor.normal.z;
    let row = |c: f64, axis: &Vector3<f64>| -> Vector3<f64> {
        c * dn - (z_exit * axis.z * dn - n_e * (scale * axis)) / pixel_pitch_m
    };
    Matrix3::from_rows(&[
        row(cx, &sensor.x_axis).transpose(),
        row(cy, &sensor.y_axis).transpose(),
        dn.transpose(),
    ])
}

impl PhysicalCamera {
    /// A camera with `lens` on a sensor of pitch `pixel_pitch_m`, focused at `focus_distance_m`
    /// from the image-plane datum, with the sensor tilted by `tilt = [τx, τy]` (radians) about
    /// the datum point. `as_built` gives what the optics do not determine: the principal point
    /// and the distortion. Its focal lengths, skew and sensor model are replaced by the derived
    /// ones.
    ///
    /// # Errors
    ///
    /// As [`CameraOptics::new`], and [`Error::InvalidInput`] for a sensor tilted about both axes
    /// behind a lens whose pupil magnification is not 1 (its equivalent pinhole needs a skew,
    /// which calibration-rs's intrinsics do not have). [`Error::Numerical`] if the tilted sensor
    /// cannot be expressed in calibration-rs's model.
    pub fn new(
        lens: Lens,
        pixel_pitch_m: f64,
        focus_distance_m: f64,
        tilt: [f64; 2],
        as_built: &CameraParams,
    ) -> Result<Self> {
        let built = &as_built.intrinsics;
        let (cx, cy) = (built.cx, built.cy);
        let optics = CameraOptics::new(lens, pixel_pitch_m, focus_distance_m, tilt, [cx, cy])?;
        let [tilt_x, tilt_y] = optics.physical_tilt();
        let pupil_magnification = optics.pupil_magnification();
        let h_phys = sensor_homography(&optics);

        // Decompose into calibration-rs's K · H(τ′). K must be upper triangular: a lower-left
        // term (a compound tilt with m_p ≠ 1) has no skew-free equivalent.
        let ([model_tilt_x, model_tilt_y], k) = decompose(&h_phys)?;
        if k[(1, 0)].abs() > 1e-14 * h_phys[(0, 0)].abs().max(1.0) {
            return Err(invalid(format!(
                "a sensor tilted about both axes ({tilt_x}, {tilt_y} rad) behind a lens with pupil \
                 magnification {pupil_magnification} has no equivalent pinhole without skew; \
                 tilt about one axis, or use a lens whose entrance pupil is at its principal plane"
            )));
        }
        if !(k[(0, 0)] > 0.0 && k[(1, 1)] > 0.0) {
            return Err(Error::Numerical(format!(
                "derived focal lengths are not positive: {k}"
            )));
        }
        let mut pinhole = as_built.clone();
        pinhole.intrinsics = FxFyCxCy {
            fx: k[(0, 0)],
            fy: k[(1, 1)],
            cx,
            cy,
        };
        pinhole.sensor = if tilt_x == 0.0 && tilt_y == 0.0 {
            SensorParams::Identity
        } else {
            SensorParams::Scheimpflug {
                params: ScheimpflugParams {
                    tilt_x: model_tilt_x,
                    tilt_y: model_tilt_y,
                },
            }
        };
        let model = pinhole
            .build()
            .map_err(|err| invalid(format!("the derived pinhole does not build: {err}")))?;
        Ok(Self {
            optics,
            pinhole,
            model,
        })
    }

    /// The camera's optics.
    #[must_use]
    pub fn optics(&self) -> &CameraOptics {
        &self.optics
    }

    /// The equivalent calibration-rs pinhole about P: what a calibration of this camera recovers.
    #[must_use]
    pub fn pinhole(&self) -> &CameraParams {
        &self.pinhole
    }

    /// The pixel of a point given in the mechanical frame; `None` behind the entrance pupil.
    #[must_use]
    pub fn project(&self, point: &Point3<f64>) -> Option<Point2<f64>> {
        self.model.project_point(
            &self
                .optics()
                .mech_se3_projection()
                .inverse_transform_point(point),
        )
    }

    /// The ray of a pixel in the mechanical frame: its origin (the entrance pupil) and a
    /// direction with unit `z` in P.
    #[must_use]
    pub fn backproject(&self, pixel: &Point2<f64>) -> (Point3<f64>, Vector3<f64>) {
        let ray = self.model.backproject_pixel(pixel);
        let mech_se3_projection = self.optics().mech_se3_projection();
        (
            mech_se3_projection.translation.vector.into(),
            mech_se3_projection.rotation * ray.direction,
        )
    }

    /// The size on an object of one pixel at the image centre, at depth `z` in the mechanical
    /// frame (m per px), from the derived pinhole.
    #[must_use]
    pub fn object_pixel_m(&self, z: f64) -> f64 {
        let params = &self.pinhole.intrinsics;
        (z - self.optics().cardinal_points().entrance_pupil) / params.fx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The skew of the camera whose map from P's normalised coordinates to pixels is `h`, relative
    /// to its focal length: from the RQ decomposition `h = U · Q` (U upper triangular, Q a
    /// rotation), through `Ω = h hᵀ = U Uᵀ`. Ω, and so the skew, is the same for `h · R` with any
    /// rotation R: no rotation of the projection frame changes it.
    fn relative_skew(h: &Matrix3<f64>) -> f64 {
        let o = h * h.transpose();
        let fy = (o[(1, 1)] - o[(1, 2)] * o[(1, 2)] / o[(2, 2)]).sqrt();
        let skew = (o[(0, 1)] - o[(0, 2)] * o[(1, 2)] / o[(2, 2)]) / fy;
        skew / fy
    }

    #[test]
    fn a_compound_tilt_behind_unequal_pupils_has_a_skew_whatever_the_frame() {
        // Ω's skew term is (1 − 1/m_p²) · u · v / m_p² in the sensor's axes, (u, v) the lens axis's
        // components along the sensor's rows and columns: zero only for m_p = 1 or a tilt about
        // one axis. calibration-rs's K · H(τ′) is a skew-free K times a rotation, so it cannot
        // hold such a camera exactly, and `PhysicalCamera::new` refuses it.
        let f = 0.025;
        let skew = |mp: f64, tilt: [f64; 2]| {
            let lens = Lens::new(f, 4.0).with_pupil_magnification(mp);
            let optics = CameraOptics::new(lens, 5e-6, 0.3, tilt, [640.0, 480.0]).unwrap();
            relative_skew(&sensor_homography(&optics))
        };
        assert!(skew(1.0, [0.26, 0.1]).abs() < 1e-15);
        assert!(skew(2.3, [0.26, 0.0]).abs() < 1e-15);
        assert!(skew(2.3, [0.0, 0.26]).abs() < 1e-15);
        // A small second angle is enough: 1.6e-3 of fy at (15°, 0.46°), about 0.9 px at 540 px
        // from the centre; 3.5e-4 at (5°, 0.29°).
        let small = skew(2.3, [0.26, 0.008]);
        assert!(small.abs() > 1e-3, "skew {small}");
        assert!(skew(2.3, [0.26, 0.1]).abs() > 1e-2);
        assert!(skew(0.5, [-0.1, 0.2]).abs() > 1e-2);
    }

    #[test]
    fn the_decomposed_tilt_is_the_optics_model_tilt() {
        // The decomposition's tilt is the homography's last row, which is what
        // `CameraOptics::model_tilt` (and `physical_tilt_from_model`'s inverse) are defined by:
        // equal whether or not the camera has a skew-free pinhole.
        for (mp, tilt) in [
            (1.0, [0.26, 0.1]),
            (2.3, [0.26, 0.0]),
            (0.5, [0.0, -0.2]),
            (2.3, [0.26, 0.008]),
            (0.5, [-0.1, 0.2]),
        ] {
            let lens = Lens::new(0.025, 4.0).with_pupil_magnification(mp);
            let optics = CameraOptics::new(lens, 5e-6, 0.3, tilt, [640.0, 480.0]).unwrap();
            let (decomposed, _) = decompose(&sensor_homography(&optics)).unwrap();
            let model = optics.model_tilt();
            assert!(
                (decomposed[0] - model[0]).abs() < 1e-14,
                "{decomposed:?} vs {model:?}"
            );
            assert!(
                (decomposed[1] - model[1]).abs() < 1e-14,
                "{decomposed:?} vs {model:?}"
            );
            let back =
                etendue_optics::physical_tilt_from_model(model, optics.pupil_magnification())
                    .unwrap();
            assert!((back[0] - tilt[0]).abs() < 1e-15 && (back[1] - tilt[1]).abs() < 1e-15);
        }
    }
}
