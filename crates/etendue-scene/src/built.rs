//! A rig as built: its cameras and lasers one by one, as a calibration of the device found them.
//!
//! A [`RigLayout`](crate::RigLayout) describes a rig of identical units; a real rig is close to
//! one but not it: every camera has its own intrinsics, and no unit sits exactly where the design
//! puts it. A [`BuiltRig`] holds the units themselves, each posed in the rig's frame. A rig design
//! that has one ([`RigDesign::as_built`](crate::RigDesign)) expands to these units; its layout
//! stays as the nominal design they were built to.
//!
//! The units are numbered as a layout's: camera `i` is `<rig>_cam<i>`, and laser `i` (when the
//! rig has lasers, one per camera) is `<rig>_laser<i>`, linked to camera `i`. A laser is posed in
//! the rig's frame, not its camera's: a calibration gives its plane, and where the emitter sits
//! in that plane is a mechanical fact the calibration does not see.

use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraParams;

use crate::frame::FrameRef;
use crate::optics::OpticsSpec;
use crate::validate::Issues;
use crate::{CameraSpec, LaserSpec};

/// One camera of a rig as built.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BuiltCamera {
    /// The camera's frame in the rig's: its mechanical frame when it has `optics`, else its
    /// projection frame.
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub rig_se3_camera: Isometry3<f64>,
    /// Projection, distortion, sensor and intrinsics.
    pub params: CameraParams,
    /// Image size in pixels, `[width, height]`.
    pub resolution: [u32; 2],
    /// Its physical optics, if it has them; `params` must hold what they derive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optics: Option<OpticsSpec>,
}

/// One line laser of a rig as built.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BuiltLaser {
    /// The laser's frame in the rig's (its fan in the laser's `y–z` plane, opening about `+z`).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub rig_se3_laser: Isometry3<f64>,
    /// Fan half-angle, radians, in `(0, π/2)`.
    pub fan_half_angle: f64,
    /// Fan radius, metres.
    pub fan_length: f64,
    /// Wavelength, nanometres.
    pub wavelength_nm: f64,
    /// Beam-waist `1/e²` radius, metres.
    pub beam_waist_m: f64,
    /// Distance from the laser origin to the waist along each ray, metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waist_distance_m: Option<f64>,
    /// Optical power, watts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
}

/// The units of a rig as built (module docs).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct BuiltRig {
    /// The cameras, in the layout's order.
    pub cameras: Vec<BuiltCamera>,
    /// The lasers: none, or one per camera in the cameras' order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lasers: Vec<BuiltLaser>,
}

impl BuiltRig {
    /// Structural checks, reported under `path`; `count` is the layout's camera count.
    pub(crate) fn check(&self, issues: &mut Issues, path: &str, count: u32) {
        if self.cameras.len() != count as usize {
            issues.push(
                format!("{path}.cameras"),
                format!(
                    "{} cameras as built for a layout of {count}",
                    self.cameras.len()
                ),
            );
        }
        if !(self.lasers.is_empty() || self.lasers.len() == self.cameras.len()) {
            issues.push(
                format!("{path}.lasers"),
                "must be empty or hold one laser per camera",
            );
        }
        for (i, c) in self.cameras.iter().enumerate() {
            let at = format!("{path}.cameras[{i}]");
            issues.check_pose(&format!("{at}.rig_se3_camera"), &c.rig_se3_camera);
            issues.check_camera_model(&format!("{at}.params"), &c.params);
            if c.resolution[0] == 0 || c.resolution[1] == 0 {
                issues.push(format!("{at}.resolution"), "must be non-zero");
            }
            if let Some(optics) = &c.optics {
                optics.check(issues, &format!("{at}.optics"));
            }
        }
        for (i, l) in self.lasers.iter().enumerate() {
            let at = format!("{path}.lasers[{i}]");
            issues.check_pose(&format!("{at}.rig_se3_laser"), &l.rig_se3_laser);
            if !(l.fan_half_angle > 0.0 && l.fan_half_angle < std::f64::consts::FRAC_PI_2) {
                issues.push(format!("{at}.fan_half_angle"), "must be in (0, π/2)");
            }
            issues.check_positive(&format!("{at}.fan_length"), l.fan_length);
            issues.check_positive(&format!("{at}.wavelength_nm"), l.wavelength_nm);
            issues.check_positive(&format!("{at}.beam_waist_m"), l.beam_waist_m);
        }
    }

    /// The cameras (`<rig>_cam<i>`) and lasers (`<rig>_laser<i>`, each linked to its camera),
    /// attached to `rig`.
    #[must_use]
    pub fn expand(&self, rig: &str) -> (Vec<CameraSpec>, Vec<LaserSpec>) {
        let cameras = self
            .cameras
            .iter()
            .enumerate()
            .map(|(i, c)| CameraSpec {
                film: None,
                id: format!("{rig}_cam{i}"),
                parent: FrameRef::from(rig),
                parent_se3_self: c.rig_se3_camera,
                params: c.params.clone(),
                resolution: c.resolution,
                optics: c.optics.clone(),
            })
            .collect();
        let lasers = self
            .lasers
            .iter()
            .enumerate()
            .map(|(i, l)| LaserSpec {
                id: format!("{rig}_laser{i}"),
                parent: FrameRef::from(rig),
                parent_se3_self: l.rig_se3_laser,
                fan_half_angle: l.fan_half_angle,
                fan_length: l.fan_length,
                wavelength_nm: l.wavelength_nm,
                beam_waist_m: l.beam_waist_m,
                waist_distance_m: l.waist_distance_m,
                power_w: l.power_w,
                camera: Some(format!("{rig}_cam{i}")),
            })
            .collect();
        (cameras, lasers)
    }
}

#[cfg(test)]
mod tests {
    use crate::{LIBRARY_VERSION, LibraryItem};

    fn item(cameras: usize, lasers: usize) -> serde_json::Value {
        let camera = |x: f64| {
            serde_json::json!({
                "rig_se3_camera": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [x, 0.0, 0.0]},
                "params": {
                    "projection": {"type": "pinhole"}, "distortion": {"type": "none"},
                    "sensor": {"type": "identity"},
                    "intrinsics": {"fx": 1000.0 + x, "fy": 1000.0, "cx": 320.0, "cy": 240.0}
                },
                "resolution": [640, 480]
            })
        };
        let laser = |x: f64| {
            serde_json::json!({
                "rig_se3_laser": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [x, 0.01, 0.0]},
                "fan_half_angle": 0.3, "fan_length": 0.4, "wavelength_nm": 405.0,
                "beam_waist_m": 1e-4
            })
        };
        serde_json::json!({
            "version": LIBRARY_VERSION, "id": "pair", "name": "pair",
            "rig": {
                "layout": {
                    "count": 2, "radius_m": 0.05, "working_distance_m": 0.3,
                    "camera": camera(0.0).as_object().map(|c| {
                        let mut c = c.clone();
                        c.remove("rig_se3_camera");
                        c
                    })
                },
                "as_built": {
                    "cameras": (0..cameras).map(|i| camera(0.05 * i as f64)).collect::<Vec<_>>(),
                    "lasers": (0..lasers).map(|i| laser(0.05 * i as f64)).collect::<Vec<_>>()
                }
            }
        })
    }

    #[test]
    fn a_rig_expands_to_its_units_as_built() {
        let item: LibraryItem = serde_json::from_value(item(2, 2)).unwrap();
        item.validate().unwrap();
        let rig = item.rig.unwrap();
        let (cameras, lasers) = rig.expand("head");
        assert_eq!(
            cameras.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["head_cam0", "head_cam1"]
        );
        // Its own intrinsics and place, not the layout's.
        assert_eq!(cameras[1].params.intrinsics.fx, 1000.05);
        assert_eq!(cameras[1].parent_se3_self.translation.vector.x, 0.05);
        assert_eq!(cameras[1].parent.as_str(), "head");
        assert_eq!(lasers[1].id, "head_laser1");
        assert_eq!(lasers[1].camera.as_deref(), Some("head_cam1"));
        assert_eq!(lasers[1].parent.as_str(), "head");
        // Without units, the layout's.
        let mut nominal = rig.clone();
        nominal.as_built = None;
        let (cameras, lasers) = nominal.expand("head");
        assert_eq!(cameras[1].params.intrinsics.fx, 1000.0);
        assert!(lasers.is_empty());
        // The round trip keeps the units.
        let text = serde_json::to_string(&rig).unwrap();
        let back: crate::RigDesign = serde_json::from_str(&text).unwrap();
        assert_eq!(back.as_built.unwrap().lasers, rig.as_built.unwrap().lasers);
    }

    #[test]
    fn the_units_must_match_the_layout() {
        for (cameras, lasers, at) in [
            (3, 0, "rig.as_built.cameras"),
            (2, 1, "rig.as_built.lasers"),
        ] {
            let item: LibraryItem = serde_json::from_value(item(cameras, lasers)).unwrap();
            let e = item.validate().unwrap_err();
            assert!(e.issues.iter().any(|i| i.path == at), "{e}");
        }
        let mut bad = item(2, 2);
        bad["rig"]["as_built"]["lasers"][0]["fan_half_angle"] = 2.0.into();
        let item: LibraryItem = serde_json::from_value(bad).unwrap();
        assert!(item.validate().is_err());
    }
}
