//! Where a light may not be: in the cameras' way, close to the rig's axis, or in the robot's.

use nalgebra::{Isometry3, Point3, Quaternion, Translation3, UnitQuaternion, Vector3};

use crate::error::{Error, Result};
use crate::station::Station;

/// The robot's arm: a capsule of this radius about the line between two joints, metres.
const ARM_RADIUS_M: f64 = 0.10;

/// Room kept around the space the target is seen through, metres.
const VIEW_PAD_M: f64 = 0.03;

/// From a camera's pupil to its housing's edge, metres.
const HOUSING_M: f64 = 0.015;

/// The volumes a light must keep out of, and the box it must stay in.
#[derive(Debug, Clone)]
pub(super) struct KeepOut {
    /// The rig: its cameras' mean pupil, +Z along their mean line of sight.
    pub(super) world_se3_rig: Isometry3<f64>,
    /// No light comes closer to the rig's axis than this, metres.
    pub(super) clear_radius_m: f64,
    /// Where the target is seen, in the rig's frame: least and greatest corner.
    view: [[f64; 3]; 2],
    /// The robots' arms at every capture: the lines between their joints.
    arms: Vec<[Point3<f64>; 2]>,
    /// The box lights are searched in, in the world: the enclosure's, or a metre about the rig.
    pub(super) room: [[f64; 3]; 2],
}

/// The rotation that turns +Z to `axis`, exactly upright or upside down when it is nearly so.
fn facing(axis: &Vector3<f64>) -> UnitQuaternion<f64> {
    if axis.z > 0.9999 {
        UnitQuaternion::identity()
    } else if axis.z < -0.9999 {
        UnitQuaternion::from_quaternion(Quaternion::new(0.0, 1.0, 0.0, 0.0))
    } else {
        UnitQuaternion::rotation_between(&Vector3::z(), axis)
            .unwrap_or_else(UnitQuaternion::identity)
    }
}

impl KeepOut {
    /// Of `station`, whose cameras must stand still and look the same way.
    pub(super) fn new(station: &Station, clear_radius_m: f64) -> Result<Self> {
        let cameras = &station.captures[0].world_se3_cameras;
        let still = station.captures.iter().all(|c| {
            c.world_se3_cameras
                .iter()
                .zip(cameras)
                .all(|(a, b)| (a.translation.vector - b.translation.vector).norm() < 1e-6)
        });
        if !still {
            return Err(Error::Unsupported(
                "lighting is suggested for cameras that stand still, and these move".into(),
            ));
        }
        let n = cameras.len() as f64;
        let mean = cameras
            .iter()
            .map(|p| p.translation.vector)
            .sum::<Vector3<f64>>()
            / n;
        let axis = cameras
            .iter()
            .map(|p| p.rotation * Vector3::z())
            .sum::<Vector3<f64>>()
            / n;
        if axis.norm() < 0.5 {
            return Err(Error::Unsupported(
                "lighting is suggested for cameras that look about the same way".into(),
            ));
        }
        let world_se3_rig =
            Isometry3::from_parts(Translation3::from(mean), facing(&axis.normalize()));
        let in_rig = |p: &Point3<f64>| world_se3_rig.inverse_transform_point(p);
        let rig = cameras
            .iter()
            .map(|p| in_rig(&p.translation.vector.into()).coords.xy().norm())
            .fold(0.0, f64::max)
            + HOUSING_M;
        let mut lo = [-rig, -rig, 0.0];
        let mut hi = [rig, rig, 0.0];
        for corner in station
            .captures
            .iter()
            .flat_map(|c| station.target.plate(&c.world_se3_target))
        {
            let corner = in_rig(&corner);
            for k in 0..3 {
                lo[k] = lo[k].min(corner[k]);
                hi[k] = hi[k].max(corner[k]);
            }
        }
        let mut lo = lo.map(|v| v - VIEW_PAD_M);
        let hi = hi.map(|v| v + VIEW_PAD_M);
        // A light in the cameras' plane, outside the rig, blocks no view.
        lo[2] = 0.01;
        let arms = station
            .captures
            .iter()
            .flat_map(|c| c.links.iter())
            .flat_map(|joints| joints.windows(2).map(|w| [w[0], w[1]]))
            .collect();
        let room = match &station.cell().enclosure {
            Some(e) => {
                let at = e.world_se3_box.translation.vector;
                if (e.world_se3_box.rotation * Vector3::z()).z < 0.999
                    || (e.world_se3_box.rotation * Vector3::x()).x < 0.999
                {
                    return Err(Error::Unsupported(
                        "lighting is suggested for an enclosure along the world's axes".into(),
                    ));
                }
                let [w, d, h] = e.cavity.size_m;
                [
                    [at.x - 0.5 * w, at.y - 0.5 * d, at.z],
                    [at.x + 0.5 * w, at.y + 0.5 * d, at.z + h],
                ]
            }
            None => {
                let centre = world_se3_rig * Point3::new(0.0, 0.0, 0.35);
                [
                    centre.coords.map(|v| v - 0.5).into(),
                    centre.coords.map(|v| v + 0.5).into(),
                ]
            }
        };
        Ok(Self {
            world_se3_rig,
            clear_radius_m: clear_radius_m.max(rig),
            view: [lo, hi],
            arms,
            room,
        })
    }

    /// Whether a light's point `p` breaks a rule: outside the room, between the cameras and the
    /// target, too close to the axis, or in a robot's arm.
    pub(super) fn forbids(&self, p: &Point3<f64>) -> bool {
        let within = |p: &Point3<f64>, [lo, hi]: &[[f64; 3]; 2], slack: f64| {
            (0..3).all(|k| p[k] >= lo[k] - slack && p[k] <= hi[k] + slack)
        };
        let q = self.world_se3_rig.inverse_transform_point(p);
        !within(p, &self.room, 1e-9)
            || within(&q, &self.view, 0.0)
            || libm::hypot(q.x, q.y) < self.clear_radius_m - 1e-9
            || self.arms.iter().any(|arm| distance(p, arm) < ARM_RADIUS_M)
    }
}

/// The distance from `p` to the segment `ab`.
fn distance(p: &Point3<f64>, [a, b]: &[Point3<f64>; 2]) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(&ab) / ab.norm_squared().max(1e-12)).clamp(0.0, 1.0);
    (p - (a + ab * t)).norm()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rig_faces_where_its_cameras_look() {
        for axis in [
            Vector3::z(),
            -Vector3::z(),
            Vector3::y(),
            Vector3::new(0.6, 0.0, 0.8),
        ] {
            assert!((facing(&axis) * Vector3::z() - axis).norm() < 1e-12);
        }
    }

    #[test]
    fn the_distance_to_an_arm_is_to_its_nearest_point() {
        let arm = [Point3::origin(), Point3::new(0.0, 0.0, 1.0)];
        assert!((distance(&Point3::new(0.3, 0.0, 0.5), &arm) - 0.3).abs() < 1e-12);
        assert!((distance(&Point3::new(0.0, 0.0, 1.2), &arm) - 0.2).abs() < 1e-12);
        let point = [Point3::origin(); 2];
        assert!((distance(&Point3::new(0.0, 0.4, 0.0), &point) - 0.4).abs() < 1e-12);
    }
}
