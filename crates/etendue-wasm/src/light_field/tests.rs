//! The light field in the session: the solve kept until its set-up changes, the walls counted
//! only when it is the scene's, and the glare criterion without an enclosure as it was.

use super::*;
use crate::tests::robots_json;
use etendue_core::radiometry::mirror::Options as GlareOptions;

const WHITE: &str = include_str!("../../../../examples/white_cell_ur5e/scene.json");
const WHITE_SCENARIO: &str = include_str!("../../../../examples/white_cell_ur5e/scenario.json");
const COVER: &str = include_str!("../../../../examples/ringgrid_cover_ur5e/scene.json");
const COVER_SCENARIO: &str = include_str!("../../../../examples/ringgrid_cover_ur5e/scenario.json");

/// The session and every frame's pose at the first capture.
fn at_capture(scene: &str, scenario: &str) -> (Session, Frames) {
    let s = Session::load(scene, &robots_json("ur5e")).unwrap();
    let baked = s.bake(scenario).unwrap();
    let k = baked.capture_indices().next().unwrap();
    let frames = baked
        .frames
        .iter()
        .cloned()
        .zip(baked.samples[k].world_se3_frame.iter().copied())
        .collect();
    (s, frames)
}

#[test]
fn the_cell_is_solved_once_and_its_walls_light_the_card() {
    let (mut s, frames) = at_capture(WHITE, WHITE_SCENARIO);
    let before = s.light_field(&frames, &Options::default()).unwrap();
    assert_eq!(
        before.cell,
        CellState::Unsolved {
            enclosure: "cell".into()
        }
    );
    assert!(s.cell_patches().is_none());
    assert_eq!(s.cell_irradiance(&frames, &[0.0; 6]).unwrap(), None);
    let walls_before = before.report.views[0].view.unwrap().irradiance.walls.max;
    assert_eq!(walls_before, 0.0);

    let solved = s.solve_cell(&frames, 4).unwrap().unwrap();
    assert!(!solved.cached && solved.patches == 96 && solved.strips.len() == 4);
    assert!(s.solve_cell(&frames, 4).unwrap().unwrap().cached);
    let field = s.light_field(&frames, &Options::default()).unwrap();
    assert_eq!(
        field.cell,
        CellState::Solved {
            enclosure: "cell".into()
        }
    );
    assert_eq!(field.report.enclosure.as_deref(), Some("cell"));
    let seen = field.report.views[0].view.unwrap();
    assert!(seen.irradiance.walls.min > 0.0 && seen.veil.walls.max > 0.0);

    // The patches, face by face, as the solve has them.
    let patches = s.cell_patches().unwrap();
    assert_eq!(patches.faces.len(), 6);
    assert!(patches.faces.iter().all(|f| f.divisions == [4, 4]));
    assert!(patches.faces[5].radiance.iter().all(|&l| l > 0.0));
    // The irradiance at the card's centre: what the light field's lattice has there.
    let card = frames["card"];
    let (c, n) = (card * Point3::origin(), card.rotation * Vector3::z());
    let e = s
        .cell_irradiance(&frames, &[c.x, c.y, c.z, n.x, n.y, n.z])
        .unwrap()
        .unwrap();
    let (lo, hi) = (seen.irradiance.walls.min, seen.irradiance.walls.max);
    assert!(e[0] == 0.0 && lo <= e[1] && e[1] <= hi, "{e:?} {lo} {hi}");

    // The glare criterion takes the walls when given the frames.
    let options = GlareOptions::default();
    let glare = |given: Option<&Frames>| {
        s.mirror_glare(
            ("cam", frames["cam"]),
            ("card", card),
            ("strip_x_min", frames["strip_x_min"]),
            &options,
            given,
        )
        .unwrap()
    };
    let (with, without) = (glare(Some(&frames)), glare(None));
    assert!(with.contrast_min.unwrap() < without.contrast_min.unwrap());

    // A strip moved: the solve kept is not the scene's there; the walls are left out.
    let mut moved = frames.clone();
    moved.get_mut("strip_x_min").unwrap().translation.vector.z -= 0.1;
    let stale = s.light_field(&moved, &Options::default()).unwrap();
    assert!(matches!(stale.cell, CellState::Unsolved { .. }));
    assert_eq!(
        stale.report.views[0].view.unwrap().irradiance.walls.max,
        0.0
    );
    assert_eq!(s.cell_irradiance(&moved, &[0.0; 6]).unwrap(), None);
    assert!(s.cell_irradiance(&frames, &[0.0; 5]).is_err());
}

#[test]
fn without_an_enclosure_nothing_is_solved_and_the_glare_is_as_it_was() {
    let (mut s, frames) = at_capture(COVER, COVER_SCENARIO);
    assert_eq!(s.solve_cell(&frames, 4).unwrap(), None);
    let field = s.light_field(&frames, &Options::default()).unwrap();
    assert_eq!(field.cell, CellState::None);
    assert!(field.report.views[0].view.unwrap().irradiance.direct.min > 0.0);
    let options = GlareOptions::default();
    let at = |id: &str| frames[id];
    let args = (
        ("cam", at("cam")),
        ("board", at("board")),
        ("ring_light", at("ring_light")),
    );
    let with = s
        .mirror_glare(args.0, args.1, args.2, &options, Some(&frames))
        .unwrap();
    let without = s
        .mirror_glare(args.0, args.1, args.2, &options, None)
        .unwrap();
    assert_eq!(with, without);
    assert!(with.visible_area_m2 > 0.0);
}
