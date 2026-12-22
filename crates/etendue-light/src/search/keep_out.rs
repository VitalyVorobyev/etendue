//! Where a light may not be: in the cameras' way, close to the rig's axis, or in the robot's.

use nalgebra::{Point3, Vector3};

use crate::error::{Error, Result};
use crate::station::Station;

/// The robot's arm: a capsule of this radius about the line between two joints, metres.
const ARM_RADIUS_M: f64 = 0.10;

/// Room kept around the space the target is seen through, metres.
const VIEW_PAD_M: f64 = 0.03;

/// From a camera's pupil to its housing's edge, metres.
const HOUSING_M: f64 = 0.015;

/// How a light breaks the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Broken {
    /// Between the cameras and the target.
    View,
    /// Closer to the rig's axis than allowed.
    Clear,
    /// In the robot's arm.
    Robot,
    /// Outside the enclosure (or the room searched).
    Outside,
}

/// The volumes a light must keep out of, and the box it must stay in.
#[derive(Debug, Clone)]
pub(super) struct KeepOut {
    /// The rig's axis (x, y) and the height of its cameras.
    pub(super) axis: [f64; 2],
    pub(super) level: f64,
    /// Whether the cameras look up at the target.
    pub(super) up: bool,
    /// No light comes closer to the axis than this, metres.
    pub(super) clear_radius_m: f64,
    /// Where the target is seen: least and greatest corner.
    view: [[f64; 3]; 2],
    /// The robots' arms at every capture: the lines between their joints.
    arms: Vec<[Point3<f64>; 2]>,
    /// The box lights are searched in: the enclosure's, or a metre about the rig.
    pub(super) room: [[f64; 3]; 2],
}

impl KeepOut {
    /// Of `station`, whose cameras must stand still and look up or down at the target.
    pub(super) fn new(station: &Station, clear_radius_m: f64) -> Result<Self> {
        let first = &station.captures[0];
        let still = station.captures.iter().all(|c| {
            c.world_se3_cameras
                .iter()
                .zip(&first.world_se3_cameras)
                .all(|(a, b)| (a.translation.vector - b.translation.vector).norm() < 1e-6)
        });
        if !still {
            return Err(Error::Unsupported(
                "lighting is suggested for cameras that stand still, and these move".into(),
            ));
        }
        let eyes: Vec<Vector3<f64>> = first
            .world_se3_cameras
            .iter()
            .map(|p| p.translation.vector)
            .collect();
        let mean = eyes.iter().sum::<Vector3<f64>>() / eyes.len() as f64;
        let to_target = station
            .captures
            .iter()
            .map(|c| (c.world_se3_target.translation.vector - mean).normalize())
            .sum::<Vector3<f64>>()
            / station.captures.len() as f64;
        if to_target.z.abs() < 0.5 {
            return Err(Error::Unsupported(
                "lighting is suggested for cameras that look up or down at the target".into(),
            ));
        }
        let up = to_target.z > 0.0;
        let rig = eyes
            .iter()
            .map(|e| (e - mean).xy().norm())
            .fold(0.0, f64::max)
            + HOUSING_M;
        let mut lo = [mean.x - rig, mean.y - rig, mean.z];
        let mut hi = [mean.x + rig, mean.y + rig, mean.z];
        for corner in station
            .captures
            .iter()
            .flat_map(|c| station.target.plate(&c.world_se3_target))
        {
            for k in 0..3 {
                lo[k] = lo[k].min(corner[k]);
                hi[k] = hi[k].max(corner[k]);
            }
        }
        let mut lo = lo.map(|v| v - VIEW_PAD_M);
        let mut hi = hi.map(|v| v + VIEW_PAD_M);
        // A light in the cameras' plane, outside the rig, blocks no view.
        if up {
            lo[2] = mean.z + 0.01;
        } else {
            hi[2] = mean.z - 0.01;
        }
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
                let (below, above) = if up { (0.15, 0.85) } else { (0.85, 0.15) };
                [
                    [mean.x - 0.5, mean.y - 0.5, mean.z - below],
                    [mean.x + 0.5, mean.y + 0.5, mean.z + above],
                ]
            }
        };
        Ok(Self {
            axis: [mean.x, mean.y],
            level: mean.z,
            up,
            clear_radius_m: clear_radius_m.max(rig),
            view: [lo, hi],
            arms,
            room,
        })
    }

    /// The rule a light's point `p` breaks, if any.
    pub(super) fn broken_by(&self, p: &Point3<f64>) -> Option<Broken> {
        let within = |[lo, hi]: &[[f64; 3]; 2], slack: f64| {
            (0..3).all(|k| p[k] >= lo[k] - slack && p[k] <= hi[k] + slack)
        };
        if !within(&self.room, 1e-9) {
            return Some(Broken::Outside);
        }
        if within(&self.view, 0.0) {
            return Some(Broken::View);
        }
        if libm::hypot(p.x - self.axis[0], p.y - self.axis[1]) < self.clear_radius_m - 1e-9 {
            return Some(Broken::Clear);
        }
        self.arms
            .iter()
            .any(|arm| distance(p, arm) < ARM_RADIUS_M)
            .then_some(Broken::Robot)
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
    fn the_distance_to_an_arm_is_to_its_nearest_point() {
        let arm = [Point3::origin(), Point3::new(0.0, 0.0, 1.0)];
        assert!((distance(&Point3::new(0.3, 0.0, 0.5), &arm) - 0.3).abs() < 1e-12);
        assert!((distance(&Point3::new(0.0, 0.0, 1.2), &arm) - 0.2).abs() < 1e-12);
        let point = [Point3::origin(); 2];
        assert!((distance(&Point3::new(0.0, 0.4, 0.0), &point) - 0.4).abs() < 1e-12);
    }
}
