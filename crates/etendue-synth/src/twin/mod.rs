//! The twin of a real calibration (P20b): a [`GroundTruth`] built directly from a calibration's
//! result, its robot poses and the points its detector found. No scene and no robot model: a
//! real cell's robot may not be in the library.
//!
//! - **Truth:** the calibrated cameras, their `cam_se3_rig` and the hand-eye; with lasers, each
//!   camera's calibrated plane (`laser`, P20d2).
//! - **Target:** the points calibration-rs laid the target out with, as the views name them.
//! - **Captures:** one per calibrated view, in its order, with the robot pose the calibration
//!   took (`base_se3_tcp`, exact). A laser stage on a frozen rig calibration has no hand-eye: its
//!   views place the target in the rig's frame instead, and the world is the rig's.
//! - **Views:** exactly the points the detector found, in its order, projected through the truth
//!   with calibration-rs's camera model. A point the detector found is seen, so no visibility
//!   test applies. Laser pixels become points of the true stripe near them (`laser`).

use std::collections::BTreeMap;

use nalgebra::{Isometry3, Point3};
use vision_calibration_core::CameraParams;
use vision_calibration_dataset::ProblemKind;

use crate::dataset::{
    GT_VERSION, GroundTruth, GtCamera, GtCapture, GtHandeye, GtStripe, GtTarget, GtView,
};
use crate::gt::{BoardPoint, GtPoint};
use crate::laser::GtPlane;
use crate::{Error, PixelCentre, Result};

mod laser;

pub use laser::laser_id;

/// A calibrated camera of the real cell.
#[derive(Clone, Debug)]
pub struct TwinCamera {
    /// The camera's id (the manifest's).
    pub id: String,
    /// The calibrated model.
    pub params: CameraParams,
    /// Image size `[width, height]`.
    pub resolution: [u32; 2],
    /// The rig in the camera's frame (identity for the reference camera, and for a camera
    /// without a rig).
    pub cam_se3_rig: Isometry3<f64>,
    /// The calibrated plane of the camera's laser, in its frame (`frame` its id), `n̂·p + d = 0`.
    pub laser_plane: Option<GtPlane>,
}

/// One calibrated view of the real cell.
#[derive(Clone, Debug)]
pub struct TwinView {
    /// The robot pose the calibration took, `base_se3_tcp`; `None` when its solve has no robot
    /// (a laser stage on a frozen rig calibration).
    pub base_se3_tcp: Option<Isometry3<f64>>,
    /// The target in the rig's frame, which places it in a twin without a hand-eye.
    pub rig_se3_target: Option<Isometry3<f64>>,
    /// Per camera, in camera order: the target points (target frame, metres) the detector found,
    /// in its order; `None` where the camera has no detection in this view.
    pub points: Vec<Option<Vec<[f64; 3]>>>,
    /// Per camera, in camera order: the laser pixels the extractor found; `None` where it found
    /// none. Empty when no camera has a laser.
    pub laser: Vec<Option<Vec<[f64; 2]>>>,
}

/// The ground truth of the twin of a real calibration: `cameras` and `handeye` (in
/// calibration-rs's frames: the rig is the reference camera's) as the truth, `views` as the
/// captures. `topology` is the real manifest's. Without a hand-eye, each view's `rig_se3_target`
/// places the target.
///
/// # Errors
///
/// No camera, a view whose camera count differs from `cameras`', a view the hand-eye (or its
/// `rig_se3_target`) cannot place, a camera model that does not build, a found point that does
/// not project (behind its camera), or laser pixels of a camera without a plane, or off its
/// stripe.
pub fn twin(
    topology: ProblemKind,
    cameras: &[TwinCamera],
    handeye: Option<GtHandeye>,
    views: &[TwinView],
) -> Result<GroundTruth> {
    if cameras.is_empty() {
        return Err(Error::InvalidInput("a twin needs a camera".into()));
    }
    if let Some(k) = views.iter().position(|v| {
        v.points.len() != cameras.len() || !(v.laser.is_empty() || v.laser.len() == cameras.len())
    }) {
        return Err(Error::InvalidInput(format!(
            "view {k} has {} cameras, the calibration {}",
            views[k].points.len().max(views[k].laser.len()),
            cameras.len()
        )));
    }
    let lasers = laser::lasers(cameras);
    let models = cameras
        .iter()
        .map(|c| c.params.build())
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let (points, index) = target_points(views);
    let mut captures = Vec::with_capacity(views.len());
    for (k, view) in views.iter().enumerate() {
        let missing = |what: &str| Error::InvalidInput(format!("view {k} has no {what}"));
        let (world_se3_rig, world_se3_target) = match &handeye {
            Some(GtHandeye::EyeInHand {
                gripper_se3_rig,
                base_se3_target,
                ..
            }) => (
                view.base_se3_tcp.ok_or_else(|| missing("robot pose"))? * gripper_se3_rig,
                *base_se3_target,
            ),
            Some(GtHandeye::EyeToHand {
                rig_se3_base,
                gripper_se3_target,
                ..
            }) => (
                rig_se3_base.inverse(),
                view.base_se3_tcp.ok_or_else(|| missing("robot pose"))? * gripper_se3_target,
            ),
            None => (
                Isometry3::identity(),
                view.rig_se3_target.ok_or_else(|| missing("target pose"))?,
            ),
        };
        let mut gt_views = Vec::with_capacity(cameras.len());
        let mut stripes: Vec<_> = lasers
            .iter()
            .map(|l| GtStripe {
                laser: l.id.clone(),
                points: Vec::new(),
                width_m: Vec::new(),
            })
            .collect();
        for (i, (camera, model)) in cameras.iter().zip(&models).enumerate() {
            let world_se3_camera = world_se3_rig * camera.cam_se3_rig.inverse();
            let camera_se3_target = world_se3_camera.inverse() * world_se3_target;
            let mut seen = Vec::new();
            for xyz in view.points[i].iter().flatten() {
                let p = camera_se3_target * Point3::from(*xyz);
                let pixel = (p.z > 0.0)
                    .then(|| model.project_point_c(&p.coords))
                    .flatten()
                    .ok_or_else(|| {
                        Error::InvalidInput(format!(
                            "view {k}, camera {}: a found point is behind the camera",
                            camera.id
                        ))
                    })?;
                seen.push(GtPoint {
                    point: index[&key(xyz)],
                    pixel: Some([pixel.x, pixel.y]),
                    occluded: None,
                });
            }
            let mut laser_points = Vec::new();
            if let Some(Some(pixels)) = view.laser.get(i) {
                let (stripe, imaged) = laser::stripe(model, camera, &camera_se3_target, pixels)
                    .map_err(|e| Error::InvalidInput(format!("view {k}: {e}")))?;
                if let Some(slot) = stripes.iter_mut().find(|s| s.laser == stripe.laser) {
                    *slot = stripe;
                }
                laser_points.push(imaged);
            }
            gt_views.push(GtView {
                camera: camera.id.clone(),
                image: String::new(),
                world_se3_camera,
                points: seen,
                laser_image: None,
                laser_points,
            });
        }
        captures.push(GtCapture {
            id: k.to_string(),
            sample: k,
            t: 0.0,
            base_se3_tcp: view.base_se3_tcp,
            world_se3_target,
            laser_stripes: stripes,
            views: gt_views,
        });
    }
    let rig = cameras.len() > 1;
    Ok(GroundTruth {
        version: GT_VERSION,
        topology,
        pixel_centre: PixelCentre::Integer,
        occluders: Vec::new(),
        cameras: cameras
            .iter()
            .map(|c| GtCamera {
                id: c.id.clone(),
                params: c.params.clone(),
                resolution: c.resolution,
                cam_se3_rig: rig.then_some(c.cam_se3_rig),
                mech_se3_projection: None,
            })
            .collect(),
        rig: rig.then(|| "rig".to_owned()),
        handeye,
        target: GtTarget {
            id: "target".into(),
            geometry: None,
            // A real calibration's cover is not carried into its twin yet.
            cover: None,
            laser_scatter: None,
            points,
        },
        lasers,
        captures,
    })
}

/// A point's key: its coordinates' bits, so equal points (one layout, read once per view) are one.
fn key(xyz: &[f64; 3]) -> [u64; 3] {
    xyz.map(f64::to_bits)
}

/// The distinct points of `views`, ordered by row (`y`), then `x`, then `z`, and each one's index.
fn target_points(views: &[TwinView]) -> (Vec<BoardPoint>, BTreeMap<[u64; 3], usize>) {
    let mut distinct: Vec<[f64; 3]> = Vec::new();
    let mut seen = BTreeMap::new();
    for xyz in views
        .iter()
        .flat_map(|v| v.points.iter().flatten().flatten())
    {
        if seen.insert(key(xyz), 0).is_none() {
            distinct.push(*xyz);
        }
    }
    distinct.sort_by(|a, b| {
        a[1].total_cmp(&b[1])
            .then(a[0].total_cmp(&b[0]))
            .then(a[2].total_cmp(&b[2]))
    });
    let index = distinct
        .iter()
        .enumerate()
        .map(|(i, p)| (key(p), i))
        .collect();
    let points = distinct
        .into_iter()
        .map(|[x, y, z]| {
            if z == 0.0 {
                BoardPoint::planar([x, y], None, None)
            } else {
                BoardPoint {
                    position_m: [x, y],
                    xyz_m: Some([x, y, z]),
                    normal: None,
                    grid: None,
                    id: None,
                }
            }
        })
        .collect();
    (points, index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{ObservationNoise, observe};
    use nalgebra::{Translation3, UnitQuaternion, Vector3};
    use vision_calibration_core::{
        BrownConrady5, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    fn camera(id: &str, x: f64) -> TwinCamera {
        TwinCamera {
            id: id.into(),
            params: CameraParams::new(
                ProjectionParams::Pinhole,
                DistortionParams::BrownConrady5 {
                    params: BrownConrady5 {
                        k1: -0.1,
                        k2: 0.02,
                        k3: 0.0,
                        p1: 1e-4,
                        p2: -2e-4,
                        iters: 8,
                    },
                },
                SensorParams::Identity,
                FxFyCxCy {
                    fx: 1000.0,
                    fy: 1001.0,
                    cx: 640.0,
                    cy: 480.0,
                },
            ),
            resolution: [1280, 960],
            cam_se3_rig: Isometry3::translation(x, 0.0, 0.0),
            laser_plane: None,
        }
    }

    fn handeye() -> GtHandeye {
        GtHandeye::EyeInHand {
            robot: "real".into(),
            tcp_link: "tcp".into(),
            gripper_se3_rig: Isometry3::from_parts(
                Translation3::new(0.0, 0.05, 0.1),
                UnitQuaternion::from_scaled_axis(Vector3::new(0.0, 0.0, 0.3)),
            ),
            base_se3_target: Isometry3::from_parts(
                Translation3::new(0.0, 0.0, 0.0),
                UnitQuaternion::from_scaled_axis(Vector3::new(std::f64::consts::PI, 0.0, 0.0)),
            ),
        }
    }

    /// The gripper 0.6 m above the target, looking down.
    fn pose(dx: f64) -> Isometry3<f64> {
        Isometry3::translation(dx, 0.02, -0.7)
    }

    fn grid(n: usize) -> Vec<[f64; 3]> {
        (0..n * n)
            .map(|i| [0.02 * (i % n) as f64, 0.02 * (i / n) as f64, 0.0])
            .collect()
    }

    #[test]
    fn found_points_are_projected_through_the_truth_and_indexed_once() {
        let cams = [camera("a", 0.0), camera("b", -0.1)];
        let mut second = grid(4);
        second.reverse();
        let views = [
            TwinView {
                base_se3_tcp: Some(pose(0.0)),
                rig_se3_target: None,
                points: vec![Some(grid(4)), None],
                laser: Vec::new(),
            },
            TwinView {
                base_se3_tcp: Some(pose(0.05)),
                rig_se3_target: None,
                points: vec![Some(second.clone()), Some(second[..6].to_vec())],
                laser: Vec::new(),
            },
        ];
        let gt = twin(ProblemKind::RigHandeye, &cams, Some(handeye()), &views).unwrap();
        assert_eq!(gt.target.points.len(), 16);
        assert_eq!(gt.cameras[1].cam_se3_rig, Some(cams[1].cam_se3_rig));
        assert!(gt.captures[0].views[1].points.is_empty());
        // The detector's order is kept: the second view lists the points in reverse.
        let ids: Vec<usize> = gt.captures[1].views[0]
            .points
            .iter()
            .map(|p| p.point)
            .collect();
        assert_eq!(ids, (0..16).rev().collect::<Vec<_>>());
        // Each pixel is calibration-rs's projection of the point through the truth.
        let model = cams[1].params.build().unwrap();
        let v = &gt.captures[1].views[1];
        let c_se3_t = v.world_se3_camera.inverse() * gt.captures[1].world_se3_target;
        for (p, xyz) in v.points.iter().zip(&second[..6]) {
            let want = model
                .project_point_c(&(c_se3_t * Point3::from(*xyz)).coords)
                .unwrap();
            assert_eq!(p.pixel, Some([want.x, want.y]));
        }
        // Exact observations are the projections, view by view, in order.
        let obs = observe(&gt, &ObservationNoise::default());
        assert_eq!(obs.captures[1].views[1].points.len(), 6);
        assert_eq!(
            obs.captures[1].views[1].points[0].pixel,
            v.points[0].pixel.unwrap()
        );
        assert_eq!(obs.captures[1].views[1].points[0].target_xyz, second[0]);
    }

    #[test]
    fn a_view_with_another_camera_count_is_refused() {
        let views = [TwinView {
            base_se3_tcp: Some(pose(0.0)),
            rig_se3_target: None,
            points: vec![Some(grid(2)), None],
            laser: Vec::new(),
        }];
        let e = twin(
            ProblemKind::SingleCamHandeye,
            &[camera("a", 0.0)],
            Some(handeye()),
            &views,
        )
        .unwrap_err();
        assert!(e.to_string().contains("view 0 has 2 cameras"), "{e}");
    }

    #[test]
    fn a_frozen_rig_places_the_target_per_view_and_carries_the_lasers() {
        let mut cams = [camera("a", 0.0), camera("b", -0.1)];
        // Camera a's laser: a plane through its x axis, tilted about it.
        let (c, s) = (0.3f64.cos(), 0.3f64.sin());
        cams[0].laser_plane = Some(GtPlane {
            frame: "a".into(),
            convention: crate::laser::PlaneConvention::UnitNormalOffsetM,
            normal: [0.0, c, s],
            distance: -0.15 * s,
        });
        // The target 0.7 m ahead of the rig, facing it.
        let rig_se3_target = Isometry3::translation(-0.03, -0.03, 0.7);
        let model = cams[0].params.build().unwrap();
        // Pixels near the stripe: the image of the line y·c + z·s = 0.15·s on the target.
        let pixels: Vec<[f64; 2]> = (0..10)
            .map(|i| {
                let x = 0.01 * f64::from(i);
                let y = (0.15 * s - 0.7 * s) / c;
                let px = model.project_point_c(&Vector3::new(x, y, 0.7)).unwrap();
                [px.x + 0.2, px.y]
            })
            .collect();
        let views = [TwinView {
            base_se3_tcp: None,
            rig_se3_target: Some(rig_se3_target),
            points: vec![Some(grid(4)), Some(grid(3))],
            laser: vec![Some(pixels.clone()), None],
        }];
        let gt = twin(ProblemKind::RigLaserlineDevice, &cams, None, &views).unwrap();
        assert!(gt.handeye.is_none());
        assert_eq!(gt.captures[0].world_se3_target, rig_se3_target);
        assert_eq!(gt.lasers.len(), 1);
        assert_eq!(gt.lasers[0].camera.as_deref(), Some("a"));
        let stripe = &gt.captures[0].laser_stripes[0];
        assert_eq!(stripe.points.len(), pixels.len());
        let seen = &gt.captures[0].views[0].laser_points;
        assert_eq!(seen.len(), 1);
        assert!(gt.captures[0].views[1].laser_points.is_empty());
        // Exact observations of the stripe are its projections, near the pixels they came from.
        let obs = observe(&gt, &ObservationNoise::default());
        let laser = &obs.captures[0].views[0].laser;
        assert_eq!(laser.len(), pixels.len());
        for (o, px) in laser.iter().zip(&pixels) {
            assert!((o[0] - px[0]).hypot(o[1] - px[1]) < 0.3, "{o:?} {px:?}");
        }
        assert!(obs.captures[0].views[1].laser.is_empty());
        // Without a hand-eye a view needs its target pose.
        let unplaced = [TwinView {
            rig_se3_target: None,
            ..views[0].clone()
        }];
        let e = twin(ProblemKind::RigLaserlineDevice, &cams, None, &unplaced).unwrap_err();
        assert!(e.to_string().contains("no target pose"), "{e}");
    }
}
