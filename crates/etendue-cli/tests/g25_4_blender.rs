//! Gate G25.4 (P25b, a rung that needs a local Blender): Cycles' own thin-lens depth of field
//! against the production blur, untilted. σ within 3 %.
//!
//! A chessboard print (6×8 inner corners, 8 mm squares) 0.4 m in front of a 12 mm f/2.8 thin lens
//! on 5 µm pixels (640×480, the sensor untilted, `m_p = 1`), as an emissive texture
//! (`g25/dof.py`). Cycles renders it at 2× supersampling, sharp and with depth of field focused
//! beyond it (the print's defocus σ about 1.5 and 3 px), each focus with its own pinhole (a refocused
//! lens changes its image distance) and its own sharp render. The production path blurs the sharp
//! render (`BlurCamera::field` over the print's plane, `BlurOperator::apply_supersampled` at 2,
//! no Gaussian: Cycles has no diffraction); the depth-of-field render is boxed down to the
//! camera's pixels. Both images carry the same pixel filter and texture, so they differ by the
//! blur alone. calibration-rs detects both (blur measurement on); per feature, the σ it measures
//! on the production image must be within 3 % of the one on Cycles' (the mean ratio; the spread
//! is printed).
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_4_blender -- --ignored --nocapture
//! ```

#[path = "g25/pattern.rs"]
mod pattern;

use std::path::{Path, PathBuf};
use std::process::Command;

use etendue_cli::render::Blender;
use etendue_core::optics::{Lens, PhysicalCamera, PupilWeighting};
use etendue_scene::TargetGeometry;
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface};
use etendue_synth::images::{LinearImage, read_exr_combined};
use etendue_synth::sensor::RawImage;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
use serde_json::json;
use vision_calibration_core::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};
use vision_calibration_dataset::{DetectorSpec, TargetSpec};
use vision_calibration_detect::{Feature, GrayImageView};
use vision_calibration_pipeline::dataset_runner::detect_target;

use pattern::{INK, PAPER, Pattern};

const SIZE: [u32; 2] = [640, 480];
const SCALE: u32 = 2;
const PITCH_M: f64 = 5e-6;
const FOCAL_M: f64 = 0.012;
const F_NUMBER: f64 = 2.8;
const DISTANCE_M: f64 = 0.4;
const SIGMAS: [f64; 2] = [1.5, 3.0];
const SAMPLES: u32 = 1024;
/// The texture's texel, m.
const TEXEL_M: f64 = 4e-5;
const GATE: f64 = 0.03;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn camera(focus_m: f64) -> PhysicalCamera {
    let as_built = CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 1.0,
            fy: 1.0,
            cx: f64::from(SIZE[0] - 1) / 2.0,
            cy: f64::from(SIZE[1] - 1) / 2.0,
        },
    );
    PhysicalCamera::new(
        Lens::new(FOCAL_M, F_NUMBER),
        PITCH_M,
        focus_m,
        [0.0, 0.0],
        &as_built,
    )
    .unwrap()
}

/// The print in the projection frame: facing the camera, `DISTANCE_M` down its axis, upright.
fn proj_se3_plane() -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(0.0, 0.0, DISTANCE_M),
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
    )
}

/// The uniform-pupil σ of the print's centre with the camera focused at `focus_m` (datum).
fn sigma(focus_m: f64) -> f64 {
    let c = camera(focus_m);
    let o = c.optics();
    let m = o.mech_se3_projection() * Point3::new(0.0, 0.0, DISTANCE_M);
    o.defocus_footprint(&m, &PupilWeighting::Uniform)
        .unwrap()
        .sigma_px()
}

/// The focus beyond the print that gives it a σ of `target`.
fn focus_for(target: f64) -> f64 {
    // The focus that puts the print in focus, then beyond it.
    let (mut lo, mut hi) = (0.1, 2.0);
    for _ in 0..200 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if sigma(a) < sigma(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    let (mut a, mut b) = (0.5 * (lo + hi), 50.0);
    for _ in 0..200 {
        let mid = 0.5 * (a + b);
        if sigma(mid) < target {
            a = mid;
        } else {
            b = mid;
        }
    }
    0.5 * (a + b)
}

/// Where the camera focused at `focus_m` (datum) is sharp: the distance from its entrance pupil.
fn focus_from_pupil(focus_m: f64) -> f64 {
    let c = camera(focus_m);
    let o = c.optics();
    let plane = o.plane_of_best_focus();
    let p = o.mech_se3_projection().inverse() * plane.point;
    p.z
}

fn gray(v: &[f64]) -> Vec<u8> {
    v.iter()
        .map(|x| (x / (PAPER / 0.9) * 255.0).round().clamp(0.0, 255.0) as u8)
        .collect()
}

/// The mean of each `scale × scale` block of `img`'s first channel: a `scale`-times supersampled
/// render integrated over each pixel.
fn box_mono(img: &LinearImage, scale: u32) -> Vec<f64> {
    let (w, h) = (img.width / scale, img.height / scale);
    let mut out = vec![0.0; (w * h) as usize];
    for y in 0..h * scale {
        for x in 0..w * scale {
            out[((y / scale) * w + x / scale) as usize] +=
                f64::from(img.rgb[3 * (y * img.width + x) as usize]);
        }
    }
    let n = f64::from(scale * scale);
    out.iter_mut().for_each(|v| *v /= n);
    out
}

fn mono(img: &LinearImage) -> Vec<f64> {
    img.rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| f64::from(c[0]))
        .collect()
}

fn detect(spec: &TargetSpec, image: &[f64]) -> Vec<Feature> {
    let detector: DetectorSpec = serde_json::from_value(json!({"measure_blur": true})).unwrap();
    let g = gray(image);
    detect_target(
        GrayImageView::new(SIZE[0], SIZE[1], &g).unwrap(),
        spec,
        Some(&detector),
    )
    .unwrap()
}

fn sigma_of(psf: [f64; 3]) -> f64 {
    (0.5 * (psf[0] + psf[2])).max(0.0).sqrt()
}

#[test]
#[ignore = "needs Blender (G25.4)"]
fn g25_4_cycles_depth_of_field_against_the_production_blur() {
    let blender = Blender::find(None, &[&root()]).unwrap();
    println!("Blender {}", blender.version);
    let dir = root().join("target/g25_4");
    std::fs::create_dir_all(&dir).unwrap();
    let geometry: TargetGeometry = serde_json::from_value(json!({
        "type": "board",
        "board": { "kind": "chessboard", "rows": 6, "cols": 8, "square_size_m": 0.008 }
    }))
    .unwrap();
    let spec = TargetSpec::chessboard(6, 8, 0.008);
    let pattern = Pattern::new(etendue_synth::board::layout(&geometry).unwrap().unwrap());

    // The texture: the visible plane and a margin, each texel the print's mean over its area.
    let sharp_camera = camera(focus_for(SIGMAS[0]));
    let fx = sharp_camera.pinhole().intrinsics.fx;
    let extent = [
        1.3 * f64::from(SIZE[0]) / fx * DISTANCE_M,
        1.3 * f64::from(SIZE[1]) / fx * DISTANCE_M,
    ];
    let (tw, th) = (
        (extent[0] / TEXEL_M).round() as u32,
        (extent[1] / TEXEL_M).round() as u32,
    );
    let extent = [f64::from(tw) * TEXEL_M, f64::from(th) * TEXEL_M];
    let n = 3;
    let texture = RawImage {
        width: tw,
        height: th,
        bits: 16,
        dn: (0..th * tw)
            .map(|k| {
                let (col, row) = (f64::from(k % tw), f64::from(k / tw));
                let mut sum = 0.0;
                for b in 0..n {
                    for a in 0..n {
                        let x = -0.5 * extent[0]
                            + (col + (f64::from(a) + 0.5) / f64::from(n)) * TEXEL_M;
                        let y =
                            0.5 * extent[1] - (row + (f64::from(b) + 0.5) / f64::from(n)) * TEXEL_M;
                        sum += pattern.radiance([x, y]);
                    }
                }
                (sum / f64::from(n * n) * 65535.0).round() as u16
            })
            .collect(),
    };
    let texture_path = dir.join("print.png");
    etendue_synth::images::write_png_raw(&texture, &texture_path).unwrap();

    // The renders, per σ: sharp and with Cycles' depth of field, through that focus's pinhole (a
    // refocused unit-focusing lens changes its image distance, so its fx, by up to 1 %).
    let mut renders = Vec::new();
    let mut cases = Vec::new();
    for (k, s) in SIGMAS.iter().enumerate() {
        let focus = focus_for(*s);
        let cam = camera(focus);
        let fx_k = cam.pinhole().intrinsics.fx;
        let lens_mm = fx_k * 36.0 / f64::from(SIZE[0]);
        let pupil = cam.optics().entrance_pupil_diameter_m();
        let from_pupil = focus_from_pupil(focus);
        renders.push(
            json!({"path": dir.join(format!("sharp_{k}.exr")), "lens_mm": lens_mm, "dof": null}),
        );
        renders.push(json!({
            "path": dir.join(format!("dof_{k}.exr")),
            "lens_mm": lens_mm,
            "dof": {"focus_m": from_pupil, "fstop": lens_mm * 1e-3 / pupil},
        }));
        cases.push((*s, focus, fx_k, from_pupil, pupil));
    }
    let args = json!({
        "texture": texture_path,
        "extent_m": extent,
        "distance_m": DISTANCE_M,
        "width": SIZE[0] * SCALE,
        "height": SIZE[1] * SCALE,
        "samples": SAMPLES,
        "seed": 25,
        "renders": renders,
    });
    let args_path = dir.join("args.json");
    std::fs::write(&args_path, serde_json::to_string_pretty(&args).unwrap()).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/g25/dof.py");
    let t = std::time::Instant::now();
    let status = Command::new(&blender.exe)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(&script)
        .arg("--")
        .arg(&args_path)
        .status()
        .unwrap();
    assert!(status.success(), "Blender failed");
    println!(
        "Blender: {} renders in {:.0} s",
        renders.len(),
        t.elapsed().as_secs_f64()
    );

    let mut worst: f64 = 0.0;
    for (k, (s, focus, fx_k, from_pupil, pupil)) in cases.iter().enumerate() {
        // The production path: this focus's camera, on its own sharp render.
        let cam = camera(*focus);
        let sharp = read_exr_combined(&dir.join(format!("sharp_{k}.exr"))).unwrap();
        let blur = BlurCamera::new(cam.optics().clone(), cam.pinhole(), SIZE[0], SIZE[1]).unwrap();
        let surface = BlurSurface {
            camera_se3_surface: proj_se3_plane(),
            half_size_m: [10.0, 10.0],
        };
        let (field, _) = blur.field(&[surface], None).unwrap();
        let production = mono(
            &BlurOperator::new(0.0)
                .apply_supersampled(&sharp, &field, SCALE)
                .unwrap(),
        );
        let cycles = box_mono(
            &read_exr_combined(&dir.join(format!("dof_{k}.exr"))).unwrap(),
            SCALE,
        );
        let (mut max, mut sum, mut count) = (0.0_f64, 0.0, 0usize);
        let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
        for y in 16..h - 16 {
            for x in 16..w - 16 {
                let d = (production[y * w + x] - cycles[y * w + x]).abs();
                max = max.max(d);
                sum += d * d;
                count += 1;
            }
        }
        let c = PAPER - INK;
        let a = detect(&spec, &cycles);
        let b = detect(&spec, &production);
        let mut ratios = Vec::new();
        for fa in &a {
            let Some(fb) = b.iter().find(|f| f.world_xyz == fa.world_xyz) else {
                continue;
            };
            if let (Some(ba), Some(bb)) = (fa.blur, fb.blur) {
                ratios.push(sigma_of(bb.psf_px) / sigma_of(ba.psf_px));
            }
        }
        let mean = ratios.iter().sum::<f64>() / ratios.len().max(1) as f64;
        let sd = (ratios.iter().map(|r| (r - mean).powi(2)).sum::<f64>()
            / ratios.len().max(1) as f64)
            .sqrt();
        let (lo, hi) = ratios
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), r| (l.min(*r), h.max(*r)));
        let sigma_cycles = a
            .iter()
            .filter_map(|f| f.blur.map(|b| sigma_of(b.psf_px)))
            .sum::<f64>()
            / a.len().max(1) as f64;
        worst = worst.max((mean - 1.0).abs());
        println!(
            "G25.4 {}",
            json!({
                "sigma_model_px": s, "focus_datum_m": focus, "focus_pupil_m": from_pupil,
                "fx": fx_k, "pupil_m": pupil,
                "features": {"cycles": a.len(), "production": b.len(), "matched": ratios.len()},
                "sigma_detected_cycles_px": sigma_cycles,
                "ratio_mean": mean, "ratio_sd": sd, "ratio_min": lo, "ratio_max": hi,
                "image_max": max / c, "image_rms": (sum / count as f64).sqrt() / c,
            })
        );
        assert!(!ratios.is_empty(), "no feature detected in both images");
    }
    println!(
        "G25.4 summary {}",
        json!({"worst": worst, "gate": GATE, "pass": worst <= GATE})
    );
    assert!(worst <= GATE, "σ differs by {worst} > {GATE}");
}
