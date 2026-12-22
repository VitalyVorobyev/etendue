//! The laser assembly of the nominal inspection rings (`examples/library/rigs/ring6_laser.json`
//! and its long-range variant `ring6_laser_long.json`): every laser's line along its camera's
//! image rows, the six lines a regular hexagon around the rig's axis, over each ring's working
//! range (gate G27.1); and the long ring's optics as its design states them.

use etendue_core::assembly::{Assembly, check, visible_range};
use etendue_core::from_scene::{check_derived, physical_camera};
use etendue_core::optics::{BlurSettings, PhysicalCamera};
use etendue_scene::{CameraSpec, ImageX, LibraryItem, RigDesign};
use nalgebra::{Point2, Point3, Vector3};

/// A nominal ring and its working range, heights ahead of its entrance pupils.
struct Ring {
    name: &'static str,
    /// The entrance pupils' height in the rig's frame (the cameras' datums are in `z = 0`).
    pupils_m: f64,
    near_m: f64,
    far_m: f64,
    /// The step between heights.
    step_m: f64,
}

/// 80 to 190 mm ahead of the pupils.
const SHORT: Ring = Ring {
    name: "ring6_laser",
    pupils_m: 0.0078,
    near_m: 0.08,
    far_m: 0.19,
    step_m: 0.01,
};

/// 175 to 275 mm ahead of the pupils, the optimum at 250 mm.
const LONG: Ring = Ring {
    name: "ring6_laser_long",
    pupils_m: 0.01168,
    near_m: 0.175,
    far_m: 0.275,
    step_m: 0.005,
};

impl Ring {
    /// The heights of the working range, in the rig's frame.
    fn heights(&self) -> Vec<f64> {
        let n = ((self.far_m - self.near_m) / self.step_m).round() as u32;
        (0..=n)
            .map(|k| self.pupils_m + self.near_m + self.step_m * f64::from(k))
            .collect()
    }
}

fn rig(name: &str) -> RigDesign {
    let path = format!(
        "{}/../../examples/library/rigs/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let item: LibraryItem = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    item.validate().unwrap();
    item.rig.unwrap()
}

#[test]
fn the_nominal_rigs_hold_what_their_optics_derive() {
    for name in ["ring6_laser", "ring6_laser_long", "ring3"] {
        let camera = rig(name).layout.camera;
        let issues = check_derived(camera.optics.as_ref().unwrap(), &camera.params, "camera");
        assert!(issues.is_empty(), "{name}: {issues:?}");
    }
}

#[test]
fn the_rings_read_their_images_from_outside() {
    for ring in [SHORT, LONG] {
        let design = rig(ring.name);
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
}

/// Each laser's plane (its local `x = 0`) faces the rig's axis: its normal is radial, so its fan
/// spreads along the ring and the six lines close round the axis.
#[test]
fn the_rings_laser_planes_face_the_axis() {
    for ring in [SHORT, LONG] {
        let (_, lasers) = rig(ring.name).expand("rig");
        assert_eq!(lasers.len(), 6);
        for l in &lasers {
            let t = l.parent_se3_self.translation.vector;
            let radial = Vector3::new(t.x, t.y, 0.0).normalize();
            let tangential = Vector3::new(-radial.y, radial.x, 0.0);
            let normal = l.parent_se3_self.rotation * Vector3::x();
            let spread = l.parent_se3_self.rotation * Vector3::y();
            assert!(normal.dot(&radial).abs() > 0.98, "{}: {normal}", l.id);
            assert!(normal.dot(&tangential).abs() < 1e-12, "{}: {normal}", l.id);
            assert!(spread.dot(&tangential).abs() > 1.0 - 1e-12, "{}", l.id);
        }
    }
}

/// Gate G27.1 on `ring`: every stripe lit, in its image and along its rows, a regular hexagon
/// centred on the axis, every height of the range seen by every camera. Returns the assembly,
/// its triangulation range and the heights at which every stripe is visible.
fn gate(ring: &Ring) -> (Assembly, [f64; 2], [f64; 2]) {
    let design = rig(ring.name);
    let heights = ring.heights();
    let assembly = check(&design, &heights).unwrap();
    assert_eq!(assembly.pairs.len(), 6);
    for pair in &assembly.pairs {
        assert_eq!(pair.stripes.len(), heights.len());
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
    assert_eq!(assembly.polygons.len(), heights.len());
    assert!(assembly.max_side_spread().unwrap() < 0.01);
    assert!(assembly.max_side_spread().unwrap() < 1e-9);
    assert!(assembly.max_centre_offset_m().unwrap() < 1e-12);
    // Every stripe is in its image over the whole working range.
    let [near, far] = visible_range(&design, 0.02, 0.5, 0.002).unwrap().unwrap();
    assert!(
        near <= heights[0] && far >= *heights.last().unwrap(),
        "{}: {near}–{far}",
        ring.name
    );
    let triangulation = assembly.triangulation_range_rad().unwrap();
    // The record's numbers (`-- --nocapture`).
    let (first, last) = (assembly.polygons[0], *assembly.polygons.last().unwrap());
    println!(
        "G27.1 {}: stripes within {:.2e}° of the rows; triangulation {:.2}° to {:.2}°; sides \
         within {:.2e}; centre within {:.2e} m; inradius {:.3} mm to {:.3} mm; every stripe \
         visible from {:.0} to {:.0} mm",
        ring.name,
        assembly.max_stripe_angle_rad().unwrap().to_degrees(),
        triangulation[0].to_degrees(),
        triangulation[1].to_degrees(),
        assembly.max_side_spread().unwrap(),
        assembly.max_centre_offset_m().unwrap(),
        first.inradius_m * 1e3,
        last.inradius_m * 1e3,
        near * 1e3,
        far * 1e3
    );
    (assembly, triangulation, [near, far])
}

#[test]
fn every_line_is_horizontal_and_the_six_close_a_regular_hexagon() {
    let (assembly, [lo, hi], _) = gate(&SHORT);
    // 14.5° between a camera's axis and its laser's plane; the ray to the stripe is at 9° to it at
    // the near end of the range and at 21° at the far end.
    assert!(lo.to_degrees() > 8.0 && hi.to_degrees() < 22.0, "{lo} {hi}");
    // 21 mm in inradius 80 mm ahead of the pupils, closing towards 0.22 m.
    let first = assembly.polygons[0];
    assert!((first.inradius_m - 0.021).abs() < 1e-3, "{first:?}");
    let last = assembly.polygons.last().unwrap();
    assert!(last.inradius_m > 0.0 && last.inradius_m < 0.006, "{last:?}");
}

#[test]
fn the_long_ring_passes_the_gate_over_its_range() {
    let (assembly, [lo, hi], _) = gate(&LONG);
    // The ray to the stripe is at 13° to the laser's plane at 275 mm and at 20° at 175 mm.
    assert!(
        lo.to_degrees() > 13.0 && hi.to_degrees() < 20.5,
        "{lo} {hi}"
    );
    // 17.6 mm in inradius at 175 mm, 9.4 mm at 250 mm, 6.6 mm at 275 mm; closed 336 mm ahead of
    // the pupils.
    let at = |k: usize| assembly.polygons[k].inradius_m;
    assert!((at(0) - 0.0176).abs() < 1e-4, "{}", at(0));
    assert!((at(15) - 0.00937).abs() < 1e-5, "{}", at(15));
    assert!((at(20) - 0.0066).abs() < 1e-4, "{}", at(20));
    let closes = 0.25 + at(15) / ((at(15) - at(20)) / 0.025);
    assert!((closes - 0.336).abs() < 1e-3, "{closes}");
    println!(
        "long ring inradius: {:.2} mm at 175, {:.2} mm at 250, {:.2} mm at 275 mm; closed {:.1} mm \
         ahead of the pupils",
        at(0) * 1e3,
        at(15) * 1e3,
        at(20) * 1e3,
        closes * 1e3
    );
}

/// The long ring's camera 0 and laser 0: the camera, its pose in the rig and the laser plane's
/// unit normal and offset (`n · p = c`, in the rig's frame).
fn long_unit() -> (PhysicalCamera, CameraSpec, Vector3<f64>, f64) {
    let design = rig(LONG.name);
    let (cameras, lasers) = design.expand("rig");
    let c = cameras[0].clone();
    let camera = physical_camera(c.optics.as_ref().unwrap(), &c.params).unwrap();
    let pose = lasers[0].parent_se3_self;
    let n = pose.rotation * Vector3::x();
    (camera, c, n, n.dot(&pose.translation.vector))
}

/// The field on a level surface `h` ahead of the pupils (`pupils_m` up the rig's axis): its
/// width along the image rows and its depth along the columns, through the image's centre lines.
fn field_m(camera: &PhysicalCamera, c: &CameraSpec, pupils_m: f64, h: f64) -> [f64; 2] {
    let hit = |u: f64, v: f64| {
        let (o, d) = camera.backproject(&Point2::new(u, v));
        let (o, d) = (c.parent_se3_self * o, c.parent_se3_self.rotation * d);
        o + d * ((pupils_m + h - o.z) / d.z)
    };
    [
        (hit(720.0, 270.0) - hit(0.0, 270.0)).norm(),
        (hit(360.0, 540.0) - hit(360.0, 0.0)).norm(),
    ]
}

#[test]
fn the_long_ring_s_optics_are_as_designed() {
    let (camera, c, n, offset) = long_unit();
    let optics = camera.optics();
    let mech_se3_rig = c.parent_se3_self.inverse();
    // The pupils' height, and the axes meeting the rig's axis 250 mm ahead of them.
    let pupil = c.parent_se3_self * Point3::new(0.0, 0.0, optics.cardinal_points().entrance_pupil);
    assert!((pupil.z - LONG.pupils_m).abs() < 1e-5, "{pupil}");
    let axis = c.parent_se3_self.rotation * Vector3::z();
    let meet = pupil.x.hypot(pupil.y) / axis.x.hypot(axis.y) * axis.z;
    assert!((meet - 0.25).abs() < 1e-4, "{meet}");

    // The plane of best focus is the laser's plane: the same normal, and the focus point (on the
    // camera's axis, 250 mm from the datum) on it.
    let pobf = optics.plane_of_best_focus();
    let normal = c.parent_se3_self.rotation * pobf.normal;
    assert!(normal.cross(&n).norm() < 1e-12, "{normal} {n}");
    let focus = c.parent_se3_self * pobf.point;
    assert!((n.dot(&focus.coords) - offset).abs() < 1e-12);

    // Blur (σ as calibration-rs's detectors read it, and the circle of confusion), at 405 nm.
    let settings = BlurSettings::new(405e-9);
    let blur = |p: Point3<f64>| {
        let m = mech_se3_rig * p;
        let sigma = optics.blur_budget(&m, &settings).unwrap().sigma_px();
        (
            optics.coc_px(&m).unwrap(),
            sigma,
            camera.project(&m).unwrap(),
        )
    };
    let mut lines = Vec::new();
    for (h, axis_coc) in [(0.175, 3.77), (0.25, 1.44), (0.275, 0.93)] {
        let z = LONG.pupils_m + h;
        // On the rig's axis; on the stripe, in the camera's radial plane.
        let (coc, sigma, px) = blur(Point3::new(0.0, 0.0, z));
        assert!((coc - axis_coc).abs() < 0.01, "{h}: {coc}");
        let stripe = Point3::new((offset - n.z * z) / n.x, 0.0, z);
        let (stripe_coc, stripe_sigma, stripe_px) = blur(stripe);
        assert!(stripe_coc < 1e-6, "{h}: {stripe_coc}");
        assert!((stripe_sigma - 0.356).abs() < 1e-3, "{h}: {stripe_sigma}");
        lines.push(format!(
            "{:.0} mm: axis CoC {coc:.2} px, σ {sigma:.2} px (row {:.0}); stripe CoC {stripe_coc:.1e} \
             px, σ {stripe_sigma:.3} px (row {:.0})",
            h * 1e3,
            px.y,
            stripe_px.y
        ));
    }

    // The field on a level surface at 250 mm, against the short ring's at 150 mm.
    let long = field_m(&camera, &c, LONG.pupils_m, 0.25);
    let short = {
        let (cameras, _) = rig(SHORT.name).expand("rig");
        let s = &cameras[0];
        let camera = physical_camera(s.optics.as_ref().unwrap(), &s.params).unwrap();
        field_m(&camera, s, SHORT.pupils_m, 0.15)
    };
    for k in 0..2 {
        let ratio = long[k] / short[k];
        assert!(ratio > 1.0 && ratio < 1.15, "{long:?} {short:?}");
    }
    println!(
        "long ring: {}; field at 250 mm {:.1} × {:.1} mm, the short ring's at 150 mm {:.1} × {:.1} \
         mm",
        lines.join("; "),
        long[0] * 1e3,
        long[1] * 1e3,
        short[0] * 1e3,
        short[1] * 1e3
    );
}

#[test]
fn a_rolled_camera_and_a_displaced_laser_are_measured() {
    let heights = SHORT.heights();
    // Image +X along the radius: the lines run up the image (the sensor's tilt is then about the
    // line, which leans it by a twentieth of a degree).
    let mut rolled = rig("ring6_laser");
    rolled.layout.image_x = ImageX::Radial;
    let assembly = check(&rolled, &heights).unwrap();
    let upright = assembly.pairs[0].stripes[4].angle_rad.abs().to_degrees();
    assert!((upright - 90.0).abs() < 0.1, "{upright}");

    // One laser 2 mm further out and turned 3° about its ray: its line tilts, the hexagon is
    // irregular.
    let design = rig("ring6_laser");
    let (cameras, mut lasers) = design.expand("rig");
    let turn = nalgebra::UnitQuaternion::from_axis_angle(&Vector3::z_axis(), 3f64.to_radians());
    lasers[2].parent_se3_self.rotation *= turn;
    lasers[2].parent_se3_self.translation.vector *= 1.06;
    let assembly = etendue_core::assembly::check_units(&cameras, &lasers, &heights).unwrap();
    let tilted = assembly.pairs[2].stripes[4].angle_rad.abs().to_degrees();
    assert!(tilted > 1.0 && tilted < 10.0, "{tilted}");
    assert!(assembly.pairs[1].stripes[4].angle_rad.abs() < 1e-6);
    assert!(assembly.max_side_spread().unwrap() > 0.05);
    assert!(assembly.max_centre_offset_m().unwrap() > 1e-4);
}

#[test]
fn a_rig_without_lasers_has_nothing_to_check() {
    let assembly = check(&rig("ring3"), &SHORT.heights()).unwrap();
    assert!(assembly.pairs.is_empty() && assembly.polygons.is_empty());
    assert!(assembly.max_stripe_angle_rad().is_none());
}
