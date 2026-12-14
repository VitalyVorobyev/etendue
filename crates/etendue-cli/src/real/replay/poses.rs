//! The replay's captures: the robot poses the real calibration took, as a baked scenario of
//! stop-and-shoot captures (ADR 0003, amended 2026-12-11), and what they put where.
//!
//! The scene's `tcp` frame is posed at each recorded `base_se3_tcp` and the frame tree resolved;
//! nothing else moves, and there is no robot model. Capture `k` (`0000`, `0001`, …) is the
//! calibration's view `k`.

use anyhow::{Result, anyhow, ensure};
use etendue_scene::baked::BakedSample;
use etendue_scene::{BakedScenario, CaptureEvent, FrameGraph, SceneSpec};
use nalgebra::{Isometry3, Point3};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::cell::{TABLE, TARGET, TCP};

/// The capture id of view `k`.
#[must_use]
pub fn capture_id(k: usize) -> String {
    format!("{k:04}")
}

/// The baked scenario of `scene` with its `tcp` frame at each of `base_se3_tcp`, one capture a
/// second.
///
/// # Errors
///
/// No poses, a scene without a `tcp` frame, or a frame tree that does not resolve.
pub fn bake(scene: &SceneSpec, base_se3_tcp: &[Isometry3<f64>]) -> Result<BakedScenario> {
    ensure!(!base_se3_tcp.is_empty(), "the run took no view");
    let graph = FrameGraph::build(scene, &[]).map_err(|e| anyhow!("replay scene: {e}"))?;
    let frames: Vec<String> = graph.names().map(str::to_owned).collect();
    let mut posed = scene.clone();
    let tcp = posed
        .frames
        .iter()
        .position(|f| f.id == TCP)
        .ok_or_else(|| anyhow!("the replay scene has no `{TCP}` frame"))?;
    let samples = base_se3_tcp
        .iter()
        .enumerate()
        .map(|(k, pose)| {
            posed.frames[tcp].parent_se3_self = *pose;
            let graph = FrameGraph::build(&posed, &[]).map_err(|e| anyhow!("replay scene: {e}"))?;
            Ok(BakedSample {
                t: k as f64,
                world_se3_frame: graph.resolve(|_, _| unreachable!("the replay has no robot")),
                joint_positions: Vec::new(),
                joint_velocities: None,
                joint_accelerations: None,
                capture: Some(CaptureEvent { id: capture_id(k) }),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let baked = BakedScenario {
        version: 1,
        dt: 1.0,
        frames,
        robots: Vec::new(),
        samples,
    };
    baked
        .validate()
        .map_err(|e| anyhow!("replay scenario: {e}"))?;
    Ok(baked)
}

/// `frame`'s world pose at sample `k`.
///
/// # Errors
///
/// A frame not in `baked`.
pub fn pose_at(baked: &BakedScenario, frame: &str, k: usize) -> Result<Isometry3<f64>> {
    let i = baked
        .frames
        .iter()
        .position(|f| f == frame)
        .ok_or_else(|| anyhow!("frame `{frame}` is not in the replay scenario"))?;
    Ok(baked.samples[k].world_se3_frame[i])
}

/// The median depth of the target's centre in front of the cameras (along each camera's axis,
/// from its centre of projection), over every view and camera that has it in front.
///
/// # Errors
///
/// A frame not in `baked`, or no view with the target in front of a camera.
pub fn median_target_depth(baked: &BakedScenario, cameras: &[String]) -> Result<f64> {
    let mut depths = Vec::new();
    for k in 0..baked.samples.len() {
        let target = pose_at(baked, TARGET, k)?;
        for c in cameras {
            let z = (pose_at(baked, c, k)?.inverse() * target * Point3::origin()).z;
            if z > 0.0 {
                depths.push(z);
            }
        }
    }
    ensure!(
        !depths.is_empty(),
        "the target is behind every camera in every view"
    );
    depths.sort_by(f64::total_cmp);
    let m = depths.len() / 2;
    Ok(if depths.len() % 2 == 0 {
        0.5 * (depths[m - 1] + depths[m])
    } else {
        depths[m]
    })
}

/// Where a `placement: auto` table is against the cell (in its station frame).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StationGeometry {
    /// The target centre's height above the table over the views, metres: min, median, max.
    pub target_height_m: [f64; 3],
    /// The lowest point of the target's extent over the views, metres (≤ 0: it meets the table's
    /// plane).
    pub target_lowest_m: f64,
    /// Views whose target reaches the table's plane.
    pub views_through_table: usize,
    /// The largest angle between the target's normal and the table's (−Z), degrees, over the
    /// views: how far the target turns from facing straight down at the rig.
    pub target_max_tilt_deg: f64,
    /// Per camera: its axis's angle from the table's normal (+Z), degrees, and its pupil's
    /// distance from the table's axis, metres.
    pub cameras: Vec<StationCamera>,
    /// Every camera looks up (axis within 90° of +Z) from inside the table's hole.
    pub looks_through_hole: bool,
}

/// One camera in the station frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StationCamera {
    pub camera: String,
    pub axis_from_vertical_deg: f64,
    pub radius_m: f64,
}

/// The station geometry of `baked` (a `placement: auto` replay), in the table's frame at each
/// view: the target with extent `extent_m` (`[x, y]`, centred), the cameras, the table's inner
/// radius.
///
/// # Errors
///
/// A frame not in `baked`.
pub fn station_geometry(
    baked: &BakedScenario,
    cameras: &[String],
    extent_m: [f64; 2],
    inner_radius_m: f64,
) -> Result<StationGeometry> {
    let [hx, hy] = extent_m.map(|e| 0.5 * e);
    let corners = [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]];
    let (mut heights, mut lowest, mut through, mut tilt) = (Vec::new(), f64::INFINITY, 0, 0.0f64);
    for k in 0..baked.samples.len() {
        let target = pose_at(baked, TABLE, k)?.inverse() * pose_at(baked, TARGET, k)?;
        heights.push(target.translation.vector.z);
        let low = corners
            .iter()
            .map(|[x, y]| (target * Point3::new(*x, *y, 0.0)).z)
            .fold(f64::INFINITY, f64::min);
        lowest = lowest.min(low);
        through += usize::from(low <= 0.0);
        let normal = target.rotation * nalgebra::Vector3::z();
        tilt = tilt.max((-normal.z).clamp(-1.0, 1.0).acos().to_degrees());
    }
    heights.sort_by(f64::total_cmp);
    let cams = cameras
        .iter()
        .map(|c| {
            let p = pose_at(baked, TABLE, 0)?.inverse() * pose_at(baked, c, 0)?;
            let axis = p.rotation * nalgebra::Vector3::z();
            Ok(StationCamera {
                camera: c.clone(),
                axis_from_vertical_deg: axis.z.clamp(-1.0, 1.0).acos().to_degrees(),
                radius_m: p.translation.vector.xy().norm(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let looks_through_hole = cams
        .iter()
        .all(|c| c.axis_from_vertical_deg < 90.0 && c.radius_m < inner_radius_m);
    Ok(StationGeometry {
        target_height_m: [
            heights[0],
            heights[heights.len() / 2],
            heights[heights.len() - 1],
        ],
        target_lowest_m: lowest,
        views_through_table: through,
        target_max_tilt_deg: tilt,
        cameras: cams,
        looks_through_hole,
    })
}
