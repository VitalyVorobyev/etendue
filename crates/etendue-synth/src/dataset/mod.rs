//! Synthetic dataset emission ([ADR 0006](https://github.com/VitalyVorobyev/etendue/blob/main/docs/adrs/0006-ground-truth.md)).
//!
//! From a scene, its baked scenario and the target's feature points, build:
//!
//! - `dataset.json` — a calibration-rs [`DatasetSpec`] that
//!   `vision_calibration_dataset::validate` accepts: one image list per
//!   camera (`images/<camera>/<capture>.png`, written by a render backend),
//!   the board as the dataset `TargetSpec`, the topology the frame tree
//!   implies, and for hand-eye scenes the robot poses with an explicit
//!   `pose_convention` and `pose_pairing: by_index`;
//! - `robot_poses.json` — `base_se3_<tcp_link>` per capture;
//! - `gt.json` — [`GroundTruth`]: true camera models and mounts, hand-eye,
//!   and every capture's projected target points with visibility.
//!
//! The topology comes from where the cameras and the target hang in the frame
//! tree: both fixed → intrinsics / rig extrinsics; cameras on a robot →
//! eye-in-hand; target on a robot → eye-to-hand. Lasers on a hand-eye rig
//! make it the joint rig hand-eye laserline problem (P5-3): each camera then
//! also lists laser images (`images/<camera>/<capture>_laser.png`), and
//! `gt.json` carries the true laser planes and the stripes' points
//! ([`crate::laser`]). Either one laser that every camera images, or one
//! laser per camera (P7-3, `LaserSpec::camera`): each camera then images,
//! and calibrates, its own laser only. Other laser topologies are not
//! emitted yet.

mod document;
mod frames;

use etendue_scene::{
    BakedScenario, LaserSpec, ParsedFrameRef, RobotManifest, SceneSpec, TargetGeometry,
};
use nalgebra::{Isometry3, Point3};
use serde_json::json;
use vision_calibration_dataset::{DatasetSpec, ProblemKind};

pub use document::*;
pub use frames::dataset_target;
use frames::{Anchor, Poses, anchor, mounted_on};

use crate::gt::{BoardPoint, VisibilitySpec, project_points, seen_through};
use crate::laser::{StripeSurface, beam_widths, plane_in, stripe};
use crate::laser_cover::LaserCover;
use crate::occlusion::Occluders;
use crate::ringgrid::TargetPrints;
use crate::{Error, PixelCentre, Result};

/// Options of [`emit`].
#[derive(Clone, Copy, Debug)]
pub struct EmitOptions {
    /// Visibility tests.
    pub visibility: VisibilitySpec,
    /// The pixel-centre convention of the emitted pixels.
    pub pixel_centre: PixelCentre,
    /// Spacing of the laser-stripe points on the target, in metres.
    pub laser_spacing_m: f64,
}

impl EmitOptions {
    /// The options of `etendue gt`, which `etendue calibrate` and the studio's observation preview
    /// share: the default visibility margin, integer pixel centres (the render backend's, ADR 0004)
    /// and stripe points 1 mm apart.
    pub const STANDARD: Self = Self {
        visibility: VisibilitySpec { margin_px: 2.0 },
        pixel_centre: PixelCentre::Integer,
        laser_spacing_m: 1e-3,
    };
}

/// [`emit`] for a scene's own target: the scene must have exactly one, a printed one, whose
/// feature points [`crate::board::layout`] gives (calib-targets' targets) or its entry in `prints`
/// does (a ring grid, [`crate::ringgrid`]). `occluders` hide points as in [`emit`].
///
/// # Errors
///
/// [`Error::InvalidInput`] for another number of targets or one that is not printed, and as
/// [`emit`].
pub fn emit_scene(
    scene: &SceneSpec,
    baked: &BakedScenario,
    manifests: &[RobotManifest],
    prints: &TargetPrints,
    options: &EmitOptions,
    occluders: &Occluders,
) -> Result<Bundle> {
    emit_scene_with(scene, baked, manifests, prints, options, occluders, None)
}

/// [`emit_scene`] for a cell whose robot is `recorded`: two scene frames posed by recorded robot
/// poses instead of a robot model ([`RecordedRobot`]). `None` is [`emit_scene`].
///
/// # Errors
///
/// As [`emit_scene`].
pub fn emit_scene_with(
    scene: &SceneSpec,
    baked: &BakedScenario,
    manifests: &[RobotManifest],
    prints: &TargetPrints,
    options: &EmitOptions,
    occluders: &Occluders,
    recorded: Option<&RecordedRobot>,
) -> Result<Bundle> {
    let [target] = scene.targets.as_slice() else {
        return Err(Error::InvalidInput(format!(
            "ground truth needs exactly one target; the scene has {}",
            scene.targets.len()
        )));
    };
    let layout = match prints.get(&target.id) {
        // The points only: the paper's margin does not move them.
        Some(print) => Some(print.layout(0.0)),
        None => crate::board::layout(&target.geometry)
            .map_err(|e| Error::InvalidInput(format!("target `{}`: {e}", target.id)))?,
    };
    let points = layout
        .ok_or_else(|| {
            Error::InvalidInput(format!(
                "target `{}`: ground truth needs a printed target",
                target.id
            ))
        })?
        .points;
    emit_with(
        scene, baked, manifests, &points, options, occluders, recorded,
    )
}

/// A robot known by its recorded poses alone (a real cell's, `etendue real replay`): the scene
/// frames of its base and its flange (TCP), with no robot model. The baked scenario poses `tcp`
/// at every capture from the recorded `base_se3_tcp` (ADR 0003, amended 2026-12-11); what hangs
/// below `tcp` moves with the robot, and the hand-eye is between the two frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedRobot {
    /// The robot's id in the ground truth's hand-eye.
    pub robot: String,
    /// The scene frame of the robot's base.
    pub base: String,
    /// The scene frame of its flange; also the hand-eye's `tcp_link`.
    pub tcp: String,
}

/// Build the dataset bundle.
///
/// `manifests[i]` is the manifest of `scene.robots[i]`; `points` are the
/// feature points of the scene's (single) board target, in the target frame.
///
/// A visible point (or stripe point) that one of `occluders` hides from its camera (or from its
/// laser) is marked [`Occlusion::Blocked`](crate::gt::Occlusion::Blocked), so observations leave
/// it out; [`GroundTruth::occluders`] lists the meshes' frames. [`Occluders::none`] turns
/// occlusion off.
///
/// # Errors
///
/// [`Error::InvalidInput`] if the scene does not describe one calibration
/// problem calibration-rs can take: no camera, cameras not sharing one rig,
/// not exactly one board target, cameras and target both on robots, a laser
/// anywhere but on a hand-eye rig of two or more cameras (or more than one
/// laser), a scenario without captures, a frame missing from `baked`, a cover on a target that
/// is not planar, or a camera inside a cover's thickness.
///
/// A target whose surface has a cover is seen through it: each view's pixel of a point is the
/// projection of where its refracted ray leaves the cover ([`crate::gt::seen_through`]), and
/// occluders test that ray in air.
///
/// A laser line on a covered target scatters where the cover says ([`crate::laser_cover`],
/// [`GtTarget::laser_scatter`]). On the pattern (a clear cover): each ray of the fan refracts
/// entering the cover, the stripe's points are on `z = 0`, and a camera sees them through the
/// cover as it sees the pattern's features. On the cover's top face (an anti-glare one): the
/// stripe is the fan's intersection with the plane the cover's thickness above the pattern, its
/// points carry that height in the target frame, and the cameras see them directly.
pub fn emit(
    scene: &SceneSpec,
    baked: &BakedScenario,
    manifests: &[RobotManifest],
    points: &[BoardPoint],
    options: &EmitOptions,
    occluders: &Occluders,
) -> Result<Bundle> {
    emit_with(scene, baked, manifests, points, options, occluders, None)
}

/// [`emit`] for a cell whose robot is `recorded` ([`emit_scene_with`]).
///
/// # Errors
///
/// As [`emit`].
pub fn emit_with(
    scene: &SceneSpec,
    baked: &BakedScenario,
    manifests: &[RobotManifest],
    points: &[BoardPoint],
    options: &EmitOptions,
    occluders: &Occluders,
    recorded: Option<&RecordedRobot>,
) -> Result<Bundle> {
    let bad = |m: String| Err(Error::InvalidInput(m));
    if scene.cameras.is_empty() {
        return bad("the scene has no camera".into());
    }
    if manifests.len() != scene.robots.len() {
        return bad(format!(
            "{} manifests for {} scene robots",
            manifests.len(),
            scene.robots.len()
        ));
    }
    // The rig: every camera's parent, if they share one.
    let rig = {
        let parents: Vec<Option<&str>> = scene
            .cameras
            .iter()
            .map(|c| match c.parent.parse() {
                Ok(ParsedFrameRef::Entity(e)) if scene.rigs.iter().any(|r| r.id == e) => Some(e),
                _ => None,
            })
            .collect();
        match parents.first().copied().flatten() {
            Some(r) if parents.iter().all(|p| *p == Some(r)) => Some(r.to_owned()),
            _ if scene.cameras.len() == 1 => None,
            _ => return bad("cameras must all be mounted on one rig".into()),
        }
    };
    let boards: Vec<_> = scene
        .targets
        .iter()
        .filter(|t| !matches!(t.geometry, TargetGeometry::Rectangle { .. }))
        .collect();
    let [target] = boards.as_slice() else {
        return bad(format!(
            "a dataset needs exactly one board target, the scene has {}",
            boards.len()
        ));
    };
    let board = dataset_target(&target.geometry);
    let captures: Vec<usize> = baked.capture_indices().collect();
    if captures.is_empty() {
        return bad("the scenario has no capture".into());
    }

    let mount = rig.clone().unwrap_or_else(|| scene.cameras[0].id.clone());
    // A recorded robot carries what hangs below its flange frame.
    let anchor_of = |id: &str| match recorded {
        Some(r) if id == r.tcp || mounted_on(scene, id, &r.tcp) => Ok(Anchor::Robot {
            robot: r.robot.clone(),
        }),
        _ => anchor(scene, id),
    };
    let robot = match (anchor_of(&mount)?, anchor_of(&target.id)?) {
        (Anchor::World, Anchor::World) => None,
        (Anchor::Robot { robot }, Anchor::World) => Some((robot, true)),
        (Anchor::World, Anchor::Robot { robot }) => Some((robot, false)),
        (Anchor::Robot { .. }, Anchor::Robot { .. }) => {
            return bad("cameras and target both on robots is not a supported topology".into());
        }
    };
    let n = scene.cameras.len();
    // Lasers on the hand-eye rig: the joint rig hand-eye laserline problem,
    // with one laser that every camera images, or one per camera.
    // A single camera is a rig of one, its laser on the camera's body (a triangulation head).
    let lasers_on_rig: Vec<&LaserSpec> = scene.lasers.iter().collect();
    for laser in &lasers_on_rig {
        if robot.is_none() || !mounted_on(scene, &laser.id, &mount) {
            return bad(format!(
                "laser `{}`: the only laser topology emitted so far is lasers on a hand-eye rig, \
                 or on a single hand-eye camera (rig hand-eye laserline)",
                laser.id
            ));
        }
    }
    let per_camera = match lasers_on_rig.as_slice() {
        [] | [LaserSpec { camera: None, .. }] => false,
        all if all.iter().all(|l| l.camera.is_some()) && all.len() == n => true,
        all => {
            return bad(format!(
                "{} lasers: a dataset takes one laser that every camera images, or one laser per \
                 camera (each naming its `camera`)",
                all.len()
            ));
        }
    };
    let extent = if lasers_on_rig.is_empty() {
        None
    } else {
        Some(StripeSurface::of(&target.geometry).ok_or_else(|| {
            Error::InvalidInput(format!("target `{}` has no known extent", target.id))
        })?)
    };
    // The lasers camera `c` images.
    let imaged_by = |c: &str| -> Vec<usize> {
        (0..lasers_on_rig.len())
            .filter(|&i| !per_camera || lasers_on_rig[i].camera.as_deref() == Some(c))
            .collect()
    };
    let topology = match (&robot, n) {
        // One camera with its laser: the device (intrinsics and plane); the robot's poses ride
        // along in `robot_poses.json` for a hand-eye solve on the same views (not in
        // `dataset.json`, whose laserline device takes none).
        (_, 1) if extent.is_some() => ProblemKind::LaserlineDevice,
        _ if extent.is_some() => ProblemKind::RigHandeyeLaserline,
        // A Scheimpflug camera is planar intrinsics too: its sensor is part of the camera
        // model (calibration-rs 0.10).
        (None, 1) => ProblemKind::PlanarIntrinsics,
        (None, _) => ProblemKind::RigExtrinsics,
        (Some(_), 1) => ProblemKind::SingleCamHandeye,
        (Some(_), _) => ProblemKind::RigHandeye,
    };

    let poses = Poses::new(baked);
    let first = captures[0];
    let robot_links = match &robot {
        Some(_) if recorded.is_some() => {
            recorded.map(|r| (r.base.clone(), r.tcp.clone(), r.tcp.clone()))
        }
        Some((id, _)) => {
            let i = scene
                .robots
                .iter()
                .position(|r| &r.id == id)
                .ok_or_else(|| Error::InvalidInput(format!("no robot `{id}`")))?;
            let m = &manifests[i];
            Some((
                format!("{id}/{}", m.base_link),
                format!("{id}/{}", m.tcp_link),
                m.tcp_link.clone(),
            ))
        }
        None => None,
    };
    let base_se3_tcp = |k: usize| -> Result<Option<Isometry3<f64>>> {
        match &robot_links {
            Some((base, tcp, _)) => Ok(Some(poses.at(base, k)?.inverse() * poses.at(tcp, k)?)),
            None => Ok(None),
        }
    };

    let cameras = scene
        .cameras
        .iter()
        .map(|c| {
            let cam_se3_rig = match &rig {
                Some(r) => Some(poses.at(&c.id, first)?.inverse() * poses.at(r, first)?),
                None => None,
            };
            Ok(GtCamera {
                id: c.id.clone(),
                params: c.params.clone(),
                resolution: c.resolution,
                cam_se3_rig,
                mech_se3_projection: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let handeye = match (&robot, &robot_links) {
        (Some((id, eye_in_hand)), Some((base, tcp, tcp_link))) => {
            let world_se3_mount = poses.at(&mount, first)?;
            let world_se3_target = poses.at(&target.id, first)?;
            let world_se3_base = poses.at(base, first)?;
            let world_se3_tcp = poses.at(tcp, first)?;
            Some(if *eye_in_hand {
                GtHandeye::EyeInHand {
                    robot: id.clone(),
                    tcp_link: tcp_link.clone(),
                    gripper_se3_rig: world_se3_tcp.inverse() * world_se3_mount,
                    base_se3_target: world_se3_base.inverse() * world_se3_target,
                }
            } else {
                GtHandeye::EyeToHand {
                    robot: id.clone(),
                    tcp_link: tcp_link.clone(),
                    rig_se3_base: world_se3_mount.inverse() * world_se3_base,
                    gripper_se3_target: world_se3_tcp.inverse() * world_se3_target,
                }
            })
        }
        _ => None,
    };

    // The lasers are on the rig, so their planes are fixed in the rig and
    // camera frames: take them at the first capture.
    let lasers = match &rig {
        Some(r) => lasers_on_rig
            .iter()
            .map(|l| {
                let world_se3_laser = poses.at(&l.id, first)?;
                let camera_planes = scene
                    .cameras
                    .iter()
                    .map(|c| {
                        Ok(plane_in(
                            &c.id,
                            &(poses.at(&c.id, first)?.inverse() * world_se3_laser),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let camera_apexes = scene
                    .cameras
                    .iter()
                    .map(|c| {
                        let apex = poses.at(&c.id, first)?.inverse()
                            * Point3::from(world_se3_laser.translation.vector);
                        Ok([apex.x, apex.y, apex.z])
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok(GtLaser {
                    id: l.id.clone(),
                    camera: if per_camera { l.camera.clone() } else { None },
                    rig_plane: plane_in(r, &(poses.at(r, first)?.inverse() * world_se3_laser)),
                    camera_planes,
                    camera_apexes,
                })
            })
            .collect::<Result<Vec<_>>>()?,
        None => Vec::new(),
    };

    let models = scene
        .cameras
        .iter()
        .map(|c| c.params.build())
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let laser_cover = LaserCover::of(target)?;
    let cover = laser_cover.map(|c| c.cover);
    if cover.is_some() && points.iter().any(|p| p.xyz().z != 0.0) {
        return bad(format!(
            "target `{}`: a cover needs a planar target",
            target.id
        ));
    }
    let image = |camera: &str, capture: &str| format!("images/{camera}/{capture}.png");
    let laser_image = |camera: &str, capture: &str| format!("images/{camera}/{capture}_laser.png");
    let mut gt_captures = Vec::with_capacity(captures.len());
    for &k in &captures {
        let sample = &baked.samples[k];
        let id = sample
            .capture
            .as_ref()
            .map(|c| c.id.clone())
            .unwrap_or_default();
        let world_se3_target = poses.at(&target.id, k)?;
        let posed = occluders.posed(|_, frame| poses.at(frame, k))?;
        let laser_stripes = match extent {
            Some(extent) => lasers_on_rig
                .iter()
                .map(|l| {
                    let world_se3_laser = poses.at(&l.id, k)?;
                    let (points, width_m) = match &laser_cover {
                        // Where the line scatters: the cover's top face, or the pattern.
                        Some(c) => {
                            let StripeSurface::Plane(extent_m) = extent else {
                                return Err(Error::InvalidInput(format!(
                                    "target `{}`: a cover needs a planar target",
                                    target.id
                                )));
                            };
                            let s = c.stripe(
                                l,
                                &world_se3_laser,
                                &world_se3_target,
                                extent_m,
                                options.laser_spacing_m,
                            )?;
                            (s.points, s.width_m)
                        }
                        None => {
                            let points = stripe(
                                l,
                                &world_se3_laser,
                                &world_se3_target,
                                extent,
                                options.laser_spacing_m,
                            )?;
                            let width_m =
                                beam_widths(l, &world_se3_laser, &world_se3_target, &points)?;
                            (points, width_m)
                        }
                    };
                    Ok(GtStripe {
                        laser: l.id.clone(),
                        width_m,
                        points,
                    })
                })
                .collect::<Result<Vec<_>>>()?,
            None => Vec::new(),
        };
        let views = scene
            .cameras
            .iter()
            .zip(&models)
            .map(|(c, model)| {
                let world_se3_camera = poses.at(&c.id, k)?;
                // The projection centre: the resolved scene's cameras sit at their pupils.
                let eye = Point3::from(world_se3_camera.translation.vector);
                let project = |points: &[BoardPoint], eyes: &[Point3<f64>]| {
                    let mut seen = project_points(
                        model,
                        c.resolution,
                        &world_se3_camera,
                        &world_se3_target,
                        points,
                        &options.visibility,
                        options.pixel_centre.edge(),
                    );
                    posed.mark(&mut seen, points, &world_se3_target, eyes);
                    seen
                };
                let eye_in_target = world_se3_target.inverse() * eye;
                let laser_points = imaged_by(&c.id)
                    .into_iter()
                    .map(|i| {
                        let apex = poses.at(&lasers_on_rig[i].id, k)?.translation.vector;
                        // A line under a cover is seen where its light leaves the glass.
                        let seen = match &laser_cover {
                            Some(c) => c.seen(&eye_in_target, &laser_stripes[i].points)?,
                            None => laser_stripes[i].points.clone(),
                        };
                        Ok(GtStripeView {
                            laser: laser_stripes[i].laser.clone(),
                            points: project(&seen, &[eye, Point3::from(apex)]),
                        })
                    })
                    .collect::<Result<Vec<_>>>()?;
                // Under a cover, each pattern point is seen where its ray leaves the glass.
                let points = match &cover {
                    Some(cover) => project(&seen_through(cover, &eye_in_target, points)?, &[eye]),
                    None => project(points, &[eye]),
                };
                Ok(GtView {
                    camera: c.id.clone(),
                    image: image(&c.id, &id),
                    world_se3_camera,
                    points,
                    laser_image: extent.is_some().then(|| laser_image(&c.id, &id)),
                    laser_points,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        gt_captures.push(GtCapture {
            id,
            sample: k,
            t: sample.t,
            base_se3_tcp: base_se3_tcp(k)?,
            world_se3_target,
            laser_stripes,
            views,
        });
    }

    let robot_poses = if robot.is_some() {
        Some(serde_json::Value::Array(
            gt_captures
                .iter()
                .map(|c| {
                    let p = c.base_se3_tcp.expect("hand-eye captures carry robot poses");
                    let q = p.rotation.quaternion().coords;
                    let t = p.translation.vector;
                    json!({
                        "capture": c.id,
                        "tx": t.x, "ty": t.y, "tz": t.z,
                        "qx": q.x, "qy": q.y, "qz": q.z, "qw": q.w,
                    })
                })
                .collect(),
        ))
    } else {
        None
    };

    let cameras_json = scene
        .cameras
        .iter()
        .map(|c| {
            let list = |path: &dyn Fn(&str, &str) -> String| {
                json!({
                    "kind": "list",
                    "paths": gt_captures.iter().map(|g| path(&c.id, &g.id)).collect::<Vec<_>>(),
                })
            };
            let mut camera = json!({ "id": c.id, "images": list(&image) });
            if extent.is_some() {
                camera["laser_images"] = list(&laser_image);
            }
            camera
        })
        .collect::<Vec<_>>();
    let mut dataset = json!({
        "version": 1,
        "cameras": cameras_json,
        "target": board,
        "topology": topology,
    });
    let with_dataset = board.is_some();
    // calibration-rs refuses robot poses on a topology that has no robot.
    if robot.is_some() && topology != ProblemKind::LaserlineDevice {
        let obj = dataset.as_object_mut().expect("an object");
        obj.insert(
            "robot_poses".into(),
            json!({
                "path": "robot_poses.json",
                "format": "json",
                "columns": { "tx": "tx", "ty": "ty", "tz": "tz", "rotation": ["qx", "qy", "qz", "qw"] },
            }),
        );
        obj.insert(
            "pose_convention".into(),
            json!({ "transform": "t_base_tcp", "rotation_format": "quat_xyzw", "translation_units": "m" }),
        );
        obj.insert("pose_pairing".into(), json!({ "kind": "by_index" }));
    }
    let dataset: Option<DatasetSpec> = if with_dataset {
        Some(
            serde_json::from_value(dataset)
                .map_err(|e| Error::InvalidInput(format!("building dataset.json: {e}")))?,
        )
    } else {
        None
    };

    Ok(Bundle {
        dataset,
        robot_poses,
        gt: GroundTruth {
            version: GT_VERSION,
            occluders: occluders.frames().map(str::to_owned).collect(),
            topology,
            pixel_centre: options.pixel_centre,
            cameras,
            rig,
            handeye,
            target: GtTarget {
                id: target.id.clone(),
                geometry: Some(target.geometry.clone()),
                cover,
                laser_scatter: laser_cover
                    .filter(|_| !lasers_on_rig.is_empty())
                    .map(|c| c.scatter),
                points: points.to_vec(),
            },
            lasers,
            captures: gt_captures,
        },
    })
}
