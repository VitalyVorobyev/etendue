//! The replay's scene: a real calibration's cameras, rig, hand-eye and target, with the cell's
//! light table and target surface.
//!
//! The robot is known by its recorded poses alone (ADR 0003, amended 2026-12-11): two frames,
//! `base` and `tcp`, with `tcp` posed at every capture from the recorded `base_se3_tcp`
//! ([`super::poses`]). What the calibration found hangs on them:
//! - the rig: on `tcp` at `gripper_se3_rig` (eye-in-hand), or on `base` at `rig_se3_base⁻¹`
//!   (eye-to-hand). A rig of several cameras is a scene rig; a single camera's is a plain frame;
//! - each camera on the rig at `cam_se3_rig⁻¹`, with the calibration's model verbatim and no
//!   optics: the calibrated centre of projection is the entrance pupil (ADR 0008, Gotcha 4), so the
//!   camera frame is the projection frame and no pupil offset is applied anywhere;
//! - the target on `base` (eye-in-hand) or `tcp` (eye-to-hand), at the calibrated target pose
//!   times calibration-rs's target frame in etendue's ([`super::target`]), with the cell's surface
//!   (and cover, on the side facing the cameras);
//! - the light table: at the rig's station (`placement: auto`) or at a pose in `base` or `rig`.
//!
//! The station frame ([`station_se3_rig`]): the cameras' entrance-pupil centroid at the origin,
//! their mean optical axis along +Z (the rotation that takes it there is the shortest); with
//! `auto` the table lies in its `z = 0` emitting along +Z. An eye-to-hand rig's station is the
//! world (the rig looks up through the table's hole at the target the robot holds); an eye-in-hand
//! rig carries its station, so the table is fixed to the rig there and the world is the robot's
//! base, as it is with a fixed placement.

use anyhow::{Result, bail};
use etendue_scene::{
    CameraSpec, FrameRef, FrameSpec, LightShape, LightSpec, RigSpec, SceneSpec, SurfaceSpec,
    TargetSpec,
};
use etendue_synth::dataset::GtHandeye;
use etendue_synth::twin::TwinCamera;
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};

use super::document::{LightTable, Placement, PlacementFrame, TableKind};
use super::target::ReplayTarget;

/// The scene ids a replay gives its frames and entities.
pub const BASE: &str = "base";
pub const TCP: &str = "tcp";
pub const RIG: &str = "rig";
pub const TARGET: &str = "target";
pub const TABLE: &str = "table";

/// The replay's scene and where its robot is.
#[derive(Clone, Debug)]
pub struct ReplayScene {
    pub scene: SceneSpec,
    /// The table is at the rig's station (`placement: auto`).
    pub station: bool,
}

/// The scene of the calibrated `cameras` and `handeye`, the target drawn as `drawn` where
/// `captured` was calibrated (the same board, unless the cell draws another, centred on it), with
/// `surface` and the light `table`. `first` is the first capture's `base_se3_tcp`.
///
/// # Errors
///
/// No hand-eye (a laser stage on a frozen rig calibration), or a camera id the replay uses for
/// itself.
pub fn replay_scene(
    cameras: &[TwinCamera],
    handeye: Option<&GtHandeye>,
    captured: &ReplayTarget,
    drawn: &ReplayTarget,
    surface: &SurfaceSpec,
    table: &LightTable,
    first: &Isometry3<f64>,
) -> Result<ReplayScene> {
    let Some(handeye) = handeye else {
        bail!(
            "the run's calibration has no hand-eye (a laser stage on a frozen rig calibration): \
             a replay poses the cell by its robot poses"
        );
    };
    for c in cameras {
        if [BASE, TCP, RIG, TARGET, TABLE].contains(&c.id.as_str()) {
            bail!(
                "camera `{}`: the replay names its own frames so; rename the camera",
                c.id
            );
        }
    }
    let calib_se3_etendue = captured.etendue_se3_calibration.inverse();
    let (eye_in_hand, rig_parent, parent_se3_rig, target_parent, parent_se3_target) = match handeye
    {
        GtHandeye::EyeInHand {
            gripper_se3_rig,
            base_se3_target,
            ..
        } => (
            true,
            TCP,
            *gripper_se3_rig,
            BASE,
            base_se3_target * calib_se3_etendue,
        ),
        GtHandeye::EyeToHand {
            rig_se3_base,
            gripper_se3_target,
            ..
        } => (
            false,
            BASE,
            rig_se3_base.inverse(),
            TCP,
            gripper_se3_target * calib_se3_etendue,
        ),
    };
    let (world_se3_base, light_parent, light_pose, station) = match &table.placement {
        Placement::Auto(_) if eye_in_hand => (
            Isometry3::identity(),
            FrameRef::from(RIG),
            station_se3_rig(cameras).inverse(),
            true,
        ),
        Placement::Auto(_) => {
            let station_se3_rig = station_se3_rig(cameras);
            (
                station_se3_rig * parent_se3_rig.inverse(),
                FrameRef::world(),
                Isometry3::identity(),
                true,
            )
        }
        Placement::Fixed { frame, pose } => (
            Isometry3::identity(),
            FrameRef::from(match frame {
                PlacementFrame::Base => BASE,
                PlacementFrame::Rig => RIG,
            }),
            *pose,
            false,
        ),
    };

    let mut scene = SceneSpec::new();
    scene.description = Some("etendue real replay: a real calibration's cell".to_owned());
    scene
        .frames
        .push(frame(BASE, FrameRef::world(), world_se3_base));
    scene.frames.push(frame(TCP, FrameRef::from(BASE), *first));
    if cameras.len() == 1 {
        scene
            .frames
            .push(frame(RIG, FrameRef::from(rig_parent), parent_se3_rig));
    } else {
        scene.rigs.push(RigSpec {
            id: RIG.to_owned(),
            parent: FrameRef::from(rig_parent),
            parent_se3_self: parent_se3_rig,
            layout: None,
        });
    }
    for c in cameras {
        scene.cameras.push(CameraSpec {
            film: None,
            id: c.id.clone(),
            parent: FrameRef::from(RIG),
            parent_se3_self: c.cam_se3_rig.inverse(),
            params: c.params.clone(),
            resolution: c.resolution,
            optics: None,
        });
    }
    scene.targets.push(TargetSpec {
        id: TARGET.to_owned(),
        parent: FrameRef::from(target_parent),
        parent_se3_self: parent_se3_target,
        geometry: drawn.geometry.clone(),
        surface: Some(surface.clone()),
        housing: None,
        display: None,
    });
    scene.lights.push(LightSpec {
        film: None,
        id: TABLE.to_owned(),
        parent: light_parent,
        parent_se3_self: light_pose,
        power_w: table.power_w,
        color: [1.0, 1.0, 1.0],
        shape: match &table.kind {
            TableKind::FlatAnnulus => LightShape::Annulus {
                inner_radius_m: table.inner_radius_m,
                outer_radius_m: table.outer_radius_m,
                edge_taper: None,
            },
            TableKind::DirectRing { band_half_width_m } => {
                let r_mid = 0.5 * (table.inner_radius_m + table.outer_radius_m);
                let hw = band_half_width_m.min(0.5 * (table.outer_radius_m - table.inner_radius_m));
                LightShape::Annulus {
                    inner_radius_m: (r_mid - hw).max(0.0),
                    outer_radius_m: r_mid + hw,
                    edge_taper: None,
                }
            }
            TableKind::IndirectAnnular {
                bowl_rise_m,
                side_wall_height_m,
                baffle_height_m,
                reflector_albedo,
                sector_weights,
            } => LightShape::IndirectAnnular {
                inner_radius_m: table.inner_radius_m,
                outer_radius_m: table.outer_radius_m,
                bowl_rise_m: *bowl_rise_m,
                side_wall_height_m: *side_wall_height_m,
                baffle_height_m: *baffle_height_m,
                reflector_albedo: *reflector_albedo,
                sector_weights: sector_weights.clone(),
            },
        },
    });
    Ok(ReplayScene { scene, station })
}

fn frame(id: &str, parent: FrameRef, parent_se3_self: Isometry3<f64>) -> FrameSpec {
    FrameSpec {
        id: id.to_owned(),
        parent,
        parent_se3_self,
    }
}

/// The station frame of a rig (module docs): its cameras' centroid at the origin, their mean
/// optical axis (+Z of each camera) along +Z.
#[must_use]
pub fn station_se3_rig(cameras: &[TwinCamera]) -> Isometry3<f64> {
    let n = cameras.len().max(1) as f64;
    let rig_se3_cams: Vec<Isometry3<f64>> =
        cameras.iter().map(|c| c.cam_se3_rig.inverse()).collect();
    let centroid = rig_se3_cams
        .iter()
        .map(|p| p.translation.vector)
        .sum::<Vector3<f64>>()
        / n;
    let axis = rig_se3_cams
        .iter()
        .map(|p| p.rotation * Vector3::z())
        .sum::<Vector3<f64>>();
    let rotation = UnitQuaternion::rotation_between(&axis, &Vector3::z()).unwrap_or_else(|| {
        // Opposite to +Z (or no mean axis): a half turn about X.
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI)
    });
    Isometry3::from_parts(Translation3::from(-(rotation * centroid)), rotation)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera(id: &str, rig_se3_cam: Isometry3<f64>) -> TwinCamera {
        TwinCamera {
            id: id.to_owned(),
            params: serde_json::from_value(serde_json::json!({
                "projection": {"type": "pinhole"},
                "distortion": {"type": "none"},
                "sensor": {"type": "identity"},
                "intrinsics": {"fx": 1000.0, "fy": 1000.0, "cx": 320.0, "cy": 240.0}
            }))
            .unwrap(),
            resolution: [640, 480],
            cam_se3_rig: rig_se3_cam.inverse(),
            laser_plane: None,
        }
    }

    #[test]
    fn the_station_centres_the_pupils_and_turns_the_mean_axis_up() {
        let tilt = |a: f64, x: f64| {
            Isometry3::from_parts(
                Translation3::new(x, 0.02, 0.0),
                UnitQuaternion::from_axis_angle(&Vector3::y_axis(), a),
            )
        };
        let cams = [camera("a", tilt(0.3, -0.05)), camera("b", tilt(-0.3, 0.05))];
        let s = station_se3_rig(&cams);
        let centre = cams
            .iter()
            .map(|c| (s * c.cam_se3_rig.inverse()).translation.vector)
            .sum::<Vector3<f64>>();
        assert!(centre.norm() < 1e-15);
        let axis: Vector3<f64> = cams
            .iter()
            .map(|c| (s * c.cam_se3_rig.inverse()).rotation * Vector3::z())
            .sum();
        assert!((axis.normalize() - Vector3::z()).norm() < 1e-15);
    }
}
