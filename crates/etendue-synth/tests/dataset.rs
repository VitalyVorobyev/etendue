//! P3-2: synthetic datasets from the repository examples are accepted by
//! `vision_calibration_dataset::validate`, and their ground truth agrees with
//! the scene.

use std::path::Path;

use etendue_kinematics::{RobotModel, bake};
use etendue_scene::{RobotManifest, ScenarioSpec, SceneSpec};
use etendue_synth::PixelCentre;
use etendue_synth::dataset::{EmitOptions, GtHandeye, emit};
use etendue_synth::gt::{BoardPoint, VisibilitySpec};
use etendue_synth::occlusion::Occluders;
use nalgebra::Point3;
use vision_calibration_dataset::{ProblemKind, validate};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Inner corners of the examples' 9 × 6 chessboard (25 mm), centred on the
/// target origin. A test stand-in: the board layout's single source is P3-3.
fn chessboard_points() -> Vec<BoardPoint> {
    let s = 0.025;
    (0..6)
        .flat_map(|r| {
            (0..9).map(move |c| {
                BoardPoint::planar(
                    [(f64::from(c) - 4.0) * s, (f64::from(r) - 2.5) * s],
                    Some([c, r]),
                    None,
                )
            })
        })
        .collect()
}

fn example(name: &str) -> (SceneSpec, etendue_scene::BakedScenario, Vec<RobotManifest>) {
    let scene: SceneSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scene.json"))).unwrap();
    let (baked, manifests) = bake_example(&scene, name);
    (scene, baked, manifests)
}

/// `scene` (an edit of example `name`'s, on the UR5e) baked with that
/// example's scenario.
fn bake_example(
    scene: &SceneSpec,
    name: &str,
) -> (etendue_scene::BakedScenario, Vec<RobotManifest>) {
    let scenario: ScenarioSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scenario.json"))).unwrap();
    let manifest: RobotManifest =
        serde_json::from_str(&read("assets/robots/ur5e/robot.json")).unwrap();
    let model =
        RobotModel::from_urdf_str(&read("assets/robots/ur5e/robot.urdf"), &manifest).unwrap();
    (bake(scene, &scenario, &[model]).unwrap(), vec![manifest])
}

const NONE: Occluders = Occluders::none();

const OPTIONS: EmitOptions = EmitOptions {
    visibility: VisibilitySpec { margin_px: 2.0 },
    pixel_centre: PixelCentre::Integer,
    laser_spacing_m: 1e-3,
};

#[test]
fn eye_in_hand_example_emits_a_valid_rig_handeye_dataset() {
    let (scene, baked, manifests) = example("eye_in_hand_ur5e");
    let points = chessboard_points();
    let bundle = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE).unwrap();
    validate(bundle.dataset.as_ref().unwrap()).expect("calibration-rs accepts the manifest");
    assert_eq!(
        bundle.dataset.as_ref().unwrap().topology,
        ProblemKind::RigHandeye
    );

    let gt = &bundle.gt;
    let captures = baked.capture_indices().count();
    assert_eq!(gt.captures.len(), captures);
    assert_eq!(
        bundle
            .robot_poses
            .as_ref()
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        captures
    );
    assert_eq!(gt.rig.as_deref(), Some("rig"));

    // The rig hangs on ur5e/tool0 at +3 cm: that is the true hand-eye.
    let Some(GtHandeye::EyeInHand {
        gripper_se3_rig,
        tcp_link,
        ..
    }) = &gt.handeye
    else {
        panic!("eye-in-hand expected, got {:?}", gt.handeye);
    };
    assert_eq!(tcp_link, "tool0");
    let rig = &scene.rigs[0];
    assert!(
        (gripper_se3_rig.translation.vector - rig.parent_se3_self.translation.vector).norm()
            < 1e-12
    );
    // cam_se3_rig is the inverse of the camera mount.
    let cam = &gt.cameras[0];
    let mount = scene.cameras[0].parent_se3_self;
    assert!((cam.cam_se3_rig.unwrap() * mount).translation.vector.norm() < 1e-12);

    // Every visible point re-projects to its pixel; the board is seen at
    // every capture by both cameras.
    for (capture, c) in gt.captures.iter().enumerate() {
        for view in &c.views {
            let camera = scene.cameras.iter().find(|x| x.id == view.camera).unwrap();
            let model = camera.params.build().unwrap();
            let visible: Vec<_> = view.points.iter().filter(|p| p.visible()).collect();
            assert!(
                visible.len() >= 20,
                "capture {capture} {}: {} visible",
                view.camera,
                visible.len()
            );
            for p in visible {
                let bp = &points[p.point];
                let world =
                    c.world_se3_target * Point3::new(bp.position_m[0], bp.position_m[1], 0.0);
                let cam = view.world_se3_camera.inverse() * world;
                let px = model.project_point_c(&cam.coords).unwrap();
                let [u, v] = p.pixel.unwrap();
                assert!((px.x - u).abs() < 1e-9 && (px.y - v).abs() < 1e-9);
            }
            assert_eq!(view.image, format!("images/{}/{}.png", view.camera, c.id));
        }
    }

    // gt.json round-trips.
    let text = serde_json::to_string(gt).unwrap();
    let back: etendue_synth::dataset::GroundTruth = serde_json::from_str(&text).unwrap();
    assert_eq!(back.captures.len(), gt.captures.len());
}

#[test]
fn eye_to_hand_example_emits_an_eye_to_hand_dataset() {
    let (scene, baked, manifests) = example("eye_to_hand_ur5e");
    let bundle = emit(
        &scene,
        &baked,
        &manifests,
        &chessboard_points(),
        &OPTIONS,
        &NONE,
    )
    .unwrap();
    validate(bundle.dataset.as_ref().unwrap()).expect("calibration-rs accepts the manifest");
    assert_eq!(
        bundle.dataset.as_ref().unwrap().topology,
        ProblemKind::RigHandeye
    );
    let Some(GtHandeye::EyeToHand {
        gripper_se3_target, ..
    }) = &bundle.gt.handeye
    else {
        panic!("eye-to-hand expected");
    };
    // The board hangs on ur5e/tool0 at +1 cm.
    let target = &scene.targets[0];
    assert!(
        (gripper_se3_target.translation.vector - target.parent_se3_self.translation.vector).norm()
            < 1e-12
    );
}

#[test]
fn rejects_scenes_that_are_not_one_calibration_problem() {
    let (mut scene, baked, manifests) = example("eye_in_hand_ur5e");
    assert!(
        emit(
            &scene,
            &baked,
            &manifests,
            &chessboard_points(),
            &OPTIONS,
            &NONE
        )
        .is_ok()
    );
    assert!(emit(&scene, &baked, &[], &chessboard_points(), &OPTIONS, &NONE).is_err());
    let mut two_targets = scene.clone();
    let mut extra = two_targets.targets[0].clone();
    extra.id = "board2".into();
    two_targets.targets.push(extra);
    assert!(
        emit(
            &two_targets,
            &baked,
            &manifests,
            &chessboard_points(),
            &OPTIONS,
            &NONE
        )
        .is_err()
    );
    scene.cameras.clear();
    assert!(
        emit(
            &scene,
            &baked,
            &manifests,
            &chessboard_points(),
            &OPTIONS,
            &NONE
        )
        .is_err()
    );
}

/// The laser example's board points, from its layout (P3-3).
fn laser_board_points(scene: &SceneSpec) -> Vec<BoardPoint> {
    etendue_synth::board::layout(&scene.targets[0].geometry)
        .unwrap()
        .unwrap()
        .points
}

#[test]
fn laser_example_emits_a_valid_rig_handeye_laserline_dataset() {
    for name in ["laser_ur5e", "laser_scheimpflug_ur5e"] {
        let (scene, baked, manifests) = example(name);
        let points = laser_board_points(&scene);
        let bundle = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE).unwrap();
        validate(bundle.dataset.as_ref().unwrap()).expect("calibration-rs accepts the manifest");
        assert_eq!(
            bundle.dataset.as_ref().unwrap().topology,
            ProblemKind::RigHandeyeLaserline
        );
        for c in &bundle.dataset.as_ref().unwrap().cameras {
            assert!(c.laser_images.is_some(), "{name} {}: laser images", c.id);
        }

        let gt = &bundle.gt;
        let [laser] = gt.lasers.as_slice() else {
            panic!("{name}: one laser expected");
        };
        assert_eq!(laser.rig_plane.frame, "rig");
        for c in &gt.captures {
            let [stripe] = c.laser_stripes.as_slice() else {
                panic!("{name} {}: one stripe expected", c.id);
            };
            assert!(stripe.points.len() > 100, "{name} {}: stripe", c.id);
            for view in &c.views {
                assert_eq!(
                    view.laser_image.as_deref(),
                    Some(format!("images/{}/{}_laser.png", view.camera, c.id).as_str())
                );
                let camera = scene.cameras.iter().find(|x| x.id == view.camera).unwrap();
                let model = camera.params.build().unwrap();
                let plane = laser
                    .camera_planes
                    .iter()
                    .find(|p| p.frame == view.camera)
                    .unwrap();
                let n = nalgebra::Vector3::from(plane.normal);
                let [seen] = view.laser_points.as_slice() else {
                    panic!("one stripe view expected");
                };
                let visible: Vec<_> = seen.points.iter().filter(|p| p.visible()).collect();
                assert!(visible.len() > 100, "{name} {} {}", c.id, view.camera);
                for p in visible {
                    // On the true plane in the camera frame, and re-projecting to its pixel.
                    let bp = &stripe.points[p.point];
                    let world =
                        c.world_se3_target * Point3::new(bp.position_m[0], bp.position_m[1], 0.0);
                    let cam = view.world_se3_camera.inverse() * world;
                    assert!((n.dot(&cam.coords) + plane.distance).abs() < 1e-12);
                    let px = model.project_point_c(&cam.coords).unwrap();
                    let [u, v] = p.pixel.unwrap();
                    assert!((px.x - u).abs() < 1e-9 && (px.y - v).abs() < 1e-9);
                }
            }
        }

        // gt.json round-trips, laser fields included.
        let text = serde_json::to_string(gt).unwrap();
        let back: etendue_synth::dataset::GroundTruth = serde_json::from_str(&text).unwrap();
        assert_eq!(back.lasers.len(), 1);
        assert_eq!(back.captures[0].laser_stripes.len(), 1);
    }
}

#[test]
fn rejects_laser_topologies_not_emitted_yet() {
    let (scene, baked, manifests) = example("laser_ur5e");
    let points = laser_board_points(&scene);
    assert!(emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE).is_ok());
    // A laser fixed in the world is not on the rig.
    let mut fixed = scene.clone();
    fixed.lasers[0].parent = etendue_scene::FrameRef::world();
    assert!(emit(&fixed, &baked, &manifests, &points, &OPTIONS, &NONE).is_err());
    // One camera, the laser on the rig but not on the camera: not one head.
    let mut single = scene.clone();
    single.cameras.truncate(1);
    single.cameras[0].parent = etendue_scene::FrameRef::from("ur5e/tool0");
    assert!(emit(&single, &baked, &manifests, &points, &OPTIONS, &NONE).is_err());
    // Two lasers.
    let mut two = scene.clone();
    let mut extra = two.lasers[0].clone();
    extra.id = "laser2".into();
    two.lasers.push(extra);
    assert!(emit(&two, &baked, &manifests, &points, &OPTIONS, &NONE).is_err());
}

/// `laser_ur5e` with a 2 mm cover over its target.
fn covered_laser_example() -> (SceneSpec, etendue_scene::BakedScenario, Vec<RobotManifest>) {
    let (mut scene, baked, manifests) = example("laser_ur5e");
    scene.targets[0].surface = Some(etendue_scene::SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.05,
        specular: None,
        cover: Some(etendue_scene::CoverSpec {
            thickness_m: 0.002,
            refractive_index: 1.5,
            finish: etendue_scene::CoverFinish::AntiGlare { lobe_fwhm_rad: 0.2 },
        }),
    });
    (scene, baked, manifests)
}

/// A laser line on a covered target scatters on the cover's top face: every stripe point is the
/// cover's thickness above the pattern, on the laser's true plane, and each camera sees it where
/// that point projects directly (no refraction), while the pattern's points are seen through the
/// glass.
#[test]
fn a_laser_stripe_on_a_covered_target_lies_on_the_cover_s_top_face() {
    const THICKNESS_M: f64 = 0.002;
    let (scene, baked, manifests) = covered_laser_example();
    let points = laser_board_points(&scene);
    let gt = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE)
        .unwrap()
        .gt;
    let cover = gt.target.cover.expect("the ground truth states the cover");
    assert_eq!(cover.thickness_m(), THICKNESS_M);
    let [laser] = gt.lasers.as_slice() else {
        panic!("one laser expected");
    };

    let (mut stripe_points, mut refracted) = (0, 0);
    for c in &gt.captures {
        let [stripe] = c.laser_stripes.as_slice() else {
            panic!("{}: one stripe expected", c.id);
        };
        assert!(stripe.points.len() > 100, "{}: stripe", c.id);
        assert_eq!(stripe.width_m.len(), stripe.points.len());
        for p in &stripe.points {
            assert_eq!(p.xyz().z, THICKNESS_M, "{}: a stripe point's height", c.id);
        }
        for view in &c.views {
            let camera = scene.cameras.iter().find(|x| x.id == view.camera).unwrap();
            let model = camera.params.build().unwrap();
            let plane = laser
                .camera_planes
                .iter()
                .find(|p| p.frame == view.camera)
                .unwrap();
            let n = nalgebra::Vector3::from(plane.normal);
            let [seen] = view.laser_points.as_slice() else {
                panic!("one stripe view expected");
            };
            for p in seen.points.iter().filter(|p| p.visible()) {
                let cam = view.world_se3_camera.inverse()
                    * c.world_se3_target
                    * stripe.points[p.point].xyz();
                assert!((n.dot(&cam.coords) + plane.distance).abs() < 1e-12);
                let px = model.project_point_c(&cam.coords).unwrap();
                let [u, v] = p.pixel.unwrap();
                assert!((px.x - u).abs() < 1e-9 && (px.y - v).abs() < 1e-9);
                stripe_points += 1;
            }
            // The pattern, by contrast, is seen through the glass: off its direct projection.
            for p in view.points.iter().filter(|p| p.visible()) {
                let cam =
                    view.world_se3_camera.inverse() * c.world_se3_target * points[p.point].xyz();
                let px = model.project_point_c(&cam.coords).unwrap();
                let [u, v] = p.pixel.unwrap();
                if (px.x - u).hypot(px.y - v) > 1e-3 {
                    refracted += 1;
                }
            }
        }
    }
    assert!(stripe_points > 1000, "{stripe_points} stripe points seen");
    assert!(
        refracted > 100,
        "{refracted} pattern points displaced by the cover"
    );
}

/// The cover moves the stripe: on the same captures it is cut on a plane 2 mm nearer the laser
/// than the bare pattern, so its points differ from the uncovered scene's.
#[test]
fn a_cover_moves_the_stripe_off_the_pattern() {
    let (covered, baked, manifests) = covered_laser_example();
    let (bare, ..) = example("laser_ur5e");
    let points = laser_board_points(&bare);
    let stripes = |scene: &SceneSpec| {
        emit(scene, &baked, &manifests, &points, &OPTIONS, &NONE)
            .unwrap()
            .gt
            .captures
            .into_iter()
            .map(|c| c.laser_stripes.into_iter().next().unwrap())
            .collect::<Vec<_>>()
    };
    let (on_top, on_pattern) = (stripes(&covered), stripes(&bare));
    // Distance of `p` from the line through a stripe's ends, in the target's plane.
    let off_line = |p: &BoardPoint, line: &[BoardPoint]| {
        let (a, b) = (line[0].position_m, line[line.len() - 1].position_m);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        ((p.position_m[0] - a[0]) * dy - (p.position_m[1] - a[1]) * dx).abs() / dx.hypot(dy)
    };
    let mut moved = 0;
    for (a, b) in on_top.iter().zip(&on_pattern) {
        assert!(b.points.iter().all(|p| p.xyz().z == 0.0));
        let mid = &a.points[a.points.len() / 2];
        assert!(off_line(mid, &a.points) < 1e-9, "a stripe is a line");
        if off_line(mid, &b.points) > 1e-5 {
            moved += 1;
        }
    }
    // A fan that meets the target obliquely is displaced along it; only one square on is not.
    assert!(
        moved * 2 > on_top.len(),
        "{moved} of {} stripes moved",
        on_top.len()
    );
}

/// A covered target with lasers builds a render job (it was refused before the line was
/// modelled on the cover's top face).
#[test]
fn a_covered_target_with_lasers_builds_a_render_job() {
    let (scene, baked, _) = covered_laser_example();
    let job = etendue_synth::job::build_job(
        &scene,
        &baked,
        Vec::new(),
        &etendue_synth::ringgrid::TargetPrints::new(),
        &[],
        etendue_synth::job::RenderSettings::default(),
    );
    assert!(job.is_ok(), "{job:?}");
}

#[test]
fn one_laser_per_camera_gives_each_camera_its_own_plane() {
    let (mut scene, _, _) = example("laser_ur5e");
    scene.lasers[0].camera = Some("cam_left".into());
    let mut right = scene.lasers[0].clone();
    right.id = "laser_right".into();
    right.camera = Some("cam_right".into());
    right.parent_se3_self =
        nalgebra::Isometry3::translation(0.01, 0.0, 0.0) * right.parent_se3_self;
    scene.lasers.push(right);
    scene.validate().unwrap();
    let (baked, manifests) = bake_example(&scene, "laser_ur5e");
    let points = laser_board_points(&scene);
    let bundle = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE).unwrap();
    validate(bundle.dataset.as_ref().unwrap()).unwrap();
    let gt = &bundle.gt;
    assert_eq!(gt.topology, ProblemKind::RigHandeyeLaserline);
    let linked: Vec<(&str, Option<&str>)> = gt
        .lasers
        .iter()
        .map(|l| (l.id.as_str(), l.camera.as_deref()))
        .collect();
    assert_eq!(
        linked,
        [
            ("laser", Some("cam_left")),
            ("laser_right", Some("cam_right"))
        ]
    );
    let mut seen = 0;
    for capture in &gt.captures {
        assert_eq!(capture.laser_stripes.len(), 2);
        for view in &capture.views {
            // Each camera images its own laser only.
            let [stripe] = view.laser_points.as_slice() else {
                panic!("one stripe per view");
            };
            let own = gt
                .lasers
                .iter()
                .find(|l| l.camera.as_deref() == Some(view.camera.as_str()));
            assert_eq!(Some(stripe.laser.as_str()), own.map(|l| l.id.as_str()));
            seen += stripe.points.iter().filter(|p| p.visible()).count();
        }
    }
    assert!(seen > 0, "the stripes are seen");
    // A laser linked to a camera that does not exist is a scene error.
    let mut dangling = scene.clone();
    dangling.lasers[1].camera = Some("nope".into());
    assert!(dangling.validate().is_err());
    // Two lasers naming one camera, too.
    let mut twice = scene;
    twice.lasers[1].camera = Some("cam_left".into());
    assert!(twice.validate().is_err());
}

#[test]
fn a_puzzlepole_has_ground_truth_but_no_dataset() {
    let (mut scene, _, _) = example("laser_ur5e");
    // A 12-period pole (30 mm squares, 115 mm across) standing where the board was.
    scene.targets[0].geometry = serde_json::from_value(serde_json::json!({
        "type": "printed",
        "target": {"kind": "puzzlepole", "circumference_squares": 12, "start_row": 73,
                   "axial_squares": 6, "square_size_mm": 30.0}
    }))
    .unwrap();
    scene.validate().unwrap();
    let (baked, manifests) = bake_example(&scene, "laser_ur5e");
    let layout = etendue_synth::board::layout(&scene.targets[0].geometry)
        .unwrap()
        .unwrap();
    let bundle = emit(&scene, &baked, &manifests, &layout.points, &OPTIONS, &NONE).unwrap();
    // calibration-rs takes no cylinder yet: ground truth only.
    assert!(bundle.dataset.is_none());
    let gt = &bundle.gt;
    assert_eq!(gt.target.points.len(), 60);
    let mut visible = 0;
    let mut stripe_points = 0;
    for capture in &gt.captures {
        let [stripe] = capture.laser_stripes.as_slice() else {
            panic!("one laser")
        };
        for p in &stripe.points {
            // On the cylinder (radius 57.3 mm), within its printed length.
            let [x, y, z] = p.xyz_m.unwrap();
            assert!((x.hypot(y) - 12.0 * 0.030 / std::f64::consts::TAU).abs() < 1e-9);
            assert!((0.0..=0.18).contains(&z));
        }
        stripe_points += stripe.points.len();
        visible += capture
            .views
            .iter()
            .flat_map(|v| &v.points)
            .filter(|p| p.visible())
            .count();
    }
    assert!(visible > 0, "the pole's corners are seen");
    assert!(stripe_points > 0, "the laser hits the pole");
}

#[test]
fn a_single_camera_with_its_laser_is_a_laserline_device() {
    // A triangulation head as the Optics workspace places it: the laser on the camera's body.
    let (mut scene, baked, manifests) = example("laser_ur5e");
    let points = laser_board_points(&scene);
    let cam = scene.cameras[0].clone();
    scene.cameras.truncate(1);
    let rig_se3_cam = cam.parent_se3_self;
    let laser = &mut scene.lasers[0];
    laser.parent_se3_self = rig_se3_cam.inverse() * laser.parent_se3_self;
    laser.parent = etendue_scene::FrameRef::from(cam.id.as_str());
    laser.camera = Some(cam.id.clone());
    let bundle = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE).unwrap();
    let dataset = bundle.dataset.expect("a dataset");
    assert_eq!(dataset.topology, ProblemKind::LaserlineDevice);
    validate(&dataset).expect("calibration-rs accepts it");
    assert!(
        dataset.robot_poses.is_none() && dataset.pose_convention.is_none(),
        "a laserline device's dataset takes no robot poses"
    );
    assert!(
        bundle.robot_poses.is_some(),
        "the robot's poses ride along in robot_poses.json"
    );
    let gt = bundle.gt;
    assert_eq!(gt.cameras.len(), 1);
    assert_eq!(gt.lasers.len(), 1);
    let stripes = gt
        .captures
        .iter()
        .filter(|c| c.views[0].laser_points.iter().any(|s| !s.points.is_empty()))
        .count();
    assert!(stripes > 10, "{stripes} captures see the stripe");
}

#[test]
fn a_covered_target_is_seen_through_its_cover() {
    let (mut scene, baked, manifests) = example("eye_to_hand_ur5e");
    let bare = emit(
        &scene,
        &baked,
        &manifests,
        &chessboard_points(),
        &OPTIONS,
        &NONE,
    )
    .unwrap();
    scene.targets[0].surface = Some(etendue_scene::SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.05,
        specular: None,
        cover: Some(etendue_scene::CoverSpec {
            thickness_m: 0.002,
            refractive_index: 1.5,
            finish: etendue_scene::CoverFinish::Clear,
        }),
    });
    let covered = emit(
        &scene,
        &baked,
        &manifests,
        &chessboard_points(),
        &OPTIONS,
        &NONE,
    )
    .unwrap();
    let cover = covered.gt.target.cover.expect("the cover is recorded");
    assert_eq!(cover.thickness_m(), 0.002);
    // The points stay the pattern's.
    assert_eq!(covered.gt.target.points, bare.gt.target.points);
    let json = serde_json::to_value(&covered.gt.target).unwrap();
    assert_eq!(
        json["cover"],
        serde_json::json!({ "thickness_m": 0.002, "refractive_index": 1.5 })
    );
    let mut shifted = 0;
    for (c, b) in covered.gt.captures.iter().zip(&bare.gt.captures) {
        let target = c.world_se3_target;
        for (v, w) in c.views.iter().zip(&b.views) {
            let camera = scene.cameras.iter().find(|c| c.id == v.camera).unwrap();
            let model = camera.params.build().unwrap();
            let eye = target.inverse() * Point3::from(v.world_se3_camera.translation.vector);
            for (p, q) in v.points.iter().zip(&w.points) {
                let (Some(px), Some(bare_px)) = (p.pixel, q.pixel) else {
                    continue;
                };
                // Each pixel is the projection of where the point's ray leaves the cover.
                let point = covered.gt.target.points[p.point].xyz();
                let exit = target * cover.exit_point(&eye, &point);
                let want = model
                    .project_point_c(&(v.world_se3_camera.inverse() * exit).coords)
                    .unwrap();
                assert!((px[0] - want.x).abs() < 1e-9 && (px[1] - want.y).abs() < 1e-9);
                if (px[0] - bare_px[0]).hypot(px[1] - bare_px[1]) > 0.1 {
                    shifted += 1;
                }
            }
        }
    }
    // A 2 mm cover moves the corners by pixels, not by nothing.
    assert!(shifted > 0);
}
