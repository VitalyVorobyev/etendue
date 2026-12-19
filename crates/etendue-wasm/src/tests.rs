//! The session's tests: loading, baking, projection, the remap and the robot answers.

use super::*;

const SCENE: &str = include_str!("../../../examples/eye_in_hand_ur5e/scene.json");
const SCENARIO: &str = include_str!("../../../examples/eye_in_hand_ur5e/scenario.json");
const MANIFEST: &str = include_str!("../../../assets/robots/ur5e/robot.json");
const URDF: &str = include_str!("../../../assets/robots/ur5e/robot.urdf");

pub(crate) fn robots_json(id: &str) -> String {
    format!(
        r#"[{{"id": {}, "manifest": {MANIFEST}, "urdf": {}}}]"#,
        serde_json::to_string(id).unwrap(),
        serde_json::to_string(URDF).unwrap()
    )
}

fn session() -> Session {
    Session::load(SCENE, &robots_json("ur5e")).expect("example scene loads")
}

#[test]
fn bake_matches_the_kinematics_crate() {
    let s = session();
    let baked = s.bake(SCENARIO).unwrap();
    let scenario: ScenarioSpec = serde_json::from_str(SCENARIO).unwrap();
    let direct = etendue_kinematics::bake(s.scene(), &scenario, &s.robots).unwrap();
    assert_eq!(
        serde_json::to_string(&baked).unwrap(),
        serde_json::to_string(&direct).unwrap()
    );
    assert!(baked.capture_indices().count() > 0);
}

#[test]
fn empty_scenario_bakes_the_rest_pose() {
    let baked = session()
        .bake(r#"{"version": 1, "dt": 0.01, "steps": []}"#)
        .unwrap();
    assert_eq!(baked.samples.len(), 1);
    assert_eq!(baked.frames[0], "world");
}

#[test]
fn projects_through_the_baked_camera_pose() {
    let s = session();
    let baked = s.bake(SCENARIO).unwrap();
    let k = baked.capture_indices().next().unwrap();
    let cam = baked.frames.iter().position(|f| f == "cam_left").unwrap();
    let world_se3_camera = baked.samples[k].world_se3_frame[cam];
    // A point 0.4 m straight ahead lands on the principal point.
    let ahead = world_se3_camera * Point3::new(0.0, 0.0, 0.4);
    let uv = s
        .project_points("cam_left", &world_se3_camera, &[ahead.x, ahead.y, ahead.z])
        .unwrap();
    let cx = 640.0;
    let cy = 512.0;
    assert!(
        (uv[0] - cx).abs() < 1e-6 && (uv[1] - cy).abs() < 1e-6,
        "{uv:?}"
    );
    // The camera's own centre cannot be imaged.
    let o = world_se3_camera.translation.vector;
    let uv = s
        .project_points("cam_left", &world_se3_camera, &[o.x, o.y, o.z])
        .unwrap();
    assert!(uv[0].is_nan() && uv[1].is_nan());
}

#[test]
fn backprojection_inverts_projection() {
    let s = session();
    let uv = [0.0, 0.0, 1280.0, 1024.0, 640.0, 512.0, 100.5, 900.25];
    let rays = s.backproject_pixels("cam_left", &uv).unwrap();
    assert_eq!(rays.len(), 12);
    let back = s
        .project_points("cam_left", &Isometry3::identity(), &rays)
        .unwrap();
    for (a, b) in uv.iter().zip(&back) {
        assert!((a - b).abs() < 1e-6, "{uv:?} vs {back:?}");
    }
    assert!(matches!(
        s.backproject_pixels("cam_left", &[1.0]),
        Err(Error::Input(_))
    ));
}

#[test]
fn target_extent_comes_from_the_scene() {
    let s = session();
    let id = &s.scene().targets[0].id;
    // The example's 9×6 chessboard with 25 mm squares: 10 × 7 squares.
    assert_eq!(
        s.target_extent(id).unwrap(),
        Some([10.0 * 0.025, 7.0 * 0.025])
    );
    assert!(matches!(s.target_extent("nope"), Err(Error::Input(_))));
}

#[test]
fn remap_covers_the_camera() {
    let s = session();
    let (canonical, lut) = s
        .remap("cam_left", &CanonicalSpec::default(), PixelCentre::Integer)
        .unwrap();
    assert_eq!((lut.width, lut.height), (1280, 1024));
    assert!(canonical.resolution[0] >= 1280 && canonical.resolution[1] >= 1024);
    assert!(lut.data.iter().all(|v| v.is_finite()));
    assert!(matches!(
        s.remap("nope", &CanonicalSpec::default(), PixelCentre::Integer),
        Err(Error::Input(_))
    ));
}

#[test]
fn update_scene_keeps_robots_and_rejects_bad_edits() {
    let mut s = session();
    let mut scene: serde_json::Value = serde_json::from_str(SCENE).unwrap();
    scene["cameras"][0]["resolution"] = serde_json::json!([640, 512]);
    s.update_scene(&scene.to_string()).unwrap();
    assert_eq!(s.scene().cameras[0].resolution, [640, 512]);
    assert!(s.bake(SCENARIO).is_ok());

    // An invalid edit leaves the session as it was.
    let mut bad = scene.clone();
    bad["cameras"][0]["parent"] = serde_json::json!("nowhere");
    assert!(matches!(
        s.update_scene(&bad.to_string()),
        Err(Error::Invalid { .. })
    ));
    assert_eq!(s.scene().cameras[0].resolution, [640, 512]);

    // Robots cannot be added by an edit.
    let mut more = scene.clone();
    let mut robot = more["robots"][0].clone();
    robot["id"] = serde_json::json!("other");
    more["robots"].as_array_mut().unwrap().push(robot);
    assert!(matches!(
        s.update_scene(&more.to_string()),
        Err(Error::Input(m)) if m.contains("other")
    ));
    assert_eq!(s.robots.len(), 1);
}

#[test]
fn exports_and_report_come_from_the_same_bake() {
    let s = session();
    let report = s.motion_report(SCENARIO).unwrap();
    assert_eq!(report.captures, 10);
    let csv = s.export_captures(SCENARIO, "ur5e", "csv").unwrap();
    assert_eq!(csv.lines().count(), 11);
    assert!(csv.starts_with("capture,t,x,y,z,qx,qy,qz,qw,rx,ry,rz,shoulder_pan_joint"));
    let trajectory = s.export_trajectory(SCENARIO, "ur5e").unwrap();
    let baked = s.bake(SCENARIO).unwrap();
    assert_eq!(trajectory.lines().count(), baked.samples.len() + 1);
    assert!(matches!(
        s.export_captures(SCENARIO, "ur5e", "xml"),
        Err(Error::Input(_))
    ));
    assert!(matches!(
        s.export_trajectory(SCENARIO, "nope"),
        Err(Error::Input(_))
    ));
    let resolved = s.resolve(SCENARIO).unwrap();
    assert!(
        resolved
            .steps
            .iter()
            .all(|st| !matches!(st, etendue_scene::Step::PtpPose { q: None, .. }))
    );
}

#[test]
fn rig_layouts_expand_or_report_their_problems() {
    let layout = serde_json::json!({
        "count": 3, "radius_m": 0.08, "working_distance_m": 0.4,
        "camera": {"params": serde_json::from_str::<serde_json::Value>(SCENE).unwrap()["cameras"][0]["params"],
                   "resolution": [1280, 1024]},
        "lasers": {"radius_m": 0.02, "fan_half_angle": 0.3, "fan_length": 1.0,
                   "wavelength_nm": 660.0, "beam_waist_m": 0.0005}
    });
    let rig = expand_rig(&layout.to_string(), "head").unwrap();
    assert_eq!(rig.cameras.len(), 3);
    assert_eq!(rig.lasers[2].camera.as_deref(), Some("head_cam2"));
    let mut bad = layout;
    bad["radius_m"] = serde_json::json!(0.0);
    assert!(matches!(
        expand_rig(&bad.to_string(), "head"),
        Err(Error::Invalid { .. })
    ));
}

#[test]
fn targets_have_meshes_and_projected_points() {
    let s = session();
    let id = s.scene().targets[0].id.clone();
    let mesh = s.target_mesh(&id).unwrap();
    assert_eq!(mesh.triangles.len(), mesh.dark.len());
    assert_eq!(s.target_points(&id).unwrap().len(), 54);
    let baked = s.bake(SCENARIO).unwrap();
    let k = baked.capture_indices().next().unwrap();
    let at = |f: &str| {
        baked.samples[k].world_se3_frame[baked.frames.iter().position(|x| x == f).unwrap()]
    };
    let uv = s
        .project_target("cam_left", &at("cam_left"), &id, &at(&id))
        .unwrap();
    assert_eq!(uv.len(), 108);
    let seen: Vec<&[f64]> = uv.chunks(2).filter(|p| p[0].is_finite()).collect();
    assert!(!seen.is_empty(), "the board is in view at a capture");
    assert!(
        seen.iter()
            .all(|p| (-0.5..=1279.5).contains(&p[0]) && (-0.5..=1023.5).contains(&p[1])),
        "what is seen lands in the image"
    );
    let periods: serde_json::Value = serde_json::from_str(&pole_circumferences()).unwrap();
    assert!(
        periods
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["squares"] == 12)
    );
}

#[test]
fn poses_are_generated_around_the_board() {
    let s = session();
    let spec = r#"{"type": "sphere", "robot": "ur5e", "look": "rig", "target": "board",
        "radii_m": [0.5], "theta": {"min_rad": 0.2, "max_rad": 0.5, "steps": 2},
        "phi": {"min_rad": 0.0, "max_rad": 6.283185307179586, "steps": 6}}"#;
    let generated = s.generate_poses(spec, 0.01).unwrap();
    assert_eq!(generated.candidates.len(), 12);
    let text = serde_json::to_string(&generated.scenario).unwrap();
    assert!(s.bake(&text).is_ok(), "the generated scenario bakes");
    assert!(matches!(
        s.generate_poses(r#"{"type": "sphere"}"#, 0.01),
        Err(Error::Parse { .. })
    ));
}

#[test]
fn poses_are_planned_by_the_system_sigma() {
    // The closed-loop example keeps its generator spec in its scenario (G18.1's cell).
    let s = Session::load(
        include_str!("../../../examples/closed_loop_ur5e/scene.json"),
        &robots_json("ur5e"),
    )
    .unwrap();
    let scenario: serde_json::Value = serde_json::from_str(include_str!(
        "../../../examples/closed_loop_ur5e/scenario.json"
    ))
    .unwrap();
    let spec = &scenario["generator"].to_string();
    let planned = s.plan_poses(spec, r#"{"budget": 4}"#, 0.01).unwrap();
    assert_eq!(planned.chosen.len(), 4);
    assert_eq!(planned.sigma_mm.len(), 4);
    assert_eq!(planned.grid_sigma_curve_mm.len(), 4);
    assert_eq!(planned.grid_sigma_curve_mm[3], Some(planned.grid_sigma_mm));
    assert!(planned.sigma_mm[3] <= planned.grid_sigma_mm);
    // A smaller budget picks the first of a larger one's picks.
    let fewer = s.plan_poses(spec, r#"{"budget": 2}"#, 0.01).unwrap();
    assert_eq!(fewer.chosen, planned.chosen[..2]);
    let text = serde_json::to_string(&planned.scenario).unwrap();
    assert!(s.bake(&text).is_ok(), "the planned scenario bakes");
    assert!(matches!(
        s.plan_poses(spec, r#"{"budget": 0}"#, 0.01),
        Err(Error::Input(_))
    ));
    assert!(matches!(
        s.plan_poses(spec, "{}", 0.01),
        Err(Error::Parse { .. })
    ));
}

#[test]
fn wire_pose_round_trips_through_serde_order() {
    let iso: Isometry3<f64> = serde_json::from_str(
        r#"{"rotation": [0.1, -0.2, 0.3, 0.9273618495495703], "translation": [1.0, 2.0, 3.0]}"#,
    )
    .unwrap();
    let wire = iso3_from_wire(&[0.1, -0.2, 0.3, 0.9273618495495703, 1.0, 2.0, 3.0]).unwrap();
    assert_eq!(iso, wire);
    assert!(matches!(iso3_from_wire(&[0.0; 6]), Err(Error::Input(_))));
}

#[test]
fn reports_structured_errors() {
    assert!(matches!(
        Session::load("{", "[]"),
        Err(Error::Parse { what: "scene", .. })
    ));
    assert!(matches!(
        Session::load(SCENE, "[]"),
        Err(Error::Input(m)) if m.contains("ur5e")
    ));
    assert!(matches!(
        Session::load(SCENE, &robots_json("other")),
        Err(Error::Input(_))
    ));
    let bad_version = SCENE.replacen("\"version\": 1", "\"version\": 2", 1);
    let Err(Error::Invalid { what, issues }) =
        Session::load(&bad_version, &robots_json("ur5e"))
    else {
        panic!("expected a validation error");
    };
    assert_eq!(what, "scene");
    assert_eq!(issues[0].path, "version");
    let s = session();
    assert!(matches!(
        s.project_points("nope", &Isometry3::identity(), &[0.0, 0.0, 1.0]),
        Err(Error::Input(_))
    ));
    assert!(matches!(
        s.project_points("cam_left", &Isometry3::identity(), &[0.0, 0.0]),
        Err(Error::Input(_))
    ));
}
