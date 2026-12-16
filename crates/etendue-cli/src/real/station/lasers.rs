//! A calibrated laser plane as a rig's laser: its pose and the extent of its fan.
//!
//! A calibration gives a laser's plane (here in its camera's frame, `n̂·p + d = 0`) and nothing
//! else: where the emitter sits in that plane, and how wide its fan is, are mechanical facts no
//! stripe on a flat target shows. They are chosen, and the choice changes nothing a ground truth
//! or a calibration reads as long as the fan covers what the camera sees:
//! - **the emitter** is in the plane at the rig height `emitter_height_m` (the pupils' plane by
//!   default), at the point of that line nearest the camera's centre of projection: beside its
//!   camera, at the camera's azimuth;
//! - **the fan's axes** (kernel convention, `etendue-core::laser`: the fan in the laser's `y–z`
//!   plane, `+x` its normal, `+z` its central ray): `+y` along the plane's trace on a surface
//!   across the rig's axis, the way the camera's image +X points; `+z` the in-plane direction
//!   across that trace, away from the rig (towards +Z of the rig);
//! - **the fan's extent**: over the working range, the part of the plane the camera images is
//!   found by sampling the plane's traces; the half-angle and the reach are the largest among
//!   those points, with a margin ([`MARGIN`]).

use anyhow::{Result, bail, ensure};
use etendue_scene::BuiltLaser;
use etendue_synth::laser::GtPlane;
use nalgebra::{Isometry3, Matrix3, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::CameraModel;

/// The margin on the fan's half-angle and reach beyond what the camera images.
pub const MARGIN: f64 = 1.15;
/// Heights sampled across the working range, and the half-length and step of a trace (m).
const HEIGHTS: usize = 9;
const HALF_TRACE_M: f64 = 0.4;
const TRACE_STEP_M: f64 = 5e-4;

/// The beam of every laser of a station's rig: what a plane does not give.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// Wavelength, nanometres.
    pub wavelength_nm: f64,
    /// Beam-waist `1/e²` radius, metres.
    pub beam_waist_m: f64,
    /// Optical power, watts.
    pub power_w: Option<f64>,
    /// The emitters' height in the rig's frame, metres (module docs).
    pub emitter_height_m: f64,
}

/// The camera a laser belongs to, at its projection frame in the rig's.
pub struct Viewer<'a> {
    pub rig_se3_camera: &'a Isometry3<f64>,
    pub model: &'a CameraModel,
    pub resolution: [u32; 2],
}

/// The laser of `plane` (in the rig's frame) for the camera `viewer`, its fan covering what the
/// camera images of the plane between the heights `range_m` (module docs).
///
/// # Errors
///
/// A plane across the rig's axis (it has no trace on a surface across the axis), or one the
/// camera does not image anywhere in the range.
pub fn laser(
    plane: &GtPlane,
    viewer: &Viewer<'_>,
    range_m: [f64; 2],
    beam: &Beam,
) -> Result<BuiltLaser> {
    let mut n = Vector3::from(plane.normal);
    ensure!(n.norm() > 1e-9, "a laser plane without a normal");
    let scale = n.norm();
    n /= scale;
    // n·p = offset.
    let mut offset = -plane.distance / scale;
    let z = Vector3::z();
    let along = z.cross(&n);
    if along.norm() < 1e-6 {
        bail!("a laser plane across the rig's axis draws no line on a surface across it");
    }
    // +y along the trace, the way the camera's image +X points.
    let mut y = along.normalize();
    if y.dot(&(viewer.rig_se3_camera.rotation * Vector3::x())) < 0.0 {
        y = -y;
    }
    // +z in the plane, across the trace, towards the rig's +Z; +x = y × z.
    let mut ray = n.cross(&y);
    if ray.z < 0.0 {
        ray = -ray;
    }
    let x = y.cross(&ray);
    if x.dot(&n) < 0.0 {
        n = -n;
        offset = -offset;
    }
    // The emitter: on the plane's trace at the emitter height, nearest the camera's centre.
    let pupil = viewer.rig_se3_camera.translation.vector;
    let across = Vector3::new(n.x, n.y, 0.0);
    let on_trace = across * ((offset - n.z * beam.emitter_height_m) / across.norm_squared())
        + z * beam.emitter_height_m;
    let emitter = on_trace + y * y.dot(&(pupil - on_trace));
    let rotation = UnitQuaternion::from_rotation_matrix(&Rotation3::from_matrix_unchecked(
        Matrix3::from_columns(&[x, y, ray]),
    ));
    let rig_se3_laser = Isometry3::from_parts(Translation3::from(emitter), rotation);

    // What the camera images of the plane over the range.
    let camera_se3_rig = viewer.rig_se3_camera.inverse();
    let size = viewer.resolution.map(f64::from);
    let (mut half_angle, mut reach) = (0.0_f64, 0.0_f64);
    for k in 0..HEIGHTS {
        let h = range_m[0] + (range_m[1] - range_m[0]) * k as f64 / (HEIGHTS - 1) as f64;
        let origin = across * ((offset - n.z * h) / across.norm_squared()) + z * h;
        let steps = (2.0 * HALF_TRACE_M / TRACE_STEP_M) as i64;
        for i in 0..=steps {
            let p = Point3::from(origin + y * (-HALF_TRACE_M + i as f64 * TRACE_STEP_M));
            let q = camera_se3_rig * p;
            if q.z <= 0.0 {
                continue;
            }
            let Some(px) = viewer.model.project_point_c(&q.coords) else {
                continue;
            };
            if !((0.0..=size[0]).contains(&px.x) && (0.0..=size[1]).contains(&px.y)) {
                continue;
            }
            let l = rig_se3_laser.inverse() * p;
            if l.z <= 0.0 {
                continue;
            }
            half_angle = half_angle.max(l.y.abs().atan2(l.z));
            reach = reach.max(l.y.hypot(l.z));
        }
    }
    ensure!(
        reach > 0.0,
        "the camera images none of its laser's plane between {} and {} m along the rig's axis",
        range_m[0],
        range_m[1]
    );
    Ok(BuiltLaser {
        rig_se3_laser,
        fan_half_angle: (half_angle * MARGIN).min(80f64.to_radians()),
        fan_length: reach * MARGIN,
        wavelength_nm: beam.wavelength_nm,
        beam_waist_m: beam.beam_waist_m,
        // Focused in the middle of the range.
        waist_distance_m: Some(reach / 2.0_f64.sqrt()),
        power_w: beam.power_w,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_synth::laser::plane_in;

    fn model() -> CameraModel {
        let params: vision_calibration_core::CameraParams =
            serde_json::from_value(serde_json::json!({
                "projection": {"type": "pinhole"}, "distortion": {"type": "none"},
                "sensor": {"type": "identity"},
                "intrinsics": {"fx": 1000.0, "fy": 1000.0, "cx": 360.0, "cy": 270.0}
            }))
            .unwrap();
        params.build().unwrap()
    }

    #[test]
    fn the_laser_lies_in_its_plane_beside_its_camera_and_covers_its_view() {
        // A camera at +X looking up and inwards, its image +X against the tangent.
        let tilt = 0.4_f64;
        let cam_z = Vector3::new(-tilt.sin(), 0.0, tilt.cos());
        let cam_x = Vector3::new(0.0, -1.0, 0.0);
        let rotation = UnitQuaternion::from_rotation_matrix(&Rotation3::from_matrix_unchecked(
            Matrix3::from_columns(&[cam_x, cam_z.cross(&cam_x), cam_z]),
        ));
        let rig_se3_camera = Isometry3::from_parts(Translation3::new(0.066, 0.003, 0.0), rotation);
        // A plane 33 mm from the axis at the pupils, leaning 0.15 rad inwards, with either sign.
        let lean = 0.15_f64;
        let n = Vector3::new(lean.cos(), 0.0, lean.sin());
        let model = model();
        let viewer = Viewer {
            rig_se3_camera: &rig_se3_camera,
            model: &model,
            resolution: [720, 540],
        };
        let beam = Beam {
            wavelength_nm: 405.0,
            beam_waist_m: 1e-4,
            power_w: None,
            emitter_height_m: 0.0,
        };
        for sign in [1.0, -1.0] {
            let plane = GtPlane {
                frame: "rig".into(),
                convention: etendue_synth::laser::PlaneConvention::UnitNormalOffsetM,
                normal: [sign * n.x, sign * n.y, sign * n.z],
                distance: -sign * 0.033 * lean.cos(),
            };
            let l = laser(&plane, &viewer, [0.08, 0.19], &beam).unwrap();
            // The same plane, whatever its sign.
            let back = plane_in("rig", &l.rig_se3_laser);
            let same = Vector3::from(back.normal).dot(&Vector3::from(plane.normal));
            assert!((same.abs() - 1.0).abs() < 1e-12);
            assert!((back.distance * same - plane.distance).abs() < 1e-12);
            // The emitter: at the pupils' height, 33 mm out, at the camera's tangential offset.
            let e = l.rig_se3_laser.translation.vector;
            assert!((e - Vector3::new(0.033, 0.003, 0.0)).norm() < 1e-12, "{e}");
            // +y along the camera's image +X, the central ray upwards, a right-handed frame.
            let r = l.rig_se3_laser.rotation;
            assert!(((r * Vector3::y()) - cam_x).norm() < 1e-12);
            assert!((r * Vector3::z()).z > 0.9);
            assert!((r.to_rotation_matrix().matrix().determinant() - 1.0).abs() < 1e-12);
            // The fan reaches the far end of the range and no further than a margin beyond it.
            assert!(
                l.fan_length > 0.19 && l.fan_length < 0.19 * 1.5,
                "{}",
                l.fan_length
            );
            assert!(
                l.fan_half_angle > 0.2 && l.fan_half_angle < 0.6,
                "{}",
                l.fan_half_angle
            );
        }
        // Out of the camera's view: an error, not a zero fan.
        let away = GtPlane {
            frame: "rig".into(),
            convention: etendue_synth::laser::PlaneConvention::UnitNormalOffsetM,
            normal: [1.0, 0.0, 0.0],
            distance: 0.5,
        };
        assert!(laser(&away, &viewer, [0.08, 0.19], &beam).is_err());
        let flat = GtPlane {
            normal: [0.0, 0.0, 1.0],
            ..away
        };
        assert!(laser(&flat, &viewer, [0.08, 0.19], &beam).is_err());
    }
}
