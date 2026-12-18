//! An enclosure: a rectangular cell with matte walls around the scene (P28).
//!
//! Its frame has the origin at the **centre of the floor's inner surface**, `z` up, so an
//! enclosure placed at the world's origin stands on the world's floor: the interior is
//! `|x| ≤ size_m[0]/2`, `|y| ≤ size_m[1]/2`, `0 ≤ z ≤ size_m[2]`. The six faces are named by the
//! axis they are square to: `x_min`, `x_max`, `y_min`, `y_max`, `floor` (`z = 0`) and `ceiling`
//! (`z = size_m[2]`). Each is a Lambertian surface of the enclosure's `reflectance` unless
//! `faces` says otherwise: another reflectance, or `open` (no surface there at all).
//!
//! An enclosure emits nothing: the cell's light is the scene's lights (LED strips are `area`
//! lights placed inside it).

use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};

use crate::frame::FrameRef;
use crate::validate::Issues;

/// The names of an enclosure's faces, in the order of [`EnclosureSpec::face_reflectances`].
pub const ENCLOSURE_FACES: [&str; 6] = ["x_min", "x_max", "y_min", "y_max", "floor", "ceiling"];

/// A rectangular cell with matte inner surfaces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnclosureSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame.
    pub parent: FrameRef,
    /// Pose of the enclosure in its parent (maps enclosure → parent). Its origin is the centre
    /// of the floor's inner surface, its +Z points to the ceiling.
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// Interior extent `[x, y, z]` in metres.
    pub size_m: [f64; 3],
    /// Diffuse (Lambertian) reflectance of every inner surface at the working wavelength, in
    /// `[0, 1)` (white paint: about 0.56 at 405 nm and 0.9 at 525 nm; PTFE or BaSO₄: 0.95 and
    /// more).
    pub reflectance: f64,
    /// Faces that differ: another reflectance, or open.
    #[serde(default, skip_serializing_if = "EnclosureFaces::is_default")]
    pub faces: EnclosureFaces,
}

/// What is said of single faces of an enclosure; an absent face is a matte wall of the
/// enclosure's reflectance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct EnclosureFaces {
    /// The wall at `x = −size_m[0]/2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_min: Option<EnclosureFace>,
    /// The wall at `x = +size_m[0]/2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_max: Option<EnclosureFace>,
    /// The wall at `y = −size_m[1]/2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_min: Option<EnclosureFace>,
    /// The wall at `y = +size_m[1]/2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_max: Option<EnclosureFace>,
    /// The floor, `z = 0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<EnclosureFace>,
    /// The ceiling, `z = size_m[2]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<EnclosureFace>,
}

impl EnclosureFaces {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The six, in [`ENCLOSURE_FACES`]' order.
    #[must_use]
    pub const fn in_order(&self) -> [Option<EnclosureFace>; 6] {
        [
            self.x_min,
            self.x_max,
            self.y_min,
            self.y_max,
            self.floor,
            self.ceiling,
        ]
    }
}

/// One face of an enclosure, tagged on `type`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EnclosureFace {
    /// No surface: the face is absent, and light leaves through it.
    Open,
    /// A matte surface of its own reflectance.
    Matte {
        /// Diffuse reflectance, in `[0, 1)`.
        reflectance: f64,
    },
}

impl EnclosureSpec {
    /// The reflectance of each face in [`ENCLOSURE_FACES`]' order; `None` for an open face.
    #[must_use]
    pub fn face_reflectances(&self) -> [Option<f64>; 6] {
        self.faces.in_order().map(|face| match face {
            None => Some(self.reflectance),
            Some(EnclosureFace::Matte { reflectance }) => Some(reflectance),
            Some(EnclosureFace::Open) => None,
        })
    }

    /// The largest reflectance of its faces (0 when all are open).
    #[must_use]
    pub fn max_reflectance(&self) -> f64 {
        self.face_reflectances()
            .into_iter()
            .flatten()
            .fold(0.0, f64::max)
    }

    /// Report what is wrong with the size and the reflectances, under `path`.
    pub(crate) fn check(&self, issues: &mut Issues, path: &str) {
        for (k, s) in self.size_m.iter().enumerate() {
            issues.check_positive(&format!("{path}.size_m[{k}]"), *s);
        }
        issues.check_reflectance(&format!("{path}.reflectance"), self.reflectance);
        for (name, face) in ENCLOSURE_FACES.iter().zip(self.faces.in_order()) {
            if let Some(EnclosureFace::Matte { reflectance }) = face {
                issues.check_reflectance(&format!("{path}.faces.{name}.reflectance"), reflectance);
            }
        }
    }
}
