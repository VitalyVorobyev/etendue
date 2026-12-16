//! The laser assembly of the nominal inspection ring (`examples/library/rigs/ring6_laser.json`):
//! every laser's line along its camera's image rows, the six lines a regular hexagon around the
//! rig's axis, over the ring's working range.

use etendue_core::assembly::{check, visible_range};
use etendue_core::from_scene::check_derived;
use etendue_scene::{ImageX, LibraryItem, RigDesign};
use nalgebra::Vector3;

/// The entrance pupils' height in the rig's frame (the cameras' datums are in `z = 0`).
const PUPILS_M: f64 = 0.0078;

fn rig(name: &str) -> RigDesign {
    let path = format!(
        "{}/../../examples/library/rigs/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let item: LibraryItem = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    item.validate().unwrap();
    item.rig.unwrap()
}

/// Heights from 80 to 190 mm ahead of the pupils.
fn heights() -> Vec<f64> {
    (0..=11)
        .map(|k| PUPILS_M + 0.08 + 0.01 * f64::from(k))
        .collect()
}

#[test]
fn the_nominal_rigs_hold_what_their_optics_derive() {
    for name in ["ring6_laser", "ring3"] {
        let camera = rig(name).layout.camera;
        let issues = check_derived(camera.optics.as_ref().unwrap(), &camera.params, "camera");
        assert!(issues.is_empty(), "{name}: {issues:?}");
    }
}

#[test]
fn the_ring_reads_its_images_from_outside() {
    let design = rig("ring6_laser");
    assert_eq!(design.layout.image_x, ImageX::TangentialCw);
    let (cameras, _) = design.expand("rig");
    for (i, c) in cameras.iter().enumerate() {
        let phi = std::f64::consts::TAU * i as f64 / 6.0;
        let radial = Vector3::new(phi.cos(), phi.sin(), 0.0);
        let tangential = Vector3::new(-phi.sin(), phi.cos(), 0.0);
        let x = c.parent_se3_self.rotation * Vector3::x();
        let y = c.parent_se3_self.rotation * Vector3::y();
        assert!((x + tangential).norm() < 1e-12);
        assert!(y.dot(&radial) > 0.9);
    }
}

#[test]
fn every_line_is_horizontal_and_the_six_close_a_regular_hexagon() {
    let design = rig("ring6_laser");
    let assembly = check(&design, &heights()).unwrap();
    assert_eq!(assembly.pairs.len(), 6);
    for pair in &assembly.pairs {
        assert_eq!(pair.stripes.len(), heights().len());
        for s in &pair.stripes {
            assert!(s.visible, "{} at {}: {s:?}", pair.camera, s.height_m);
            assert!(
                s.angle_rad.abs() < 1f64.to_radians(),
                "{} at {}: {}°",
                pair.camera,
                s.height_m,
                s.angle_rad.to_degrees()
            );
            // The lit line crosses nine tenths of the image's width.
            let [lo, hi] = s.lit_columns.unwrap();
            assert!(
                hi - lo > 0.9 * 720.0,
                "{} at {}: {lo}–{hi}",
                pair.camera,
                s.height_m
            );
        }
    }
    // The line is exactly along the rows: the tilt is about the image +X alone.
    assert!(assembly.max_stripe_angle_rad().unwrap() < 1e-6);
    let [lo, hi] = assembly.triangulation_range_rad().unwrap();
    // 14.5° between a camera's axis and its laser's plane; the ray to the stripe is at 9° to it at
    // the near end of the range and at 21° at the far end.
    assert!(lo.to_degrees() > 8.0 && hi.to_degrees() < 22.0, "{lo} {hi}");

    assert_eq!(assembly.polygons.len(), heights().len());
    assert!(assembly.max_side_spread().unwrap() < 0.01);
    assert!(assembly.max_side_spread().unwrap() < 1e-9);
    assert!(assembly.max_centre_offset_m().unwrap() < 1e-12);
    // 21 mm in inradius 80 mm ahead of the pupils, closing towards 0.22 m.
    let first = assembly.polygons[0];
    assert!((first.inradius_m - 0.021).abs() < 1e-3, "{first:?}");
    let last = assembly.polygons.last().unwrap();
    assert!(last.inradius_m > 0.0 && last.inradius_m < 0.006, "{last:?}");

    // Every stripe is in its image over the whole working range.
    let [near, far] = visible_range(&design, 0.02, 0.4, 0.002).unwrap().unwrap();
    assert!(
        near <= PUPILS_M + 0.08 && far >= PUPILS_M + 0.19,
        "{near}–{far}"
    );
    // The record's numbers (`-- --nocapture`).
    println!(
        "G27.1 nominal: stripes within {:.2e}° of the rows; triangulation {:.2}° to {:.2}°; sides \
         within {:.2e}; centre within {:.2e} m; inradius {:.3} mm to {:.3} mm; every stripe \
         visible from {:.0} to {:.0} mm",
        assembly.max_stripe_angle_rad().unwrap().to_degrees(),
        lo.to_degrees(),
        hi.to_degrees(),
        assembly.max_side_spread().unwrap(),
        assembly.max_centre_offset_m().unwrap(),
        first.inradius_m * 1e3,
        last.inradius_m * 1e3,
        near * 1e3,
        far * 1e3
    );
}

#[test]
fn a_rolled_camera_and_a_displaced_laser_are_measured() {
    // Image +X along the radius: the lines run up the image (the sensor's tilt is then about the
    // line, which leans it by a twentieth of a degree).
    let mut rolled = rig("ring6_laser");
    rolled.layout.image_x = ImageX::Radial;
    let assembly = check(&rolled, &heights()).unwrap();
    let upright = assembly.pairs[0].stripes[4].angle_rad.abs().to_degrees();
    assert!((upright - 90.0).abs() < 0.1, "{upright}");

    // One laser 2 mm further out and turned 3° about its ray: its line tilts, the hexagon is
    // irregular.
    let design = rig("ring6_laser");
    let (cameras, mut lasers) = design.expand("rig");
    let turn = nalgebra::UnitQuaternion::from_axis_angle(&Vector3::z_axis(), 3f64.to_radians());
    lasers[2].parent_se3_self.rotation *= turn;
    lasers[2].parent_se3_self.translation.vector *= 1.06;
    let assembly = etendue_core::assembly::check_units(&cameras, &lasers, &heights()).unwrap();
    let tilted = assembly.pairs[2].stripes[4].angle_rad.abs().to_degrees();
    assert!(tilted > 1.0 && tilted < 10.0, "{tilted}");
    assert!(assembly.pairs[1].stripes[4].angle_rad.abs() < 1e-6);
    assert!(assembly.max_side_spread().unwrap() > 0.05);
    assert!(assembly.max_centre_offset_m().unwrap() > 1e-4);
}

#[test]
fn a_rig_without_lasers_has_nothing_to_check() {
    let assembly = check(&rig("ring3"), &heights()).unwrap();
    assert!(assembly.pairs.is_empty() && assembly.polygons.is_empty());
    assert!(assembly.max_stripe_angle_rad().is_none());
}
