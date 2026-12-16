//! Gate G24.2 (P24c), the pure-Rust half: the camera equation through the render path's own code.
//!
//! A canonical render of a uniform radiance `A` (W/(m²·sr)), what Blender gives for a camera that
//! sees only the world background, goes through the remap LUT, the falloff and the sensor model,
//! exactly as `etendue render --photometric` does. Then:
//!
//! 1. the mean electrons of a patch at the principal point against the closed form
//!    `A · r · t` (`r` the camera equation's rate on the axis, `t` the automatic exposure);
//! 2. the same at the four corners against `A · r · t · RI`: `RI = cos⁴ θ` from calibration-rs's
//!    back-projection for the untilted thin lens, the falloff of `etendue_core::photometry` for
//!    the tilted sensors (the examples' Scheimpflug tilt; and a thick lens tilted about one
//!    axis, `m_p ≈ 1.47`);
//! 3. with noise on, P4-6's photon-transfer procedure on the model the part builds.
//!
//! Each within 3 % (P4-6: 2 % on the gain). The sensor is noise-free in (1) and (2) apart from
//! shot noise, which a 16 × 16 patch averages to ~5e-4. The sensor is binned 4 × 4 (23.44 µm
//! pixels, 484 × 304) so the test runs in CI: the same field angles and f-number, 16 × fewer
//! pixels; the Blender run of the record (`etendue-cli/tests/g24_2_render.rs`) is full size.
//!
//! ```bash
//! cargo test -p etendue-synth --features images --release --test g24_2 -- --nocapture
//! ```
#![cfg(feature = "images")]

use std::path::Path;

use etendue_core::from_scene::derive;
use etendue_scene::{OpticsSpec, SensorPart};
use etendue_synth::images::{LinearImage, remap_image_box};
use etendue_synth::photometry::{
    AUTO_PERCENTILE, BrightTail, CameraPhotometry, Exposure, Photometric, apply_falloff, response,
};
use etendue_synth::{CanonicalCamera, CanonicalSpec, PixelCentre, remap_lut};
use nalgebra::Point2;
use serde_json::Value;
use vision_calibration_core::CameraParams;

const GATE: f64 = 0.03;
const RADIANCE: f32 = 0.35;
const PATCH: u32 = 16;
const BIN: u32 = 4;

fn example(path: &str) -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

/// The examples' IMX174 + LM25HC at f/4 focused at 0.5 m, binned `BIN × BIN`, with the lens's
/// pupil and gap and the sensor's tilt replaced.
fn camera(g: f64, e: f64, tilt: [f64; 2]) -> (OpticsSpec, CameraParams, [u32; 2]) {
    let cam = &example("examples/library/cameras/imx174_lm25hc.json")["camera"];
    let mut optics: OpticsSpec = serde_json::from_value(cam["optics"].clone()).unwrap();
    (optics.lens.principal_gap_m, optics.lens.entrance_pupil_m) = (g, e);
    optics.tilt_rad = tilt;
    optics.sensor.pixel_pitch_m *= f64::from(BIN);
    let mut params: CameraParams = serde_json::from_value(cam["params"].clone()).unwrap();
    params.intrinsics.cx /= f64::from(BIN);
    params.intrinsics.cy /= f64::from(BIN);
    let (params, _) = derive(&optics, &params).unwrap();
    let [w, h]: [u32; 2] = serde_json::from_value(cam["resolution"].clone()).unwrap();
    (optics, params, [w / BIN, h / BIN])
}

fn imx174(read_noise_e: f64, dark: f64) -> SensorPart {
    let mut part: SensorPart =
        serde_json::from_value(example("examples/library/sensors/imx174.json")["sensor"].clone())
            .unwrap();
    part.pixel_pitch_m *= f64::from(BIN);
    part.read_noise_e = Some(read_noise_e);
    part.dark_current_e_per_s = Some(dark);
    part
}

fn photometric(sensor: SensorPart, exposure: Exposure, prnu: f64) -> Photometric {
    Photometric {
        sensor,
        wavelength_nm: 550.0,
        lens_transmission: 0.9,
        exposure,
        bits: None,
        gain_dn_per_electron: None,
        black_level_dn: 64.0,
        prnu,
        rgb_weights: [0.2126, 0.7152, 0.0722],
        seed: 24,
        noiseless: false,
        optics: Default::default(),
        blur: Default::default(),
        laser_frame: None,
    }
}

/// The mean of `values` (row-major, `width` wide) over the `PATCH²` block at `[i0, j0]`.
fn patch_mean(values: impl Fn(usize) -> f64, width: u32, [i0, j0]: [u32; 2]) -> f64 {
    let mut sum = 0.0;
    for j in j0..j0 + PATCH {
        for i in i0..i0 + PATCH {
            sum += values(j as usize * width as usize + i as usize);
        }
    }
    sum / f64::from(PATCH * PATCH)
}

fn measure(name: &str, (optics, params, res): (OpticsSpec, CameraParams, [u32; 2])) {
    let auto = Exposure::Auto {
        fill: 0.7,
        min_s: 1e-6,
        max_s: 1.0,
    };
    let cam =
        CameraPhotometry::new(&photometric(imx174(0.0, 0.0), auto, 0.0), &optics, &params).unwrap();
    // The render path: canonical render, remap with the box filter, falloff, exposure, sensor.
    let spec = CanonicalSpec {
        supersample: 2.0,
        ..CanonicalSpec::default()
    };
    let canonical = CanonicalCamera::cover(&params, res, &spec, PixelCentre::Integer).unwrap();
    let lut = remap_lut(&params, res, &canonical).unwrap();
    let [cw, ch] = canonical.resolution;
    let mut render = LinearImage::black(cw, ch);
    render.rgb.fill(RADIANCE);
    let mut image = remap_image_box(&render, &lut, 2);
    let falloff = cam.falloff_map(res, PixelCentre::Integer);
    apply_falloff(&mut image.rgb, &falloff);
    let weights = [0.2126, 0.7152, 0.0722];
    let mut tail = BrightTail::new(AUTO_PERCENTILE, falloff.len());
    tail.push(response(&image.rgb, &weights).map(|r| r as f32));
    let t = cam.exposure(tail.value());
    let model = cam.sensor_model(t.exposure_s);
    let raw = model
        .expose(&image.rgb, image.width, image.height, 0)
        .unwrap();
    let electrons =
        |k: usize| (f64::from(raw.dn[k]) - model.black_level_dn) / model.gain_dn_per_electron;

    let rate = cam.electrons_per_radiance_s();
    let closed = f64::from(RADIANCE) * rate * t.exposure_s;
    println!(
        "{name}: r = {rate:.6e} e⁻/s per W/(m²·sr), A = {RADIANCE}, t = {:.6e} s{}, A·r·t = {closed:.2} e⁻",
        t.exposure_s,
        if t.clamped.is_some() {
            " (clamped)"
        } else {
            ""
        }
    );
    let [w, h] = res;
    let [cx, cy] = cam.camera().optics().principal_point();
    let centre = [cx as u32 - PATCH / 2, cy as u32 - PATCH / 2];
    let corners = [
        ("top-left", [0, 0]),
        ("top-right", [w - PATCH, 0]),
        ("bottom-left", [0, h - PATCH]),
        ("bottom-right", [w - PATCH, h - PATCH]),
    ];
    let untilted_thin = optics.tilt_rad == [0.0, 0.0] && optics.lens.entrance_pupil_m == 0.0;
    // The falloff the closed form expects: cos⁴θ from the back-projection, or photometry's.
    let model_cam = params.build().unwrap();
    let ri = |k: usize| -> f64 {
        let (i, j) = ((k % w as usize) as f64, (k / w as usize) as f64);
        if untilted_thin {
            let d = model_cam.backproject_pixel(&Point2::new(i, j)).direction;
            let tan2 = (d.x * d.x + d.y * d.y) / (d.z * d.z);
            (1.0 / (1.0 + tan2)).powi(2)
        } else {
            etendue_core::photometry::relative_illumination(cam.camera(), &Point2::new(i, j))
        }
    };
    let mut worst: f64 = 0.0;
    for (label, at, with_falloff) in
        std::iter::once(("centre", centre, false)).chain(corners.iter().map(|&(l, a)| (l, a, true)))
    {
        let got = patch_mean(electrons, w, at);
        let falloff = if with_falloff {
            patch_mean(ri, w, at)
        } else {
            1.0
        };
        let want = closed * falloff;
        let err = got / want - 1.0;
        worst = worst.max(err.abs());
        println!(
            "  {label:12} RI {falloff:.5}  measured {got:9.2} e⁻  closed form {want:9.2} e⁻  {:+.3} %",
            100.0 * err
        );
    }
    println!("  worst {:.3} % (gate {} %)", 100.0 * worst, 100.0 * GATE);
    assert!(worst <= GATE, "{name}: {:.3} %", 100.0 * worst);
}

#[test]
fn g24_2_camera_equation_through_the_render_path() {
    measure("untilted thin lens", camera(0.0, 0.0, [0.0, 0.0]));
    measure(
        "Scheimpflug [0.05, -0.01] rad",
        camera(0.0, 0.0, [0.05, -0.01]),
    );
    measure(
        "thick lens, m_p 1.47, tilt [0.06, 0]",
        camera(0.004, 0.008, [0.06, 0.0]),
    );
}

/// P4-6's procedure (`tests/ptc.rs`) on the model the IMX174 part builds: EMVA two-frame
/// photon transfer, the gain within 2 %.
#[test]
fn g24_2_photon_transfer_on_the_parts_model() {
    let (optics, params, _) = camera(0.0, 0.0, [0.0, 0.0]);
    let exposure = Exposure::Fixed { exposure_s: 2e-3 };
    let cam = CameraPhotometry::new(
        &photometric(imx174(6.0, 5.0), exposure, 0.01),
        &optics,
        &params,
    )
    .unwrap();
    let m = cam.sensor_model(2e-3);
    let (w, h) = (256u32, 256u32);
    let n = (w * h) as usize;
    let step = 0.06 * m.full_well_electrons / m.electrons_per_unit;
    let mut points = Vec::new();
    for level in 0..12u64 {
        let rgb = vec![(level as f64 * step) as f32; 3 * n];
        let a = m.expose(&rgb, w, h, 2 * level).unwrap();
        let b = m.expose(&rgb, w, h, 2 * level + 1).unwrap();
        let (mut sum, mut diff, mut diff2) = (0.0_f64, 0.0_f64, 0.0_f64);
        for (x, y) in a.dn.iter().zip(&b.dn) {
            let (x, y) = (f64::from(*x), f64::from(*y));
            sum += x + y;
            diff += x - y;
            diff2 += (x - y) * (x - y);
        }
        let mean = sum / (2.0 * n as f64) - m.black_level_dn;
        let var = (diff2 / n as f64 - (diff / n as f64).powi(2)) / 2.0;
        points.push((mean, var));
    }
    let k = points.len() as f64;
    let (mx, my) = (
        points.iter().map(|p| p.0).sum::<f64>() / k,
        points.iter().map(|p| p.1).sum::<f64>() / k,
    );
    let slope = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum::<f64>()
        / points.iter().map(|p| (p.0 - mx).powi(2)).sum::<f64>();
    let err = slope / m.gain_dn_per_electron - 1.0;
    println!(
        "PTC on the IMX174 part: K̂ = {slope:.6} DN/e⁻, configured {:.6} ({:+.3} %)",
        m.gain_dn_per_electron,
        100.0 * err
    );
    assert!(err.abs() <= 0.02);
}
