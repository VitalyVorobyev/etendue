//! The white cell (P28): the example scene's render job, its radiosity model, and what the glare
//! criterion says of it. No renderer.

use std::path::Path;

use etendue_core::radiometry::mirror::Options;
use etendue_core::radiometry::radiosity::Face;
use etendue_kinematics::{RobotModel, bake};
use etendue_scene::{BakedScenario, RobotManifest, ScenarioSpec, SceneSpec};
use etendue_synth::cell::solve_cell;
use etendue_synth::job::{JobMesh, RenderSettings, build_job};
use etendue_synth::ringgrid::TargetPrints;
use etendue_synth::{CanonicalCamera, PixelCentre};
use nalgebra::{Point3, Vector3};
use serde_json::json;

fn read(path: &str) -> String {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn example(name: &str) -> (SceneSpec, BakedScenario) {
    let scene: SceneSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scene.json"))).unwrap();
    scene.validate().unwrap();
    let scenario: ScenarioSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scenario.json"))).unwrap();
    let manifest: RobotManifest =
        serde_json::from_str(&read("assets/robots/ur5e/robot.json")).unwrap();
    let model =
        RobotModel::from_urdf_str(&read("assets/robots/ur5e/robot.urdf"), &manifest).unwrap();
    let baked = bake(&scene, &scenario, &[model]).unwrap();
    (scene, baked)
}

fn job_of(scene: &SceneSpec, baked: &BakedScenario, meshes: Vec<JobMesh>) -> serde_json::Value {
    let canonical = CanonicalCamera::pinhole(1000.0, [64, 48], PixelCentre::Integer);
    let camera = scene.cameras[0].id.as_str();
    let photometric = RenderSettings {
        photometric: true,
        ..RenderSettings::default()
    }
    .lit_by(scene, None);
    let job = build_job(
        scene,
        baked,
        meshes,
        &TargetPrints::new(),
        &[(camera, &canonical)],
        photometric,
    )
    .unwrap();
    serde_json::to_value(&job).unwrap()
}

fn mesh(reflectance: Option<f64>) -> JobMesh {
    JobMesh {
        id: "ur5e/base_link".into(),
        frame: "ur5e/base_link".into(),
        path: "/base.glb".into(),
        pass_index: 100,
        reflectance,
    }
}

#[test]
fn a_scene_without_an_enclosure_renders_the_job_it_did_before() {
    let (scene, baked) = example("eye_in_hand_ur5e");
    assert!(scene.enclosures.is_empty());
    let job = job_of(&scene, &baked, vec![mesh(None)]);
    // The job's keys, its render block and a mesh are those written before the enclosure: no
    // `enclosures`, no `diffuse_bounces`, no `reflectance`.
    let keys: Vec<&str> = job
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "cameras", "lights", "meshes", "render", "shots", "targets", "version"
        ]
    );
    assert_eq!(job["version"], 5);
    assert_eq!(
        job["render"],
        json!({
            "samples": 64, "seed": 0, "device": "gpu", "ambient": 0.0,
            "clip": [0.01, 50.0], "photometric": true
        })
    );
    assert_eq!(
        job["meshes"][0],
        json!({"id": "ur5e/base_link", "frame": "ur5e/base_link", "path": "/base.glb", "pass_index": 100})
    );
}

#[test]
fn the_white_cells_job_has_its_walls_and_the_bounces_they_need() {
    let (scene, baked) = example("white_cell_ur5e");
    let job = job_of(&scene, &baked, vec![mesh(Some(0.3))]);
    assert_eq!(
        job["enclosures"],
        json!([{
            "id": "cell", "frame": "cell", "size_m": [1.0, 1.0, 1.0],
            "reflectance": [0.9, 0.9, 0.9, 0.9, 0.2, 0.9]
        }])
    );
    // ρ = 0.9: the 87 bounces that leave 1e-4 of the walls' light.
    assert_eq!(job["render"]["diffuse_bounces"], 87);
    assert_eq!(job["meshes"][0]["reflectance"], 0.3);
    // The cell is posed at every shot, as the strips that hang in it are.
    let poses = &job["shots"][0]["poses"];
    assert_eq!(poses["cell"][3], 0.3);
    assert_eq!(poses["cell"][7], 0.1);
    assert_eq!(poses["strip_x_min"][3], 0.3 - 0.47);
    assert_eq!(poses["strip_x_min"][11], 0.9);
    assert_eq!(job["lights"].as_array().unwrap().len(), 4);
    assert_eq!(job["lights"][0]["shape"]["type"], "area");
    // An open face is written as null.
    let mut open = scene.clone();
    open.enclosures[0].faces.y_max = Some(etendue_scene::EnclosureFace::Open);
    let job = job_of(&open, &baked, Vec::new());
    assert_eq!(job["enclosures"][0]["reflectance"][3], json!(null));
}

#[test]
fn the_white_cells_light_by_radiosity() {
    let (scene, baked) = example("white_cell_ur5e");
    let k = baked.capture_indices().next().unwrap();
    let pose = |name: &str| {
        let i = baked.frames.iter().position(|f| f == name)?;
        Some(baked.samples[k].world_se3_frame[i])
    };
    let cell = solve_cell(&scene, "cell", pose, [6; 3]).unwrap();
    assert_eq!(cell.strips.len(), 4);
    assert!(cell.left_out.is_empty());
    let solved = &cell.radiosity;
    assert!((solved.emitted_w() - 4.0).abs() < 1e-12);
    // What the strips emit lands on the walls (the quadrature of the direct light), and what
    // lands is absorbed (the solve).
    assert!(
        solved.direct_balance().abs() < 5e-4,
        "{}",
        solved.direct_balance()
    );
    let received = solved.emitted_w() * (1.0 + solved.direct_balance());
    assert!((solved.absorbed_w() / received - 1.0).abs() < 1e-9);
    // The card lies on the floor, lit only by the walls: the strips face the ceiling.
    let card = cell.world_se3_cell.inverse() * pose("card").unwrap() * Point3::new(0.0, 0.0, 1e-3);
    let on_card = solved.irradiance(&card, &Vector3::z());
    assert_eq!(on_card.direct, 0.0);
    // Between the irradiance under the darkest and under the brightest wall, π L.
    let wall = |face: Face, iu: usize, iv: usize| solved.radiance(solved.index(face, iu, iv));
    let (dim, bright) = (wall(Face::Floor, 3, 3), wall(Face::Ceiling, 0, 3));
    let pi = std::f64::consts::PI;
    assert!(
        pi * dim < on_card.walls && on_card.walls < pi * bright,
        "{dim} {on_card:?} {bright}"
    );
    // A ray up from the card ends on the ceiling.
    let up = solved.seen(&card, &Vector3::z()).unwrap();
    assert!(up.radiance() > wall(Face::XMin, 3, 0));

    // A light the model cannot hold is named, not dropped silently.
    let mut spot = scene.clone();
    spot.lights[0].shape = etendue_scene::LightShape::Point { radius_m: 0.0 };
    let cell = solve_cell(&spot, "cell", pose, [2; 3]).unwrap();
    assert_eq!(cell.left_out, ["strip_x_min"]);
    assert!(solve_cell(&scene, "room", pose, [2; 3]).is_err());
}

#[test]
fn the_glare_criterion_says_it_does_not_judge_an_enclosure() {
    let (scene, baked) = example("white_cell_ur5e");
    let models: Vec<_> = scene
        .cameras
        .iter()
        .map(|c| c.params.build().unwrap())
        .collect();
    let report =
        etendue_synth::glare::scenario(&scene, &models, &baked, &Options::default(), false)
            .unwrap();
    assert!(
        report.note.contains("the enclosure is not judged"),
        "{}",
        report.note
    );
    let (open, baked) = example("ringgrid_cover_ur5e");
    let models: Vec<_> = open
        .cameras
        .iter()
        .map(|c| c.params.build().unwrap())
        .collect();
    let report =
        etendue_synth::glare::scenario(&open, &models, &baked, &Options::default(), false).unwrap();
    assert_eq!(report.note, etendue_synth::glare::NOTE);
}
