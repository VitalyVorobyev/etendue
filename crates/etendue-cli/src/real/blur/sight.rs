//! How a run's calibration says its cameras see the board: through the target's cover, if the
//! calibration states one, and with each camera's blur shift, if it estimated them.
//!
//! - The cover (calibration-rs's [`TargetCover`]): a camera sees a pattern point where its
//!   refracted ray leaves the cover's top surface ([`TargetCover::exit_point_in_view`]), so that
//!   is the point projected. The point its defocus is of is the pattern's virtual image through
//!   the slab: on the same line of sight, at the slab's paraxial apparent depth `t/n` below the
//!   top surface, i.e. `t (1 − 1/n)` above the pattern. That is exact at normal incidence and
//!   first-order off it (the slab's image is astigmatic there, its two foci within
//!   `t (1 − cos θ / (n cos θ′))` of each other, a fraction of a millimetre for these covers).
//!   Without it, the fitted focus would carry the cover's longitudinal shift.
//! - The blur shift (calibration-rs's [`BlurShift`]): a feature of measured blur width `σ` is
//!   observed `σ · c` px from its point's projection, `c` per camera. Only where a detection is
//!   compared with a projection ([`Sight::predicted_px`]); the blur itself is not shifted.

use nalgebra::{Isometry3, Point3};
use serde_json::Value;
use vision_calibration_core::{BlurShift, CameraModel, TargetCover};

/// The cover and blur shifts a run's calibration states (none of either for a run without them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sight {
    pub cover: Option<TargetCover>,
    /// Per camera, in the calibration's camera order; empty when it estimated none.
    pub shifts: Vec<BlurShift>,
}

impl Sight {
    /// What calibration-rs's export `export` states: its `target_cover` and `blur_shifts`.
    #[must_use]
    pub fn of_export(export: &Value) -> Self {
        let read = |k: &str| export.get(k).filter(|v| !v.is_null()).cloned();
        Self {
            cover: read("target_cover").and_then(|v| serde_json::from_value(v).ok()),
            shifts: read("blur_shifts")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default(),
        }
    }

    /// The point camera sees for board point `xyz` (calibration-rs's target frame) with the board
    /// at `cam_se3_target`, in the camera's frame: where its ray leaves the cover.
    #[must_use]
    pub fn projected(&self, cam_se3_target: &Isometry3<f64>, xyz: &Point3<f64>) -> Point3<f64> {
        match &self.cover {
            Some(c) => cam_se3_target * c.exit_point_in_view(cam_se3_target, xyz),
            None => cam_se3_target * xyz,
        }
    }

    /// The point whose defocus the camera sees for `xyz`, in its frame: the pattern's virtual
    /// image through the cover (module docs), else the point itself.
    #[must_use]
    pub fn focused(&self, cam_se3_target: &Isometry3<f64>, xyz: &Point3<f64>) -> Point3<f64> {
        let Some(c) = &self.cover else {
            return cam_se3_target * xyz;
        };
        let eye = cam_se3_target.inverse_transform_point(&Point3::origin());
        let exit = c.exit_point_in_view(cam_se3_target, xyz);
        let lift = c.thickness_m() * (1.0 - 1.0 / c.refractive_index());
        let height = (exit.z - xyz.z).signum() * lift + xyz.z;
        let s = (eye.z - height) / (eye.z - exit.z);
        cam_se3_target * (eye + s * (exit - eye))
    }

    /// The pixel the calibration predicts for a detection of `xyz` with blur width `sigma_px` by
    /// camera `camera` through `model`, if it projects.
    #[must_use]
    pub fn predicted_px(
        &self,
        camera: usize,
        model: &CameraModel,
        cam_se3_target: &Isometry3<f64>,
        xyz: &Point3<f64>,
        sigma_px: Option<f64>,
    ) -> Option<[f64; 2]> {
        let px = model.project_point(&self.projected(cam_se3_target, xyz))?;
        let [du, dv] = match (self.shifts.get(camera), sigma_px) {
            (Some(c), Some(s)) => c.shift_px(s),
            _ => [0.0, 0.0],
        };
        Some([px.x + du, px.y + dv])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Translation3, UnitQuaternion, Vector3};

    fn looking_down(height: f64) -> Isometry3<f64> {
        // The camera `height` above the pattern (target +Z toward it), looking down its −Z.
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, height),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
        )
    }

    #[test]
    fn at_normal_incidence_the_focused_point_is_lifted_by_the_slab_shift() {
        let sight = Sight {
            cover: Some(TargetCover::new(0.0015, 1.5).unwrap()),
            shifts: Vec::new(),
        };
        let pose = looking_down(0.2);
        let p = Point3::origin();
        let focused = sight.focused(&pose, &p);
        // 0.2 m away, the image 0.5 mm nearer.
        assert!((focused.z - (0.2 - 0.0005)).abs() < 1e-12, "{focused}");
        let projected = sight.projected(&pose, &p);
        assert!((projected.z - (0.2 - 0.0015)).abs() < 1e-12, "{projected}");
    }

    #[test]
    fn off_axis_the_focused_point_lies_on_the_line_of_sight() {
        let sight = Sight {
            cover: Some(TargetCover::new(0.0015, 1.5).unwrap()),
            shifts: Vec::new(),
        };
        let pose = looking_down(0.2);
        let p = Point3::new(0.05, -0.03, 0.0);
        let [a, b] = [sight.focused(&pose, &p), sight.projected(&pose, &p)];
        let cross = a.coords.normalize().cross(&b.coords.normalize()).norm();
        assert!(cross < 1e-12, "{cross}");
        assert!(a.z > (pose * p).z - 0.0015 && a.z < (pose * p).z, "{a}");
    }

    #[test]
    fn an_export_without_cover_or_shifts_reads_as_none() {
        let s = Sight::of_export(&serde_json::json!({ "target_cover": null }));
        assert_eq!(s, Sight::default());
        let s = Sight::of_export(&serde_json::json!({
            "target_cover": { "thickness_m": 0.0015, "refractive_index": 1.5 },
            "blur_shifts": [{ "u": 0.1, "v": -0.2 }]
        }));
        assert_eq!(s.cover.unwrap().thickness_m(), 0.0015);
        assert_eq!(s.shifts[0].shift_px(2.0), [0.2, -0.4]);
    }
}
