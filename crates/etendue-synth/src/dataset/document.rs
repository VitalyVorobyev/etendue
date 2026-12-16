//! The `gt.json` document: the ground truth of a synthetic dataset.

use etendue_scene::{LaserScatter, TargetGeometry};
use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};
use vision_calibration_core::{CameraParams, TargetCover};
use vision_calibration_dataset::{DatasetSpec, ProblemKind};

use crate::PixelCentre;
use crate::gt::{BoardPoint, GtPoint};
use crate::laser::GtPlane;

/// The `gt.json` format version. Version 2 adds the laser fields; version 3
/// the target's geometry and 3-D points, laser images and stripe widths; version 4 self-occlusion
/// (P22a): the `blocked` reason and [`GroundTruth::occluders`]; version 5 the target's cover
/// ([`GtTarget::cover`], P24c); version 6 where a laser line scatters on a covered target
/// ([`GtTarget::laser_scatter`]: a version 5 document's line is on the cover's top face) and
/// each laser's apex ([`GtLaser::camera_apexes`]).
pub const GT_VERSION: u32 = 6;

/// Everything a synthetic dataset needs besides the renders.
#[derive(Clone, Debug)]
pub struct Bundle {
    /// `dataset.json`, when calibration-rs takes the target (a chessboard,
    /// a ChArUco board in OpenCV's layout, a ring grid, a `board`
    /// puzzleboard); `None` for a target it does not calibrate from yet (a
    /// marker board, a printed PuzzleBoard, the PuzzlePole), whose ground
    /// truth is still written.
    pub dataset: Option<DatasetSpec>,
    /// `robot_poses.json` (hand-eye topologies only).
    pub robot_poses: Option<serde_json::Value>,
    /// `gt.json`.
    pub gt: GroundTruth,
}

/// The ground truth of a synthetic dataset (`gt.json`, etendue-owned).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundTruth {
    /// Format version, [`GT_VERSION`].
    pub version: u32,
    /// The calibration problem the dataset poses.
    pub topology: ProblemKind,
    /// The pixel-centre convention pixels are given in.
    pub pixel_centre: PixelCentre,
    /// The frames of the meshes points were tested against for occlusion
    /// ([`crate::occlusion`]); empty when occlusion was off or the scene has no mesh.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub occluders: Vec<String>,
    /// True camera models, in dataset camera order.
    pub cameras: Vec<GtCamera>,
    /// The rig the cameras are mounted on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rig: Option<String>,
    /// True hand-eye, for hand-eye topologies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handeye: Option<GtHandeye>,
    /// The target and its feature points.
    pub target: GtTarget,
    /// True laser planes, for laser topologies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lasers: Vec<GtLaser>,
    /// One entry per capture, in time order (= dataset image order).
    pub captures: Vec<GtCapture>,
}

/// A laser's true plane.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtLaser {
    /// Laser id in the scene.
    pub id: String,
    /// The camera that images it, with one laser per camera; absent when
    /// every camera images it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// The plane in etendue's rig frame (the scene's rig entity). That is
    /// **not** calibration-rs's rig frame, which is the first camera's: compare
    /// a solved rig-frame plane with `camera_planes[0]` instead.
    pub rig_plane: GtPlane,
    /// The plane in each camera's frame, in dataset camera order.
    pub camera_planes: Vec<GtPlane>,
    /// The fan's apex (the point its rays spread from) in each camera's frame, metres, in
    /// dataset camera order: what a line that scatters under a cover needs besides the plane
    /// ([`crate::laser_cover`]). Empty where it is not known (a document before version 6, a
    /// real calibration's twin).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub camera_apexes: Vec<[f64; 3]>,
}

/// A laser's stripe on the target at one capture.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtStripe {
    /// Laser id.
    pub laser: String,
    /// Stripe points in the target frame; [`GtPoint::point`] of a
    /// [`GtStripeView`] indexes this. Empty if the laser misses the target.
    pub points: Vec<BoardPoint>,
    /// The beam's `1/e²` diameter at each point, metres (the laser's Gaussian
    /// beam, waist at its origin).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub width_m: Vec<f64>,
}

/// What one camera sees of one laser's stripe.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtStripeView {
    /// Laser id.
    pub laser: String,
    /// Every stripe point, projected, with visibility.
    pub points: Vec<GtPoint>,
}

/// A camera's true parameters and mount.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtCamera {
    /// Camera id (= dataset camera id).
    pub id: String,
    /// The calibration-rs model.
    pub params: CameraParams,
    /// Image size `[width, height]`.
    pub resolution: [u32; 2],
    /// Pose of the rig in the camera frame, if the camera is on a rig.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cam_se3_rig: Option<Isometry3<f64>>,
    /// For a camera with physical optics (ADR 0008): its projection frame (the entrance pupil,
    /// the frame of `params` and of every camera pose here) in its body's frame, where the scene
    /// places it. A calibration recovers the projection frame; this gives the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mech_se3_projection: Option<Isometry3<f64>>,
}

/// True hand-eye transform, in calibration-rs `HandeyeMountSpec` terms.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum GtHandeye {
    /// Cameras on the robot: the rig (or camera) in the gripper frame, and the
    /// fixed target in the robot base frame.
    EyeInHand {
        /// Robot id.
        robot: String,
        /// The link robot poses refer to (`base_se3_<tcp_link>`).
        tcp_link: String,
        /// `gripper_se3_rig`.
        gripper_se3_rig: Isometry3<f64>,
        /// `base_se3_target`.
        base_se3_target: Isometry3<f64>,
    },
    /// Target on the robot: the fixed rig and the target in the gripper frame.
    EyeToHand {
        /// Robot id.
        robot: String,
        /// The link robot poses refer to (`base_se3_<tcp_link>`).
        tcp_link: String,
        /// `rig_se3_base`.
        rig_se3_base: Isometry3<f64>,
        /// `gripper_se3_target`.
        gripper_se3_target: Isometry3<f64>,
    },
}

/// The target of the dataset.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtTarget {
    /// Target id in the scene.
    pub id: String,
    /// What the target is (the scene's geometry), so the dataset's tools
    /// know which detector to run even when there is no `dataset.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry: Option<TargetGeometry>,
    /// The transparent cover over the pattern, as calibration-rs models it: the views' pixels
    /// are where each point's ray leaves it (`TargetCover::exit_point`, the camera centre the
    /// entrance pupil). The points stay the pattern's, on `z = 0` under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<TargetCover>,
    /// Where the laser lines scatter on a covered target ([`crate::laser_cover`]), in a laser
    /// dataset: on the pattern (the stripes' points on `z = 0`, seen through the cover) or on
    /// the cover's top face (their points at the cover's thickness, seen directly). Absent
    /// with a cover and lasers (a version 5 document): the top face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_scatter: Option<LaserScatter>,
    /// Feature points in the target frame; [`GtPoint::point`] indexes this.
    pub points: Vec<BoardPoint>,
}

/// One capture.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtCapture {
    /// Capture id.
    pub id: String,
    /// Baked sample index.
    pub sample: usize,
    /// Time in seconds.
    pub t: f64,
    /// Robot pose `base_se3_<tcp_link>` (hand-eye topologies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_se3_tcp: Option<Isometry3<f64>>,
    /// Target pose in the world.
    pub world_se3_target: Isometry3<f64>,
    /// Each laser's stripe on the target, in [`GroundTruth::lasers`] order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub laser_stripes: Vec<GtStripe>,
    /// One view per camera, in dataset camera order.
    pub views: Vec<GtView>,
}

/// What one camera sees at one capture.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtView {
    /// Camera id.
    pub camera: String,
    /// Image path relative to the dataset directory.
    pub image: String,
    /// Camera pose in the world.
    pub world_se3_camera: Isometry3<f64>,
    /// Every target point, projected, with visibility.
    pub points: Vec<GtPoint>,
    /// Laser image path relative to the dataset directory, for laser
    /// topologies: what `etendue render` writes for this camera (P7-7). The
    /// analytic loop reads the stripe pixels from `laser_points` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_image: Option<String>,
    /// The stripe of each laser this camera images, projected, in
    /// [`GtCapture::laser_stripes`] order (a subsequence: match by laser id).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub laser_points: Vec<GtStripeView>,
}
