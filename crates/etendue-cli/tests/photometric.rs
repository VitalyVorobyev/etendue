//! `etendue render --photometric` without Blender: the document and its sensor, the cameras'
//! automatic exposure over a run of uniform renders, the exposure, the report, and what is
//! refused (P24c). The Blender run is `g24_2_render.rs`.

use std::path::PathBuf;

use etendue_cli::progress::Control;
use etendue_cli::render::photometric::{Cameras, read};
use etendue_cli::render::{self, Blender, PIXEL_CENTRE, RenderOptions};
use etendue_cli::{bake_file, load};
use etendue_kinematics::BakeOptions;
use etendue_synth::images::{LinearImage, remap_image_box};
use etendue_synth::{CanonicalCamera, CanonicalSpec, remap_lut};
use serde_json::json;

#[path = "g24_2/cell.rs"]
mod cell;

fn out(name: &str) -> PathBuf {
    cell::root().join("target/photometric_tests").join(name)
}

const AUTO: (f64, f64, f64) = (0.7, 1e-6, 1.0);

fn auto() -> serde_json::Value {
    json!({"type": "auto", "fill": AUTO.0, "min_s": AUTO.1, "max_s": AUTO.2})
}

#[test]
fn the_document_names_its_sensor_by_file_or_inline() {
    let dir = out("document");
    let [_, _, by_file] = cell::write(&dir.join("file"), auto(), 1);
    let [_, _, inline] = cell::write(&dir.join("inline"), auto(), 4);
    let (a, b) = (read(&by_file).unwrap(), read(&inline).unwrap());
    assert_eq!(a.sensor.pixel_pitch_m * 4.0, b.sensor.pixel_pitch_m);
    assert_eq!(a.sensor.well_depth_e, Some(32_000.0));
    // A library file that holds no sensor.
    let lens = cell::root().join("examples/library/lenses/lm25hc.json");
    let bad = dir.join("lens.json");
    std::fs::write(
        &bad,
        json!({"sensor": lens, "wavelength_nm": 550, "exposure": auto()}).to_string(),
    )
    .unwrap();
    assert!(
        read(&bad)
            .unwrap_err()
            .to_string()
            .contains("holds no sensor")
    );
}

/// A run of uniform renders of radiance `A`, through the CLI's photometric cameras.
#[test]
fn the_automatic_exposure_fills_the_well_at_the_bright_percentile() {
    let dir = out("auto");
    let [scene, _, doc] = cell::write(&dir, auto(), 4);
    let loaded = load(&scene).unwrap();
    let settings = read(&doc).unwrap();
    let selected: Vec<_> = loaded.scene.cameras.iter().collect();
    let mut cameras = Cameras::new(&loaded, &selected, &[2, 2], &settings).unwrap();
    assert!(cameras.needs_survey());
    let radiance = [0.35_f32, 0.2];
    let mut images = Vec::new();
    for c in &selected {
        let canonical = CanonicalCamera::cover(
            &c.params,
            c.resolution,
            &CanonicalSpec::default(),
            PIXEL_CENTRE,
        )
        .unwrap();
        let lut = remap_lut(&c.params, c.resolution, &canonical).unwrap();
        let [w, h] = canonical.resolution;
        for a in radiance {
            let mut render = LinearImage::black(w, h);
            render.rgb.fill(a);
            let image = remap_image_box(&render, &lut, 1);
            cameras.survey(&c.id, image.clone()).unwrap();
            images.push((c.id.clone(), image));
        }
    }
    cameras.resolve();
    for (frame, (id, image)) in images.into_iter().enumerate() {
        cameras.expose(&id, image, false, frame as u64).unwrap();
    }
    let report = cameras.report();
    assert_eq!(report.cameras.len(), 2);
    for c in &report.cameras {
        // Half the pixels are the brighter image's: the 99.9th percentile is among its
        // brightest, `A` times a falloff of 1 (a little above 1 near the axis on the side of a
        // tilted sensor nearer the lens).
        let bright = c.bright_radiance.unwrap();
        assert!(bright > 0.35 * 0.999 && bright < 0.35 * 1.005, "{bright}");
        assert_eq!(c.exposure.clamped, None);
        let t = c.exposure.exposure_s;
        let filled = c.electrons_per_radiance_s * bright * t + c.dark_electrons;
        assert!((filled / (0.7 * 32_000.0) - 1.0).abs() < 1e-9, "{filled}");
        assert!((c.electrons_per_unit / (c.electrons_per_radiance_s * t) - 1.0).abs() < 1e-15);
        assert_eq!(c.saturated_fraction, Some(0.0));
        assert_eq!(c.laser_saturated_fraction, None);
        println!(
            "{}: t = {t:.4e} s, r = {:.4e} e⁻/s per W/(m²·sr), bright {bright:.5}, min falloff {:.4}",
            c.camera, c.electrons_per_radiance_s, c.min_falloff
        );
    }
}

#[test]
fn a_camera_without_optics_or_a_second_sensor_is_refused() {
    let example = cell::root().join("examples/eye_in_hand_ur5e");
    let loaded = load(&example.join("scene.json")).unwrap();
    let [_, _, doc] = cell::write(&out("refused"), auto(), 1);
    let settings = read(&doc).unwrap();
    let selected: Vec<_> = loaded.scene.cameras.iter().collect();
    let err = Cameras::new(&loaded, &selected, &[1, 1], &settings)
        .err()
        .unwrap();
    assert!(err.to_string().contains("has no optics"), "{err}");

    let dir = out("both");
    let [scene, scenario, doc] = cell::write(&dir, auto(), 4);
    let loaded = load(&scene).unwrap();
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    let blender = Blender {
        exe: PathBuf::from("no-blender"),
        version: "5.2".into(),
        pin: None,
    };
    let options = RenderOptions {
        output: dir,
        samples: 1,
        seed: 0,
        cpu: true,
        supersample: 1.0,
        exposure: 1.0,
        ambient: Some(1.0),
        cameras: Vec::new(),
        sensor: Some(serde_json::from_value(json!({
            "electrons_per_unit": 1, "full_well_electrons": 10, "gain_dn_per_electron": 1, "bits": 8
        })).unwrap()),
        photometric: Some(read(&doc).unwrap()),
        laser_ambient: 0.1,
        enclosure_light: etendue_cli::render::EnclosureLight::FinalGather,
        reuse: None,
    };
    let quiet = |_: etendue_cli::progress::Progress| {};
    let err = render::run(
        &loaded,
        &baked,
        &blender,
        &options,
        &Control::new(&quiet, None),
    )
    .unwrap_err();
    assert!(err.to_string().contains("exclude each other"), "{err}");
}
