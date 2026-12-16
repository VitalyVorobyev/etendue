//! The photometric sensor (P24c): a library sensor part and a camera's optics as a `SensorModel`,
//! the exposure (fixed, automatic and clamped), and the exact high percentile it is chosen from.

use std::path::Path;

use etendue_core::from_scene::derive;
use etendue_core::radiometry::qe_at;
use etendue_scene::{OpticsSpec, SensorPart};
use etendue_synth::PixelCentre;
use etendue_synth::photometry::{
    AUTO_PERCENTILE, BrightTail, CameraPhotometry, Clamp, Exposure, Photometric, saturated_pixels,
};
use serde_json::{Value, json};
use vision_calibration_core::CameraParams;

fn example(path: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// The examples' IMX174 behind a Kowa LM25HC at f/4, focused at 0.5 m.
fn imx174_lm25hc() -> (OpticsSpec, CameraParams) {
    let cam = &example("examples/library/cameras/imx174_lm25hc.json")["camera"];
    let optics: OpticsSpec = serde_json::from_value(cam["optics"].clone()).unwrap();
    let params: CameraParams = serde_json::from_value(cam["params"].clone()).unwrap();
    let (params, _) = derive(&optics, &params).unwrap();
    (optics, params)
}

fn imx174() -> SensorPart {
    serde_json::from_value(example("examples/library/sensors/imx174.json")["sensor"].clone())
        .unwrap()
}

fn photometric(exposure: Exposure) -> Photometric {
    Photometric {
        sensor: imx174(),
        wavelength_nm: 550.0,
        lens_transmission: 0.9,
        exposure,
        bits: None,
        gain_dn_per_electron: None,
        black_level_dn: 0.0,
        prnu: 0.0,
        rgb_weights: [0.2126, 0.7152, 0.0722],
        seed: 0,
        noiseless: false,
        optics: Default::default(),
        blur: Default::default(),
        laser_frame: None,
    }
}

const AUTO: Exposure = Exposure::Auto {
    fill: 0.7,
    min_s: 1e-5,
    max_s: 0.1,
};

#[test]
fn a_document_reads_with_its_defaults() {
    let doc: Photometric = serde_json::from_value(json!({
        "sensor": imx174(),
        "wavelength_nm": 550,
        "exposure": {"type": "auto", "min_s": 1e-5, "max_s": 0.1}
    }))
    .unwrap();
    assert_eq!(
        doc,
        Photometric {
            lens_transmission: 1.0,
            ..photometric(AUTO)
        }
    );
    let fixed: Exposure =
        serde_json::from_value(json!({"type": "fixed", "exposure_s": 0.002})).unwrap();
    assert_eq!(fixed, Exposure::Fixed { exposure_s: 0.002 });
    assert!(
        serde_json::from_value::<Photometric>(json!({
            "sensor": imx174(), "wavelength_nm": 550, "exposure": AUTO, "gain": 1
        }))
        .is_err()
    );
}

#[test]
fn the_model_comes_from_the_part_and_the_optics() {
    let (optics, params) = imx174_lm25hc();
    let p = photometric(Exposure::Fixed { exposure_s: 0.002 });
    let cam = CameraPhotometry::new(&p, &optics, &params).unwrap();
    let part = imx174();
    let qe = qe_at(part.peak_qe, part.qe_curve.as_deref(), 550.0).unwrap();
    assert_eq!(cam.sensor().qe, qe);
    let t = cam.exposure(None);
    assert_eq!((t.exposure_s, t.clamped), (0.002, None));
    let m = cam.sensor_model(t.exposure_s);
    assert_eq!(m.electrons_per_unit, cam.electrons_per_radiance_s() * 0.002);
    assert_eq!(m.dark_electrons, 5.0 * 0.002);
    assert_eq!(
        (m.full_well_electrons, m.read_noise_electrons),
        (32_000.0, 6.0)
    );
    // The full well reaches the top code.
    assert_eq!(m.bits, 12);
    assert!((m.gain_dn_per_electron * 32_000.0 - 4095.0).abs() < 1e-9);
    // f/4 at 0.5 m (N_w ≈ 4.22), 5.86 µm pixels, 90 % transmission, QE 0.757 at 550 nm (3.61e-19
    // J a photon): 0.9 · π/(4·4.22²) · 5.86e-6² / 3.61e-19 · 0.757 ≈ 2.85e6 e⁻/s per W/(m²·sr).
    let rate = cam.electrons_per_radiance_s();
    println!("IMX174 + LM25HC f/4: {rate:.6e} e⁻/s per W/(m²·sr), QE {qe:.4}");
    assert!((rate / 2.85e6 - 1.0).abs() < 0.01, "{rate}");
}

#[test]
fn the_automatic_exposure_fills_the_well_or_clamps() {
    let (optics, params) = imx174_lm25hc();
    let cam = CameraPhotometry::new(&photometric(AUTO), &optics, &params).unwrap();
    let rate = cam.electrons_per_radiance_s();
    let bright = 2.0;
    let t = cam.exposure(Some(bright));
    assert_eq!(t.clamped, None);
    let filled = (rate * bright + cam.sensor().dark_current_e_per_s) * t.exposure_s;
    assert!((filled / (0.7 * 32_000.0) - 1.0).abs() < 1e-12);
    let glare = cam.exposure(Some(1e9));
    assert_eq!((glare.exposure_s, glare.clamped), (1e-5, Some(Clamp::Min)));
    let dark = cam.exposure(Some(1e-6));
    assert_eq!((dark.exposure_s, dark.clamped), (0.1, Some(Clamp::Max)));
    assert_eq!(cam.exposure(None).clamped, Some(Clamp::Max));
}

#[test]
fn bad_settings_are_refused() {
    let (optics, params) = imx174_lm25hc();
    let mut wrong_pitch = photometric(AUTO);
    wrong_pitch.sensor.pixel_pitch_m = 3.45e-6;
    let mut no_well = photometric(AUTO);
    no_well.sensor.well_depth_e = None;
    let mut no_qe = photometric(AUTO);
    (no_qe.sensor.peak_qe, no_qe.sensor.qe_curve) = (None, None);
    let mut dark_lens = photometric(AUTO);
    dark_lens.lens_transmission = 0.0;
    let backwards = photometric(Exposure::Auto {
        fill: 0.7,
        min_s: 0.1,
        max_s: 0.01,
    });
    let mut deep = photometric(AUTO);
    deep.bits = Some(17);
    for p in [wrong_pitch, no_well, no_qe, dark_lens, backwards, deep] {
        assert!(
            CameraPhotometry::new(&p, &optics, &params).is_err(),
            "{p:?}"
        );
    }
}

#[test]
fn the_falloff_map_is_one_at_the_principal_point() {
    let (optics, params) = imx174_lm25hc();
    let cam = CameraPhotometry::new(&photometric(AUTO), &optics, &params).unwrap();
    let map = cam.falloff_map([1936, 1216], PixelCentre::Integer);
    assert_eq!(map[608 * 1936 + 968], 1.0);
    // cos⁴ of the corner's field angle, tan θ ≈ 6.7 mm / 26.4 mm: about 0.88.
    assert!(map.iter().all(|&f| f > 0.87 && f <= 1.0));
    println!("corner falloff {:.5}", map[0]);
}

#[test]
fn saturation_counts_the_mean_signal() {
    let (optics, params) = imx174_lm25hc();
    let cam = CameraPhotometry::new(&photometric(AUTO), &optics, &params).unwrap();
    let m = cam.sensor_model(0.01);
    let full = (m.full_well_electrons - m.dark_electrons) / m.electrons_per_unit;
    let rgb: Vec<f32> = [0.5, 0.999, 1.001, 3.0]
        .iter()
        .flat_map(|k| [(k * full) as f32; 3])
        .collect();
    assert_eq!(saturated_pixels(&m, &rgb), 2);
}

/// A deterministic spread of values with a few glints.
fn values(n: usize, seed: u64) -> Vec<f32> {
    let mut x = seed;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let u = (x >> 11) as f64 / (1u64 << 53) as f64;
            (if u > 0.9995 { 50.0 } else { u }) as f32
        })
        .collect()
}

#[test]
fn the_bright_tail_is_the_exact_percentile() {
    let images: Vec<Vec<f32>> = (0..7).map(|s| values(97_531, s)).collect();
    let total: usize = images.iter().map(Vec::len).sum();
    let mut tail = BrightTail::new(AUTO_PERCENTILE, total);
    assert_eq!(tail.value(), None);
    for image in &images {
        tail.push(image.iter().copied());
    }
    let mut all: Vec<f32> = images.concat();
    all.sort_by(f32::total_cmp);
    let rank = (AUTO_PERCENTILE * total as f64).ceil() as usize;
    assert_eq!(tail.value(), Some(f64::from(all[rank - 1])));
    // The glints (0.05 %) do not set it.
    assert!(tail.value().unwrap() < 1.0);
    let mut one = BrightTail::new(0.5, 3);
    one.push([3.0, f32::NAN, 1.0]);
    assert_eq!(one.value(), Some(1.0));
}

#[test]
fn a_laser_frame_has_its_own_exposure_and_gain() {
    use etendue_synth::photometry::LaserFrame;
    let (optics, params) = imx174_lm25hc();
    let scene = photometric(Exposure::Fixed { exposure_s: 0.02 });
    // Without one, laser images take the scene images' model.
    let cam = CameraPhotometry::new(&scene, &optics, &params).unwrap();
    assert!(cam.laser_sensor_model().is_none());
    let p = Photometric {
        laser_frame: Some(LaserFrame {
            exposure_s: 90e-6,
            gain: 4.0,
        }),
        ..scene
    };
    let cam = CameraPhotometry::new(&p, &optics, &params).unwrap();
    let target = cam.sensor_model(0.02);
    let laser = cam.laser_sensor_model().unwrap();
    // 90 µs of the same rate; four times the DN per electron, so the top code at a quarter of
    // the well.
    assert_eq!(
        laser.electrons_per_unit,
        cam.electrons_per_radiance_s() * 90e-6
    );
    assert_eq!(
        laser.gain_dn_per_electron,
        4.0 * target.gain_dn_per_electron
    );
    assert!((laser.full_well_electrons - 32_000.0 / 4.0).abs() < 1e-9);
    assert_eq!(laser.read_noise_electrons, target.read_noise_electrons);
    // The same radiance reads (90 µs · 4) / 20 ms of its target-frame level: 0.018.
    let dn = |m: &etendue_synth::sensor::SensorModel| m.electrons_per_unit * m.gain_dn_per_electron;
    assert!((dn(&laser) / dn(&target) - 0.018).abs() < 1e-12);
    // A gain below 1 leaves the well as it is.
    let low = Photometric {
        laser_frame: Some(LaserFrame {
            exposure_s: 90e-6,
            gain: 0.5,
        }),
        ..p.clone()
    };
    let low = CameraPhotometry::new(&low, &optics, &params).unwrap();
    assert_eq!(
        low.laser_sensor_model().unwrap().full_well_electrons,
        32_000.0
    );
    // The document reads with a default gain of 1, and a bad one is refused.
    let frame: LaserFrame = serde_json::from_value(json!({"exposure_s": 9e-5})).unwrap();
    assert_eq!(frame.gain, 1.0);
    for bad in [
        json!({"exposure_s": 0.0}),
        json!({"exposure_s": 9e-5, "gain": -1.0}),
    ] {
        let bad = Photometric {
            laser_frame: Some(serde_json::from_value(bad).unwrap()),
            ..p.clone()
        };
        assert!(CameraPhotometry::new(&bad, &optics, &params).is_err());
    }
}
