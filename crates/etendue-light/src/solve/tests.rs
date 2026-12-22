//! The solved cell against closed forms.

use etendue_core::radiometry::mirror::{Emitter, EmitterShape};
use etendue_core::radiometry::radiosity::BoxCavity;
use nalgebra::Isometry3;

use super::*;
use crate::cell::{Absorber, Disc, Enclosure};

/// A closed white 1 m box, lit by four strips under its ceiling that face it.
fn white_cell() -> Cell {
    let strips = [
        ([-0.47, 0.0], [0.01, 0.8]),
        ([0.47, 0.0], [0.01, 0.8]),
        ([0.0, -0.47], [0.8, 0.01]),
        ([0.0, 0.47], [0.8, 0.01]),
    ];
    Cell {
        enclosure: Some(Enclosure {
            world_se3_box: Isometry3::translation(0.0, 0.0, -0.15),
            cavity: BoxCavity::new([1.0; 3], [Some(0.9); 6]),
        }),
        lights: strips
            .iter()
            .map(|&([x, y], size_m)| Light {
                id: format!("strip {x} {y}"),
                power_w: 7.5,
                emitter: Emitter::new(
                    Isometry3::translation(x, y, 0.75),
                    7.5 / (PI * size_m[0] * size_m[1]),
                    EmitterShape::rectangle(size_m),
                ),
            })
            .collect(),
        ..Cell::default()
    }
}

const DOWN: Vector3<f64> = Vector3::new(0.0, 0.0, -1.0);

#[test]
fn a_square_over_an_element_has_the_handbook_view_factor() {
    let square =
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| Point3::new(x, y, 1.0));
    let f = view_factor(&Point3::origin(), &Vector3::z(), &square);
    let quarter = 0.5_f64.sqrt().atan() / (2.0 * PI) * 2.0 * 0.5_f64.sqrt();
    assert!((f - 4.0 * quarter).abs() < 1e-12, "{f}");
}

#[test]
fn a_closed_white_cell_returns_its_power_balance() {
    let cell = SolvedCell::new(&white_cell(), COARSE).unwrap();
    // The mean radiance of a closed box: Φ ρ / (π A (1 − ρ)).
    let expected = 30.0 * 0.9 / (PI * 6.0 * 0.1);
    let got = cell.walls.as_ref().unwrap().mean_radiance();
    assert!((got / expected - 1.0).abs() < 0.02, "{got} vs {expected}");
    let p = Point3::new(0.0, 0.0, 0.1);
    assert_eq!(cell.direct(&p, &DOWN), 0.0);
    let e = cell.returned(&p, &DOWN, &[]) / (PI * expected);
    assert!((0.5..1.5).contains(&e), "{e}");
    let (l, kind) = cell.seen(&p, &DOWN, &[]);
    assert_eq!(kind, Seen::Wall);
    assert!((l / expected - 1.0).abs() < 0.5, "{l}");
}

#[test]
fn absorbers_and_a_dark_disc_take_light() {
    let p = Point3::new(0.0, 0.0, 0.1);
    let with = |change: &dyn Fn(&mut Cell)| {
        let mut c = white_cell();
        change(&mut c);
        SolvedCell::new(&c, COARSE).unwrap()
    };
    let absorber = |reflectance: f64| {
        move |c: &mut Cell| {
            c.absorbers.push(Absorber {
                area_m2: 1.0,
                reflectance,
            });
        }
    };
    let plain = with(&|_| {}).returned(&p, &DOWN, &[]);
    let white = with(&absorber(0.8)).returned(&p, &DOWN, &[]);
    let dark = with(&absorber(0.25)).returned(&p, &DOWN, &[]);
    assert!(plain > white && white > dark, "{plain} {white} {dark}");
    let disc = with(&|c| {
        c.discs.push(Disc {
            centre: Point3::new(0.0, 0.0, -0.1499),
            radius_m: 0.25,
            reflectance: 0.03,
        });
    });
    assert!(disc.returned(&p, &DOWN, &[1.0]) < 0.85 * plain);
    assert_eq!(disc.seen(&p, &DOWN, &[1.0]).1, Seen::Disc);
}

#[test]
fn the_ambient_light_of_an_open_room_lights_and_is_seen() {
    let cell = Cell {
        ambient: 0.3,
        ..Cell::default()
    };
    let cell = SolvedCell::new(&cell, COARSE).unwrap();
    assert!((cell.direct(&Point3::origin(), &DOWN) - 0.3 * PI).abs() < 1e-12);
    assert_eq!(
        cell.seen(&Point3::origin(), &DOWN, &[]),
        (0.3, Seen::Nothing)
    );
}
