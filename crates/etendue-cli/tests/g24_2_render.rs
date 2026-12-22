//! Gate G24.2 (P24c), the Blender half: the camera equation on real Cycles renders.
//!
//! Two cameras that see only the world background (`g24_2/cell.rs`: the IMX174 + LM25HC at f/4,
//! untilted and with the laser Scheimpflug example's tilt) are rendered with `--ambient A`, so the
//! EXR's radiance is `A` W/(m²·sr) at every pixel, and exposed by `etendue render --photometric`
//! (automatic exposure, read noise and dark current from the part, PRNU 0). Then:
//!
//! 1. the EXR's radiance against `A`;
//! 2. the mean electrons of a 64 × 64 patch at the principal point, `(DN − black) / K`, against
//!    the closed form `A · r · t` (`r` and `t` from `photometric_report.json`);
//! 3. the same at the four corners against `A · r · t · RI`: `RI = cos⁴ θ` from the camera
//!    model's back-projection untilted, `etendue_core::photometry`'s falloff tilted.
//!
//! Each within 3 %.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g24_2_render -- --ignored --nocapture
//! ```

use etendue_cli::progress::Control;
use etendue_cli::render::photometric::{PhotometricReport, REPORT, read};
use etendue_cli::render::{self, Blender, RenderOptions};
use etendue_cli::{bake_file, load};
use etendue_core::from_scene::physical_camera;
use etendue_core::photometry::relative_illumination;
use etendue_core::radiometry::photon_energy_j;
use etendue_kinematics::BakeOptions;
use etendue_synth::images::{read_exr_combined, read_png_raw};
use nalgebra::Point2;
use serde_json::json;

#[path = "g24_2/cell.rs"]
mod cell;

const GATE: f64 = 0.03;
const AMBIENT: f64 = 0.35;
const PATCH: u32 = 64;

#[test]
#[ignore = "needs Blender"]
fn g24_2_camera_equation_on_blender_renders() {
    let dir = cell::root().join("target/g24_2");
    let exposure = json!({"type": "auto", "fill": 0.7, "min_s": 1e-6, "max_s": 1.0});
    let [scene, scenario, doc] = cell::write(&dir, exposure, 1);
    let loaded = load(&scene).unwrap();
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    let blender = Blender::find(None, &[&cell::root()]).unwrap();
    println!("Blender {}", blender.version);
    let settings = read(&doc).unwrap();
    let options = RenderOptions {
        output: dir.clone(),
        samples: 4,
        seed: 0,
        cpu: true,
        supersample: 2.0,
        exposure: 1.0,
        ambient: Some(AMBIENT),
        cameras: Vec::new(),
        sensor: None,
        photometric: Some(settings.clone()),
        laser_ambient: 0.1,
        enclosure_light: etendue_cli::render::EnclosureLight::FinalGather,
        reuse: None,
    };
    let quiet = |_: etendue_cli::progress::Progress| {};
    render::run(
        &loaded,
        &baked,
        &blender,
        &options,
        &Control::new(&quiet, None),
    )
    .unwrap();
    let report: PhotometricReport =
        serde_json::from_str(&std::fs::read_to_string(dir.join(REPORT)).unwrap()).unwrap();

    let mut worst: f64 = 0.0;
    for c in &loaded.scene.cameras {
        let r = report.cameras.iter().find(|r| r.camera == c.id).unwrap();
        let exr = read_exr_combined(&dir.join(format!("exr/{}/cap_000.exr", c.id))).unwrap();
        let (lo, hi) = exr
            .rgb
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        let t = r.exposure.exposure_s;
        let closed = AMBIENT * r.electrons_per_radiance_s * t;
        // The paraxial camera equation by hand, untilted: T·QE·π/(4N_w²)·pitch²/(hc/λ).
        let optics = &loaded.optics[&c.id];
        let pitch = optics.sensor.pixel_pitch_m;
        let by_hand = settings.lens_transmission * r.qe * std::f64::consts::PI
            / (4.0 * r.working_f_number.powi(2))
            * pitch
            * pitch
            / photon_energy_j(settings.wavelength_nm * 1e-9);
        println!(
            "{}: EXR radiance in [{lo}, {hi}] (A = {AMBIENT}); r = {:.6e} e⁻/s per W/(m²·sr) \
             (π/(4N_w²) by hand: {by_hand:.6e}), N_w = {:.4}, QE {:.4}; t = {t:.6e} s{}; \
             K = {:.6} DN/e⁻; A·r·t = {closed:.1} e⁻",
            c.id,
            r.electrons_per_radiance_s,
            r.working_f_number,
            r.qe,
            if r.exposure.clamped.is_some() {
                " (clamped)"
            } else {
                ""
            },
            r.gain_dn_per_electron,
        );
        assert!((f64::from(lo) - AMBIENT).abs() < 1e-6 && (f64::from(hi) - AMBIENT).abs() < 1e-6);

        let png = read_png_raw(&dir.join(format!("images/{}/cap_000.png", c.id))).unwrap();
        let shift = 16 - r.bits;
        let electrons = |k: usize| {
            (f64::from(png.dn[k] >> shift) - settings.black_level_dn) / r.gain_dn_per_electron
        };
        let [w, h] = c.resolution;
        let cam = physical_camera(optics, &c.params).unwrap();
        let model = c.params.build().unwrap();
        let untilted = optics.tilt_rad == [0.0, 0.0];
        let ri = |k: usize| -> f64 {
            let p = Point2::new((k % w as usize) as f64, (k / w as usize) as f64);
            if untilted {
                let d = model.backproject_pixel(&p).direction;
                (1.0 / (1.0 + (d.x * d.x + d.y * d.y) / (d.z * d.z))).powi(2)
            } else {
                relative_illumination(&cam, &p)
            }
        };
        let mean = |f: &dyn Fn(usize) -> f64, [i0, j0]: [u32; 2]| {
            let mut sum = 0.0;
            for j in j0..j0 + PATCH {
                for i in i0..i0 + PATCH {
                    sum += f(j as usize * w as usize + i as usize);
                }
            }
            sum / f64::from(PATCH * PATCH)
        };
        let [cx, cy] = cam.optics().principal_point();
        let patches = [
            ("centre", [cx as u32 - PATCH / 2, cy as u32 - PATCH / 2]),
            ("top-left", [0, 0]),
            ("top-right", [w - PATCH, 0]),
            ("bottom-left", [0, h - PATCH]),
            ("bottom-right", [w - PATCH, h - PATCH]),
        ];
        let mut max_ri: f64 = 0.0;
        for k in (0..(w * h) as usize).step_by(7) {
            max_ri = max_ri.max(ri(k));
        }
        for (label, at) in patches {
            let falloff = if label == "centre" {
                1.0
            } else {
                mean(&ri, at)
            };
            let got = mean(&electrons, at);
            let want = closed * falloff;
            let err = got / want - 1.0;
            worst = worst.max(err.abs());
            println!(
                "  {label:12} RI {falloff:.5}  measured {got:9.1} e⁻  closed form {want:9.1} e⁻  {:+.3} %",
                100.0 * err
            );
        }
        println!(
            "  min falloff {:.5}, max falloff {max_ri:.5}, saturated {:?}",
            r.min_falloff, r.saturated_fraction
        );
    }
    println!("worst {:.3} % (gate {} %)", 100.0 * worst, 100.0 * GATE);
    assert!(worst <= GATE);
}
