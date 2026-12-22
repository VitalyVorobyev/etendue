//! The light field (P30 step 1): on a G28.2 cell it is that gate's radiosity, without an
//! enclosure the glare criterion is what it was, and in the white cell the walls light the card
//! and veil its cover.

use std::f64::consts::PI;
use std::path::Path;

use etendue_core::radiometry::mirror::{Options as GlareOptions, View, evaluate};
use etendue_kinematics::{RobotModel, bake};
use etendue_scene::{
    BakedScenario, EnclosureFaces, EnclosureSpec, FrameRef, LightShape, LightSpec, RobotManifest,
    ScenarioSpec, SceneSpec,
};
use etendue_synth::cell::solve_cell;
use etendue_synth::glare;
use etendue_synth::light_field::{self, Camera, Light, Options, WallLight};
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::{
    CameraModel, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};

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

fn models(scene: &SceneSpec) -> Vec<CameraModel> {
    scene
        .cameras
        .iter()
        .map(|c| c.params.build().unwrap())
        .collect()
}

/// The world pose of every frame at the bake's first capture.
fn at_capture(baked: &BakedScenario) -> impl Fn(&str) -> Option<Isometry3<f64>> + '_ {
    let k = baked.capture_indices().next().unwrap();
    move |name: &str| {
        let i = baked.frames.iter().position(|f| f == name)?;
        Some(baked.samples[k].world_se3_frame[i])
    }
}

/// G28.2's cell (`etendue-cli/tests/g28/mod.rs`): closed, 1 m, reflectance `rho`, four cove
/// strips of 6π W together, 30 mm from the walls and 100 mm under the ceiling, facing up.
fn g28_cell(rho: f64) -> SceneSpec {
    let mut scene = SceneSpec::new();
    scene.enclosures.push(EnclosureSpec {
        id: "cell".into(),
        parent: FrameRef::world(),
        parent_se3_self: Isometry3::identity(),
        size_m: [1.0; 3],
        reflectance: rho,
        faces: EnclosureFaces::default(),
    });
    let at = 0.5 - 0.03;
    for (id, x, y, size_m) in [
        ("strip_x_min", -at, 0.0, [0.01, 0.8]),
        ("strip_x_max", at, 0.0, [0.01, 0.8]),
        ("strip_y_min", 0.0, -at, [0.8, 0.01]),
        ("strip_y_max", 0.0, at, [0.8, 0.01]),
    ] {
        scene.lights.push(LightSpec {
            film: None,
            id: id.into(),
            parent: FrameRef::entity("cell"),
            parent_se3_self: Isometry3::translation(x, y, 0.9),
            power_w: 6.0 * PI / 4.0,
            color: [1.0; 3],
            shape: LightShape::Area { size_m },
        });
    }
    scene.validate().unwrap();
    scene
}

fn pinhole() -> CameraModel {
    CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 600.0,
            fy: 600.0,
            cx: 319.5,
            cy: 239.5,
        },
    )
    .build()
    .unwrap()
}

#[test]
fn on_a_g28_2_card_the_light_field_is_that_gates_radiosity() {
    // ρ = 0.56, G28.2's 16 patches a side; the `level` card: 40 mm, at (0.25, 0.2, 0.3) m facing
    // up, seen square on from 0.3 m above.
    let scene = g28_cell(0.56);
    let pose = |name: &str| {
        Some(match name {
            "cell" => Isometry3::identity(),
            _ => scene.lights.iter().find(|l| l.id == name)?.parent_se3_self,
        })
    };
    let cell = solve_cell(&scene, "cell", pose, [16; 3]).unwrap();
    let card = Isometry3::translation(0.25, 0.2, 0.3);
    let rect = [-0.02, -0.02, 0.02, 0.02];
    // A 5 × 5 lattice over the card holds G28.2's five probe points (its centre and 10 mm off it).
    let walls = WallLight::new(&cell, card, rect, 5);
    let solved = |x: f64, y: f64| {
        cell.radiosity
            .irradiance(&(card * Point3::new(x, y, 0.0)), &Vector3::z())
    };
    for (k, (p, e)) in walls.nodes().iter().enumerate() {
        let local = card.inverse() * p;
        let direct = solved(local.x, local.y);
        assert!(
            (e - direct.walls).abs() <= 1e-9,
            "node {k}: {e} vs {direct:?}"
        );
        // The strips face the ceiling: the card has only the walls' light.
        assert_eq!(direct.direct, 0.0);
    }
    let node = |i: usize, j: usize| walls.nodes()[j * 5 + i].1;
    let probes = (node(2, 2) + node(3, 2) + node(1, 2) + node(2, 3) + node(2, 1)) / 5.0;
    // G28.2's record (`docs/measurements/g28_2_enclosure.md`), `level` at ρ = 0.56: 4.94659.
    assert!((probes - 4.94659).abs() < 5e-6, "{probes}");

    let emitters = light_field::emitters(&scene, &pose).unwrap();
    let model = pinhole();
    let camera = Camera {
        id: "cam",
        model: &model,
        resolution: [640, 480],
        world_se3_camera: Isometry3::from_parts(
            Translation3::new(0.25, 0.2, 0.6),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), PI),
        ),
    };
    let pattern = glare::pattern(
        &serde_json::from_str(r#"{"type": "rectangle", "width": 0.04, "height": 0.04}"#).unwrap(),
        card,
    )
    .unwrap();
    let light = Light {
        emitters: &emitters,
        walls: Some(&walls),
        ambient: 0.0,
    };
    let field = light_field::view(
        &camera,
        ("card", &pattern),
        &glare::print(None),
        &light,
        &Options::default(),
    );
    let seen = field.view.unwrap();
    let e = seen.irradiance;
    assert_eq!(e.points, 25);
    let mut exact: Vec<f64> = walls
        .nodes()
        .iter()
        .map(|(p, _)| {
            let l = card.inverse() * p;
            solved(l.x, l.y).total()
        })
        .collect();
    exact.sort_by(f64::total_cmp);
    for (got, want) in [
        (e.total.min, exact[0]),
        (e.total.median, exact[12]),
        (e.total.max, exact[24]),
    ] {
        assert!((got - want).abs() <= 1e-9, "{got} vs {want}");
    }
    assert_eq!(e.direct.max, 0.0);
    assert_eq!(e.walls, e.total);
    // A bare print: no veil, its contrast is its reflectances' ratio.
    assert_eq!(seen.veil.total.max, 0.0);
    assert!((seen.contrast.min / field.contrast_unveiled - 1.0).abs() < 1e-12);
}

#[test]
fn without_an_enclosure_the_glare_view_is_the_criterion_bit_for_bit() {
    let (scene, baked) = example("ringgrid_cover_ur5e");
    let models = models(&scene);
    let pose = at_capture(&baked);
    let (cam, board, ring) = (
        pose("cam").unwrap(),
        pose("board").unwrap(),
        pose("ring_light").unwrap(),
    );
    let mut options = GlareOptions::default();
    options.grid_cols = 48;
    options.irradiance_stride = 1;
    let g = glare::view(
        &scene,
        &models,
        ("cam", cam),
        ("board", board),
        ("ring_light", ring),
        &options,
    )
    .unwrap();
    let in_cell = glare::view_in_cell(
        &scene,
        &models,
        ("cam", cam),
        ("board", board),
        ("ring_light", ring),
        &options,
        None,
    )
    .unwrap();
    let target = &scene.targets[0];
    let criterion = evaluate(
        &View {
            model: &models[0],
            resolution: scene.cameras[0].resolution,
            world_se3_camera: cam,
        },
        &glare::pattern(&target.geometry, board).unwrap(),
        &glare::print(target.surface.as_ref()),
        &glare::emitter(&scene.lights[0], ring).unwrap(),
        &options,
    );
    assert_eq!(g, criterion);
    assert_eq!(in_cell, criterion);
    assert!(g.visible_area_m2 > 0.0);

    // The light field of the one light, sampled on the same grid, gives the criterion's contrast.
    let report = light_field::views(
        &scene,
        &models,
        &pose,
        None,
        &Options {
            grid_cols: 48,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(report.enclosure, None);
    assert!(report.left_out.lights.is_empty() && report.left_out.unbounced.is_empty());
    let field = &report.views[0];
    let seen = field.view.unwrap();
    assert_eq!(seen.irradiance.walls.max, 0.0);
    assert_eq!(seen.veil.walls.max, 0.0);
    assert!(seen.irradiance.direct.min > 0.0);
    assert_eq!(field.contrast_unveiled, g.contrast_unveiled);
    let (got, want) = (seen.contrast.min, g.contrast_min.unwrap());
    assert!((got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
    let (got, want) = (seen.contrast.median, g.contrast_median.unwrap());
    assert!((got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
}

#[test]
fn in_the_white_cell_the_walls_light_the_card_and_veil_its_cover() {
    let (scene, baked) = example("white_cell_ur5e");
    let models = models(&scene);
    let pose = at_capture(&baked);
    let cell = solve_cell(&scene, "cell", &pose, [6; 3]).unwrap();
    let open = light_field::views(&scene, &models, &pose, None, &Options::default()).unwrap();
    let report =
        light_field::views(&scene, &models, &pose, Some(&cell), &Options::default()).unwrap();
    assert_eq!(report.enclosure.as_deref(), Some("cell"));
    let (open, walled) = (open.views[0].view.unwrap(), report.views[0].view.unwrap());
    // The strips face the ceiling: no direct light on the card; the walls give all of it.
    assert_eq!(walled.irradiance.direct.max, 0.0);
    assert_eq!(open.irradiance.total.max, 0.0);
    assert!(walled.irradiance.walls.min > 0.0);
    assert!(walled.white.min > 0.0 && walled.veil.walls.min > 0.0);
    // The walls' veil lowers the contrast from the print's own.
    assert!(walled.contrast.max < report.views[0].contrast_unveiled);
    assert_eq!(open.contrast.min, report.views[0].contrast_unveiled);

    // The glare criterion with the walls in tier 3 reads the same contrast where the strip it
    // is taken for is not mirrored (the grids differ: within a percent).
    let (cam, card) = (pose("cam").unwrap(), pose("card").unwrap());
    let strip = pose("strip_x_min").unwrap();
    let args = (("cam", cam), ("card", card), ("strip_x_min", strip));
    let options = GlareOptions::default();
    let bare = glare::view(&scene, &models, args.0, args.1, args.2, &options).unwrap();
    let g = glare::view_in_cell(
        &scene,
        &models,
        args.0,
        args.1,
        args.2,
        &options,
        Some(&cell),
    )
    .unwrap();
    assert_eq!(bare.contrast_min, Some(bare.contrast_unveiled));
    let c = g.contrast_min.unwrap();
    assert!(c < bare.contrast_unveiled);
    if g.tiers.dark_field {
        assert!(
            (c / walled.contrast.min - 1.0).abs() < 1e-2,
            "{c} vs {walled:?}"
        );
    }
}
