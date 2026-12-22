use etendue_core::radiometry::radiosity::{BoxCavity, RectEmitter};
use etendue_scene::{FrameRef, LightShape, LightSpec};

use super::*;
use crate::cell::CellSetup;

/// A closed 1 m box of reflectance 0.8, one upward strip near a wall, solved on 4 patches a side.
fn cell() -> CellLight {
    CellSetup {
        enclosure: "cell".into(),
        world_se3_cell: Isometry3::translation(1.0, 0.0, 0.0),
        cavity: BoxCavity::closed([1.0; 3], 0.8),
        emitters: vec![RectEmitter::of_power(
            Isometry3::translation(0.45, 0.0, 0.8),
            [0.01, 0.8],
            2.0,
        )],
        strips: vec!["strip".into()],
        left_out: Vec::new(),
        divisions: [4; 3],
    }
    .solve()
    .unwrap()
}

#[test]
fn a_spread_is_the_least_the_median_and_the_most() {
    assert_eq!(Spread::of(&mut []), None);
    let s = Spread::of(&mut [3.0, 1.0, 2.0, 5.0]).unwrap();
    assert_eq!((s.min, s.median, s.max), (1.0, 3.0, 5.0));
}

#[test]
fn the_walls_are_exact_on_the_lattice_and_smooth_between() {
    let cell = cell();
    let target = Isometry3::translation(1.1, 0.05, 0.3);
    let walls = WallLight::new(&cell, target, [-0.1, -0.1, 0.1, 0.1], 3);
    assert_eq!(walls.nodes().len(), 9);
    for (p, e) in walls.nodes() {
        assert_eq!(walls.interpolated(p), *e);
        assert_eq!(walls.at(p, &Vector3::z()), *e);
        assert!(*e > 0.0);
    }
    // Between nodes: within the nodes' range, close to the exact value.
    let p = target * Point3::new(0.05, -0.03, 0.0);
    let (lo, hi) = walls
        .nodes()
        .iter()
        .fold((f64::MAX, 0.0_f64), |(a, b), (_, e)| (a.min(*e), b.max(*e)));
    let (got, exact) = (walls.interpolated(&p), walls.at(&p, &Vector3::z()));
    assert!((lo..=hi).contains(&got), "{got}");
    assert!((got / exact - 1.0).abs() < 0.02, "{got} vs {exact}");
    // Outside the box (the cell is at x = 1 m in the world): nothing from the walls.
    let outside = Point3::new(0.2, 0.0, 0.3);
    assert_eq!(walls.at(&outside, &Vector3::z()), 0.0);
    assert_eq!(walls.seen(&outside, &Vector3::z()), 0.0);
    // Looking up from the target: the ceiling, lit by the strip.
    let up = walls.seen(&(target * Point3::origin()), &Vector3::z());
    assert!(up > 0.0);
}

#[test]
fn the_lights_it_does_not_take_are_named() {
    let light = |id: &str, shape: LightShape| LightSpec {
        film: None,
        id: id.into(),
        parent: FrameRef::world(),
        parent_se3_self: Isometry3::identity(),
        power_w: 1.0,
        color: [1.0; 3],
        shape,
    };
    let mut scene = SceneSpec::new();
    scene.lights = vec![
        light(
            "strip",
            LightShape::Area {
                size_m: [0.01, 0.5],
            },
        ),
        light(
            "ring",
            LightShape::Annulus {
                inner_radius_m: 0.05,
                outer_radius_m: 0.2,
                edge_taper: None,
            },
        ),
        light("bulb", LightShape::Point { radius_m: 0.0 }),
    ];
    assert_eq!(
        left_out(&scene, None),
        LeftOut {
            lights: vec!["bulb".into()],
            unbounced: Vec::new()
        }
    );
    let mut solved = cell();
    solved.left_out = vec!["ring".into(), "bulb".into()];
    assert_eq!(
        left_out(&scene, Some(&solved)),
        LeftOut {
            lights: vec!["bulb".into()],
            unbounced: vec!["ring".into()]
        }
    );
    let identity = |_: &str| Some(Isometry3::identity());
    assert_eq!(emitters(&scene, &identity).unwrap().len(), 2);
    assert!(emitters(&scene, &|_: &str| None).is_err());
}

#[test]
fn a_card_on_the_floor_takes_nothing_from_the_floor() {
    let cell = cell();
    // The cell's floor is the world's z = 0; a card lying on it and one a hair above.
    let on = Isometry3::translation(1.1, 0.05, 0.0);
    let above = Isometry3::translation(1.1, 0.05, 1e-6);
    let walls = |pose: Isometry3<f64>| WallLight::new(&cell, pose, [-0.1, -0.1, 0.1, 0.1], 2);
    let (on, above) = (walls(on), walls(above));
    for ((_, a), (_, b)) in on.nodes().iter().zip(above.nodes()) {
        assert!((a / b - 1.0).abs() < 1e-4, "{a} vs {b}");
    }
}
