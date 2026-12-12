//! The lens and the geometry a camera's optics are described by: the thick lens with its
//! entrance pupil, its optical points on the axis, the (tilted) sensor plane, and depth-of-field
//! limits.

use nalgebra::{Matrix3, Vector3};

/// How a lens focuses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Focusing {
    /// The whole lens moves along its axis; its focal length does not change.
    #[default]
    Unit,
}

/// An ideal thick lens with its entrance pupil.
///
/// Build one with [`Lens::new`] (a thin lens, its pupils at its principal planes) and the
/// `with_*` methods; the fields are public to read and to change.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub struct Lens {
    /// Effective focal length `f` (m).
    pub focal_length_m: f64,
    /// f-number `N = f / D_E`, with `D_E` the entrance pupil diameter.
    pub f_number: f64,
    /// Signed `g = z_H − z_H′` (m): positive when H lies on the object side of H′.
    #[cfg_attr(feature = "serde", serde(default))]
    pub principal_gap_m: f64,
    /// Signed `e = z_E − z_H` (m): the entrance pupil's position relative to H. The pupil
    /// magnification is `m_p = f / (f − e)`, so `e = f (1 − 1/m_p)`.
    #[cfg_attr(feature = "serde", serde(default))]
    pub entrance_pupil_m: f64,
    /// How the lens focuses.
    #[cfg_attr(feature = "serde", serde(default))]
    pub focusing: Focusing,
}

impl Lens {
    /// A thin lens of focal length `f` (m) at f-number `N`: no principal-plane gap, its pupils
    /// at its principal planes (`m_p = 1`), focusing as a unit.
    #[must_use]
    pub fn new(focal_length_m: f64, f_number: f64) -> Self {
        Self {
            focal_length_m,
            f_number,
            principal_gap_m: 0.0,
            entrance_pupil_m: 0.0,
            focusing: Focusing::Unit,
        }
    }

    /// The lens with principal-plane gap `g = z_H − z_H′` (m).
    #[must_use]
    pub fn with_principal_gap_m(mut self, principal_gap_m: f64) -> Self {
        self.principal_gap_m = principal_gap_m;
        self
    }

    /// The lens with its entrance pupil at `e = z_E − z_H` (m).
    #[must_use]
    pub fn with_entrance_pupil_m(mut self, entrance_pupil_m: f64) -> Self {
        self.entrance_pupil_m = entrance_pupil_m;
        self
    }

    /// The lens with pupil magnification `m_p`: its entrance pupil at `e = f (1 − 1/m_p)`.
    #[must_use]
    pub fn with_pupil_magnification(self, pupil_magnification: f64) -> Self {
        let f = self.focal_length_m;
        self.with_entrance_pupil_m(f * (1.0 - 1.0 / pupil_magnification))
    }

    /// The lens focusing as `focusing` says.
    #[must_use]
    pub fn with_focusing(mut self, focusing: Focusing) -> Self {
        self.focusing = focusing;
        self
    }

    /// The pupil magnification `m_p = f / (f − e)`.
    #[must_use]
    pub fn pupil_magnification(&self) -> f64 {
        self.focal_length_m / (self.focal_length_m - self.entrance_pupil_m)
    }
}

/// The optical points of a camera, as `z` coordinates in its mechanical frame (m). The sensor
/// pivot and image-plane datum S is the origin, `z = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct CardinalPoints {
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

/// The physical sensor plane in the mechanical frame: through the origin S.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SensorPlane {
    /// Unit normal, toward the lens.
    pub normal: Vector3<f64>,
    /// The direction of increasing physical `x` on the sensor (unit).
    pub x_axis: Vector3<f64>,
    /// The direction of increasing physical `y` on the sensor (unit).
    pub y_axis: Vector3<f64>,
}

impl SensorPlane {
    /// The physical sensor for physical tilt `(τx, τy)`, in the rotation calibration-rs's
    /// (OpenCV's) tilted-sensor model uses (`Ry · Rx`), so that a lens with unit pupil
    /// magnification has a model tilt equal to the physical one.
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
#[non_exhaustive]
pub struct DepthOfField {
    /// The nearest point whose blur is within the limit.
    pub near: f64,
    /// The farthest one; `None` when everything beyond `near` is within the limit.
    pub far: Option<f64>,
    /// The focus distance from S at which `far` goes to infinity (the hyperfocal distance).
    pub hyperfocal: f64,
}

/// The sensor's orientation for tilt `(τx, τy)`: rows are its `x` axis, `y` axis and normal.
pub(crate) fn sensor_rotation(tilt_x: f64, tilt_y: f64) -> Matrix3<f64> {
    // `Ry · Rx` with OpenCV's sensor-frame signs. Sines and cosines come from `libm`, so native
    // and wasm builds agree to the bit.
    let (sx, cx) = (libm::sin(tilt_x), libm::cos(tilt_x));
    let (sy, cy) = (libm::sin(tilt_y), libm::cos(tilt_y));
    let rx = Matrix3::new(1.0, 0.0, 0.0, 0.0, cx, sx, 0.0, -sx, cx);
    let ry = Matrix3::new(cy, 0.0, -sy, 0.0, 1.0, 0.0, sy, 0.0, cy);
    ry * rx
}
