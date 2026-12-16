//! Gate S1 on a real rig (local): the component `etendue real station` writes for a real run.
//!
//! `ETENDUE_STATION_RUN` names the real run's folder, `ETENDUE_STATION_PLANES` a plane file
//! when the run calibrated no lasers itself, `ETENDUE_STATION_RANGE` the working range as
//! `near,far` in metres (default `0.08,0.19`). The test checks that the component is what the
//! run calibrated, in the symmetric frame, and judges the lasers' assembly:
//! - every stripe within 1° of its camera's image rows, and visible over the whole range;
//! - each emitted laser's plane is the plane given, in its camera's frame.
//!
//! It prints the polygon's regularity; the nominal rig's is gated in
//! `etendue-core/tests/assembly.rs`, a real one's is a measurement (its planes are as built).
//!
//! The data is private, so this is ignored:
//! `ETENDUE_STATION_RUN=<run> ETENDUE_STATION_PLANES=<planes.json> cargo test -p etendue-cli
//! --test station -- --ignored --nocapture`.

use std::path::PathBuf;

use etendue_cli::real::{self, Beam, PlaneFile, StationOptions, ThinLens};
use etendue_core::from_scene::{check_derived, derive};
use etendue_synth::laser::plane_in;
use nalgebra::Vector3;

#[test]
#[ignore = "needs a real run on disk (ETENDUE_STATION_RUN)"]
fn a_real_rigs_component_is_the_rig_as_calibrated() {
    let run = PathBuf::from(std::env::var("ETENDUE_STATION_RUN").expect("ETENDUE_STATION_RUN"));
    let planes = std::env::var("ETENDUE_STATION_PLANES")
        .ok()
        .map(PathBuf::from);
    let range: Vec<f64> = std::env::var("ETENDUE_STATION_RANGE")
        .unwrap_or_else(|_| "0.08,0.19".into())
        .split(',')
        .map(|v| v.trim().parse().expect("a height in metres"))
        .collect();
    let range = [range[0], range[1]];
    let options = |optics| StationOptions {
        id: "rig".into(),
        name: "rig".into(),
        optics,
        planes: planes.clone(),
        beam: Beam {
            wavelength_nm: 405.0,
            beam_waist_m: 1e-4,
            power_w: None,
            emitter_height_m: 0.0,
        },
        range_m: Some(range),
    };
    let plain = real::station(&run, &options(None)).unwrap();
    let optics = ThinLens {
        pixel_pitch_m: 6.9e-6,
        f_number: 4.0,
        focus_distance_m: 0.15,
    };
    let physical = real::station(&run, &options(Some(optics))).unwrap();

    // The symmetric frame: pupils centred on the axis, the mean view along +Z, camera 0 on +X.
    let built = plain.item.rig.as_ref().unwrap().as_built.as_ref().unwrap();
    let n = built.cameras.len() as f64;
    let centre: Vector3<f64> = built
        .cameras
        .iter()
        .map(|c| c.rig_se3_camera.translation.vector)
        .sum();
    assert!(centre.norm() / n < 1e-12);
    let axis: Vector3<f64> = built
        .cameras
        .iter()
        .map(|c| c.rig_se3_camera.rotation * Vector3::z())
        .sum();
    assert!((axis.normalize() - Vector3::z()).norm() < 1e-12);
    let first = built.cameras[0].rig_se3_camera.translation.vector;
    assert!(first.x > 0.0 && first.y.abs() < 1e-12 && first.z.abs() < 1e-3);

    // With optics: the params are what the optics derive, and the pupil is where it was.
    let with_optics = physical
        .item
        .rig
        .as_ref()
        .unwrap()
        .as_built
        .as_ref()
        .unwrap();
    for (a, b) in built.cameras.iter().zip(&with_optics.cameras) {
        let o = b.optics.as_ref().unwrap();
        assert!(check_derived(o, &b.params, "camera").is_empty());
        let (_, mech_se3_projection) = derive(o, &b.params).unwrap();
        let pupil = b.rig_se3_camera * mech_se3_projection;
        assert!((pupil.translation.vector - a.rig_se3_camera.translation.vector).norm() < 1e-12);
        assert!(pupil.rotation.angle_to(&a.rig_se3_camera.rotation) < 1e-12);
        assert_eq!(
            serde_json::to_value(&a.params.distortion).unwrap(),
            serde_json::to_value(&b.params.distortion).unwrap()
        );
        assert_eq!(a.params.intrinsics.cx, b.params.intrinsics.cx);
    }
    // The lasers do not depend on the optics stated.
    assert_eq!(built.lasers, with_optics.lasers);

    // Each laser's plane is the one given, in its camera's frame.
    if let Some(path) = &planes {
        let file: PlaneFile =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for (i, (c, l)) in built.cameras.iter().zip(&built.lasers).enumerate() {
            let back = plane_in("camera", &(c.rig_se3_camera.inverse() * l.rig_se3_laser));
            let given = &file.planes[i];
            let scale = Vector3::from(given.normal).norm();
            let same = Vector3::from(back.normal).dot(&Vector3::from(given.normal)) / scale;
            assert!((same.abs() - 1.0).abs() < 1e-9, "laser {i}");
            assert!(
                (back.distance * same - given.distance / scale).abs() < 1e-9,
                "laser {i}"
            );
        }
    }

    let s = &plain.summary;
    println!("{}", serde_json::to_string_pretty(s).unwrap());
    let a = s.assembly.expect("the rig has lasers");
    assert!(a.max_stripe_angle_deg < 1.0, "{}", a.max_stripe_angle_deg);
    let [near, far] = a.visible_m.expect("a visible range");
    assert!(near <= range[0] && far >= range[1], "{near}–{far}");
}
