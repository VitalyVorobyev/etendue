//! A laser line on a covered target in the ground truth (`etendue_synth::dataset::emit`,
//! `etendue_synth::laser_cover`): on the top face of an anti-glare cover, on the pattern under a
//! clear one.

use std::path::Path;

use etendue_core::laser::cover::laser_entry_point;
use etendue_kinematics::{RobotModel, bake};
use etendue_scene::{CoverFinish, LaserScatter, RobotManifest, ScenarioSpec, SceneSpec};
use etendue_synth::PixelCentre;
use etendue_synth::dataset::{EmitOptions, GroundTruth, emit};
use etendue_synth::gt::{BoardPoint, VisibilitySpec};
use etendue_synth::occlusion::Occluders;
use nalgebra::{Point3, Vector3};

const ANTI_GLARE: CoverFinish = CoverFinish::AntiGlare { lobe_fwhm_rad: 0.2 };

fn read(path: &str) -> String {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn example(name: &str) -> (SceneSpec, etendue_scene::BakedScenario, Vec<RobotManifest>) {
    let scene: SceneSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scene.json"))).unwrap();
    let scenario: ScenarioSpec =
        serde_json::from_str(&read(&format!("examples/{name}/scenario.json"))).unwrap();
    let manifest: RobotManifest =
        serde_json::from_str(&read("assets/robots/ur5e/robot.json")).unwrap();
    let model =
        RobotModel::from_urdf_str(&read("assets/robots/ur5e/robot.urdf"), &manifest).unwrap();
    let baked = bake(&scene, &scenario, &[model]).unwrap();
    (scene, baked, vec![manifest])
}

const NONE: Occluders = Occluders::none();

const OPTIONS: EmitOptions = EmitOptions {
    visibility: VisibilitySpec { margin_px: 2.0 },
    pixel_centre: PixelCentre::Integer,
    laser_spacing_m: 1e-3,
};

/// The laser example's board points, from its layout.
fn laser_board_points(scene: &SceneSpec) -> Vec<BoardPoint> {
    etendue_synth::board::layout(&scene.targets[0].geometry)
        .unwrap()
        .unwrap()
        .points
}

fn truth(finish: CoverFinish) -> (SceneSpec, GroundTruth) {
    let (scene, baked, manifests) = covered(finish);
    let points = laser_board_points(&scene);
    let gt = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE)
        .unwrap()
        .gt;
    (scene, gt)
}

/// `laser_ur5e` with a 2 mm cover of `finish` over its target.
fn covered(finish: CoverFinish) -> (SceneSpec, etendue_scene::BakedScenario, Vec<RobotManifest>) {
    let (mut scene, baked, manifests) = example("laser_ur5e");
    scene.targets[0].surface = Some(etendue_scene::SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.05,
        specular: None,
        cover: Some(etendue_scene::CoverSpec {
            thickness_m: 0.002,
            refractive_index: 1.5,
            finish,
            laser_scatter: None,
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
    let (scene, baked, manifests) = covered(ANTI_GLARE);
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
    let (covered, baked, manifests) = covered(ANTI_GLARE);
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
    let (scene, baked, _) = covered(ANTI_GLARE);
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

/// Under a clear cover the line scatters on the pattern: every stripe point is on `z = 0`, the
/// light that reached it entered the cover on the laser's true plane, and each camera sees it
/// where its refracted ray leaves the glass, as it sees the pattern's own points. The pixels
/// differ from the top-face model's.
#[test]
fn a_laser_stripe_under_a_clear_cover_lies_on_the_pattern() {
    let (scene, gt) = truth(CoverFinish::Clear);
    let (_, on_top) = truth(ANTI_GLARE);
    assert_eq!(gt.target.laser_scatter, Some(LaserScatter::Pattern));
    assert_eq!(on_top.target.laser_scatter, Some(LaserScatter::CoverTop));
    let cover = gt.target.cover.expect("the ground truth states the cover");
    let [laser] = gt.lasers.as_slice() else {
        panic!("one laser expected");
    };
    assert_eq!(laser.camera_apexes.len(), scene.cameras.len());

    let (mut seen_points, mut worst_px) = (0, 0.0_f64);
    for (c, top) in gt.captures.iter().zip(&on_top.captures) {
        let [stripe] = c.laser_stripes.as_slice() else {
            panic!("{}: one stripe expected", c.id);
        };
        assert!(stripe.points.len() > 100, "{}: stripe", c.id);
        assert_eq!(stripe.width_m.len(), stripe.points.len());
        assert!(stripe.points.iter().all(|p| p.xyz().z == 0.0));
        for (k, view) in c.views.iter().enumerate() {
            let camera = scene.cameras.iter().find(|x| x.id == view.camera).unwrap();
            let model = camera.params.build().unwrap();
            let plane = &laser.camera_planes[k];
            assert_eq!(plane.frame, view.camera);
            let n = Vector3::from(plane.normal);
            let target_se3_camera = c.world_se3_target.inverse() * view.world_se3_camera;
            let eye = target_se3_camera * Point3::origin();
            let apex = target_se3_camera * Point3::from(laser.camera_apexes[k]);
            // The apex is on the plane.
            assert!((n.dot(&Vector3::from(laser.camera_apexes[k])) + plane.distance).abs() < 1e-12);
            let [seen] = view.laser_points.as_slice() else {
                panic!("one stripe view expected");
            };
            for p in seen.points.iter().filter(|p| p.visible()) {
                let pattern = stripe.points[p.point].xyz();
                // Where the light entered the cover: on the laser's true plane.
                let entry =
                    target_se3_camera.inverse() * laser_entry_point(&cover, &apex, &pattern);
                assert!(
                    (n.dot(&entry.coords) + plane.distance).abs() < 1e-12,
                    "{}: the entry point is {} m off the plane",
                    c.id,
                    n.dot(&entry.coords) + plane.distance
                );
                // The pattern point itself is under the plane's continuation, not on it.
                let direct = target_se3_camera.inverse() * pattern;
                assert!((n.dot(&direct.coords) + plane.distance).abs() > 1e-5);
                // Seen where its refracted ray leaves the cover.
                let exit = target_se3_camera.inverse() * cover.exit_point(&eye, &pattern);
                let px = model.project_point_c(&exit.coords).unwrap();
                let [u, v] = p.pixel.unwrap();
                assert!((px.x - u).abs() < 1e-9 && (px.y - v).abs() < 1e-9);
                seen_points += 1;
            }
            // Against the top-face model of the same capture: the line is somewhere else.
            let line = |g: &etendue_synth::dataset::GtView| {
                let pts: Vec<[f64; 2]> = g.laser_points[0]
                    .points
                    .iter()
                    .filter(|p| p.visible())
                    .filter_map(|p| p.pixel)
                    .collect();
                pts
            };
            let (a, b) = (line(view), line(&top.views[k]));
            if let (Some(p), true) = (a.get(a.len() / 2), b.len() > 2) {
                // Distance of the middle point from the other line (its end-to-end chord).
                let (s, e) = (b[0], b[b.len() - 1]);
                let (dx, dy) = (e[0] - s[0], e[1] - s[1]);
                let off = ((p[0] - s[0]) * dy - (p[1] - s[1]) * dx).abs() / dx.hypot(dy);
                worst_px = worst_px.max(off);
            }
        }
    }
    assert!(seen_points > 1000, "{seen_points} stripe points seen");
    assert!(worst_px > 0.2, "the models differ by up to {worst_px} px");
}

/// The cover's stated `laser_scatter` overrides what its finish implies.
#[test]
fn a_stated_scatter_overrides_the_finish() {
    let (mut scene, baked, manifests) = covered(CoverFinish::Clear);
    let cover = scene.targets[0]
        .surface
        .as_mut()
        .unwrap()
        .cover
        .as_mut()
        .unwrap();
    cover.laser_scatter = Some(LaserScatter::CoverTop);
    let points = laser_board_points(&scene);
    let gt = emit(&scene, &baked, &manifests, &points, &OPTIONS, &NONE)
        .unwrap()
        .gt;
    assert_eq!(gt.target.laser_scatter, Some(LaserScatter::CoverTop));
    let stripe = &gt.captures[0].laser_stripes[0];
    assert!(stripe.points.iter().all(|p| p.xyz().z == 0.002));
}
