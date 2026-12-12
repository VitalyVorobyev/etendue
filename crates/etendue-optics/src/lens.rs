//! The lens and the geometry a camera's optics are described by: the thick lens with its
//! entrance pupil, its optical points on the axis, the (tilted) sensor plane, and depth-of-field
//! limits.

use nalgebra::{Matrix3, Vector3};

/// How a lens focuses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Focusing {
    /// The whole lens moves along its axis; its focal length does not change.
    #[default]
    Unit,
}

/// An ideal thick lens with its entrance pupil.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Lens {
    /// Effective focal length `f` (m).
    pub focal_length_m: f64,
    /// f-number `N = f / D_E`, with `D_E` the entrance pupil diameter.
    pub f_number: f64,
    /// Signed `g = z_H − z_H′` (m): positive when H lies on the object side of H′.
    pub principal_gap_m: f64,
    /// Signed `e = z_E − z_H` (m): the entrance pupil's position relative to H. The pupil
    /// magnification is `m_p = f / (f − e)`, so `e = f (1 − 1/m_p)`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub entrance_pupil_m: f64,
    /// How the lens focuses.
    #[cfg_attr(feature = "serde", serde(default))]
    pub focusing: Focusing,
}

/// The optical points of a camera, as `z` coordinates in its mechanical frame (m).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CardinalPoints {
    /// S, the sensor pivot and image-plane datum: always `0`.
    pub sensor: f64,
    /// H′, the rear principal point.
    pub rear_principal: f64,
    /// H, the front principal point.
    pub front_principal: f64,
    /// E, the entrance pupil.
    pub entrance_pupil: f64,
    /// E′, the exit pupil.
    pub exit_pupil: f64,
    /// F′, the rear focal point.
    pub rear_focal: f64,
    /// F, the front focal point.
    pub front_focal: f64,
}

/// The sensor plane in the mechanical frame: through the origin S.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SensorPlane {
    /// Unit normal, toward the lens.
    pub normal: Vector3<f64>,
    /// The direction of increasing physical `x` on the sensor (unit).
    pub x_axis: Vector3<f64>,
    /// The direction of increasing physical `y` on the sensor (unit).
    pub y_axis: Vector3<f64>,
}

impl SensorPlane {
    /// The physical sensor for tilt `(τx, τy)`, in the rotation calibration-rs's (OpenCV's)
    /// tilted-sensor model uses (`Ry · Rx`), so that a lens with unit pupil magnification has a
    /// model tilt equal to the physical one.
    pub(crate) fn tilted(tilt_x: f64, tilt_y: f64) -> Self {
        let rot = sensor_rotation(tilt_x, tilt_y);
        Self {
            x_axis: rot.row(0).transpose(),
            y_axis: rot.row(1).transpose(),
            normal: rot.row(2).transpose(),
        }
    }
}

/// Depth-of-field limits along the axis, as `z` in the mechanical frame (m).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DepthOfField {
    /// The nearest point whose blur is within the limit.
    pub near: f64,
    /// The farthest one; `None` when everything beyond `near` is within the limit.
    pub far: Option<f64>,
    /// The focus distance from S at which `far` goes to infinity (the hyperfocal distance).
    pub hyperfocal: f64,
}

/// The physical sensor's orientation for tilt `(τx, τy)`: rows are its `x` axis, `y` axis and
/// normal.
fn sensor_rotation(tilt_x: f64, tilt_y: f64) -> Matrix3<f64> {
    // `Ry · Rx` with OpenCV's sensor-frame signs. Sines and cosines come from `libm`, so native
    // and wasm builds agree to the bit.
    let (sx, cx) = (libm::sin(tilt_x), libm::cos(tilt_x));
    let (sy, cy) = (libm::sin(tilt_y), libm::cos(tilt_y));
    let rx = Matrix3::new(1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx);
    let ry = Matrix3::new(cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy);
    ry * rx
}
