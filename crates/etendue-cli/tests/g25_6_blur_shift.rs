//! Gate G25.6 (P25b): ideal optics through render → blur → detect → calibrate, with
//! calibration-rs's blur-shift model on, estimate a blur shift |c| ≤ 0.02 per camera.
//!
//! The cell is `examples/closed_loop_ur5e` (a two-camera rig on a UR5e's flange, a 6×9 chessboard
//! of 20 mm squares on the table, 24 captures) with ideal optics: no distortion, a thin lens of
//! the cameras' focal length on 5.86 µm pixels at f/2.8, the sensors tilted (Scheimpflug) by a few
//! degrees, all focused nearer than the board so that the median view has a defocus σ of about
//! 1.5 px. Each view is imaged by
//!
//! - the chief-ray projection of the board's print, each sub-pixel integrated over its area at
//!   2× supersampling (`etendue_synth::blur::reference::Planar::raster`, as the box remap of a
//!   supersampled render gives it), then
//! - the production blur (`BlurCamera::field` over the board's plane, `BlurOperator`, the Airy
//!   Gaussian at 550 nm), written as 12-bit PNGs without noise.
//!
//! calibration-rs detects the chessboard with its blur measurement on and calibrates the rig
//! hand-eye with `target.blur_shift: {}` and a Scheimpflug sensor model. Ideal optics shift no
//! feature with its blur (beyond the footprint's own centroid, which the field holds), so the
//! estimated `c` must vanish.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_6_blur_shift -- --ignored --nocapture
//! ```

#[path = "g25/pattern.rs"]
mod pattern;

use std::path::{Path, PathBuf};

use etendue_cli::{bake_file, gt, load};
use etendue_core::from_scene::{derive, physical_camera};
use etendue_core::optics::{PhysicalCamera, PupilWeighting};
use etendue_kinematics::BakeOptions;
use etendue_scene::{OpticsSpec, TargetGeometry};
use etendue_synth::blur::reference::{Fill, Planar};
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::images::{LinearImage, write_png_raw};
use etendue_synth::sensor::RawImage;
use nalgebra::Isometry3;
use serde_json::{Value, json};
use vision_calibration_core::{CameraParams, DistortionParams};
use vision_calibration_dataset::{DatasetSpec, DetectorSpec};
use vision_calibration_pipeline::dataset_runner::DatasetRun;

use pattern::{PAPER, Pattern};

const PITCH_M: f64 = 5.86e-6;
const F_NUMBER: f64 = 2.8;
/// The sensors' tilts (calibration-rs's `tilt_x`, `tilt_y`), rad.
const TILTS: [[f64; 2]; 2] = [[0.06, -0.02], [-0.04, 0.03]];
/// The sensors' tilts: [`TILTS`], or none with `G25_6_UNTILTED=1` (a diagnostic, not the gate:
/// what the cameras estimate without the tilt's footprint centroid).
fn tilts() -> [[f64; 2]; 2] {
    if std::env::var("G25_6_UNTILTED").as_deref() == Ok("1") {
        [[0.0; 2]; 2]
    } else {
        TILTS
    }
}

/// The pixels around each frame the blur reads (the CLI's default).
const MARGIN: u32 = etendue_synth::photometry::DEFAULT_BLUR_MARGIN_PX;
const SCALE: u32 = 2;
const SUB: u32 = 3;
const MEDIAN_SIGMA_PX: f64 = 1.5;
const WAVELENGTH_M: f64 = 550e-9;
const BITS: u32 = 12;
const GATE: f64 = 0.02;
const MIN_SPREAD: f64 = 0.05;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The example's scene with ideal, tilted optics focused at `focus_m` (from the image plane),
/// written to `dir`.
fn scene(dir: &Path, focus_m: f64) -> PathBuf {
    let example = root().join("examples/closed_loop_ur5e");
    let mut v: Value =
        serde_json::from_str(&std::fs::read_to_string(example.join("scene.json")).unwrap())
            .unwrap();
    for r in v["robots"].as_array_mut().unwrap() {
        let manifest = example.join(r["manifest"].as_str().unwrap());
        r["manifest"] = json!(manifest.to_string_lossy());
    }
    for (c, tilt) in v["cameras"].as_array_mut().unwrap().iter_mut().zip(tilts()) {
        let mut params: CameraParams = serde_json::from_value(c["params"].clone()).unwrap();
        params.distortion = DistortionParams::None;
        let optics: OpticsSpec = serde_json::from_value(json!({
            "sensor": {"name": "G25.6", "pixel_pitch_m": PITCH_M},
            "lens": {
                "name": "ideal",
                "focal_length_m": params.intrinsics.fx * PITCH_M,
                "f_number": F_NUMBER,
                "principal_gap_m": 0.0,
                "entrance_pupil_m": 0.0,
                "focusing": {"type": "unit"}
            },
            "focus_distance_m": focus_m,
            "tilt_rad": tilt,
        }))
        .unwrap();
        let (params, _) = derive(&optics, &params).unwrap();
        c["params"] = serde_json::to_value(params).unwrap();
        c["optics"] = serde_json::to_value(optics).unwrap();
    }
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("scene.json");
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    path
}

/// The scene at `focus_m`, its ground truth and dataset written to `dir`; its cameras.
fn truth(dir: &Path, focus_m: f64) -> (GroundTruth, Vec<PhysicalCamera>, TargetGeometry) {
    let loaded = load(&scene(dir, focus_m)).unwrap();
    let scenario = root().join("examples/closed_loop_ur5e/scenario.json");
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    gt::write(&loaded, &baked, dir).unwrap();
    let gt: GroundTruth =
        serde_json::from_str(&std::fs::read_to_string(dir.join("gt.json")).unwrap()).unwrap();
    let cameras = gt
        .cameras
        .iter()
        .map(|c| {
            let spec = loaded.scene.cameras.iter().find(|s| s.id == c.id).unwrap();
            physical_camera(&loaded.optics[&c.id], &spec.params).unwrap()
        })
        .collect();
    (gt, cameras, loaded.scene.targets[0].geometry.clone())
}

/// The target's pose in each view's projection frame, with the view's camera index.
fn views(gt: &GroundTruth) -> Vec<(usize, Isometry3<f64>, String)> {
    let mut out = Vec::new();
    for capture in &gt.captures {
        for view in &capture.views {
            let k = gt.cameras.iter().position(|c| c.id == view.camera).unwrap();
            out.push((
                k,
                view.world_se3_camera.inverse() * capture.world_se3_target,
                view.image.clone(),
            ));
        }
    }
    out
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The uniform-pupil σ at the board's centre, per view.
fn centre_sigmas(
    cameras: &[PhysicalCamera],
    views: &[(usize, Isometry3<f64>, String)],
) -> Vec<f64> {
    views
        .iter()
        .map(|(k, plane, _)| {
            let optics = cameras[*k].optics();
            let m = optics.mech_se3_projection() * nalgebra::Point3::from(plane.translation.vector);
            optics
                .defocus_footprint(&m, &PupilWeighting::Uniform)
                .map_or(f64::NAN, |f| f.sigma_px())
        })
        .collect()
}

#[test]
#[ignore = "G25.6: renders 48 1280×1024 images and calibrates (release, a few minutes)"]
fn g25_6_ideal_optics_estimate_no_blur_shift() {
    let dir = root().join("target/g25_6");
    let _ = std::fs::remove_dir_all(&dir);
    // The focus: nearer than the board, the median view's centre at MEDIAN_SIGMA_PX.
    let (gt, cameras, _) = truth(&dir, 1.0);
    let depths: Vec<f64> = views(&gt)
        .iter()
        .map(|(_, p, _)| p.translation.vector.z)
        .collect();
    let (near, far) = depths
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(*z), b.max(*z)));
    println!(
        "board centre depths {near:.3} … {far:.3} m over {} views",
        depths.len()
    );
    let at = |focus: f64| {
        let (gt, cameras, _) = truth(&dir, focus);
        median(centre_sigmas(&cameras, &views(&gt)))
    };
    let _ = cameras;
    let (mut lo, mut hi) = (0.3 * near, 0.95 * near);
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if at(mid) > MEDIAN_SIGMA_PX {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let focus = 0.5 * (lo + hi);
    let (gt, cameras, geometry) = truth(&dir, focus);
    let views = views(&gt);
    let sigmas = centre_sigmas(&cameras, &views);
    let (s_lo, s_hi) = sigmas
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), s| (a.min(*s), b.max(*s)));
    println!(
        "focus {focus:.4} m: board-centre σ {s_lo:.2} … {s_hi:.2} px (median {:.2})",
        median(sigmas.clone())
    );

    // Render.
    let pattern = Pattern::new(etendue_synth::board::layout(&geometry).unwrap().unwrap());
    let radiance = |p: [f64; 2]| pattern.radiance(p);
    let mut seconds = Vec::new();
    for (k, plane, image) in &views {
        let camera = &cameras[*k];
        let optics = camera.optics().clone();
        let [w, h] = gt.cameras[*k].resolution;
        let planar = Planar {
            optics: &optics,
            mech_se3_plane: optics.mech_se3_projection() * plane,
            radiance: &radiance,
            fill: Fill::Lambertian,
        };
        // The production path over the frame and a margin, as `etendue render` blurs.
        let blur = BlurCamera::with_margin(&optics, camera.pinhole(), w, h, MARGIN).unwrap();
        let surface = BlurSurface {
            camera_se3_surface: *plane,
            half_size_m: [10.0, 10.0],
        };
        let raster = planar
            .raster(w, h, 2 * SCALE, SUB, MARGIN + 2)
            .unwrap_or_else(|e| panic!("{image}: {e}"));
        let sharp = raster.sharp(2).unwrap().pixels_with_margin(SCALE, MARGIN);
        let mut input = LinearImage::black((w + 2 * MARGIN) * SCALE, (h + 2 * MARGIN) * SCALE);
        for (i, v) in sharp.iter().enumerate() {
            input.rgb[3 * i..3 * i + 3].copy_from_slice(&[*v as f32; 3]);
        }
        let t = std::time::Instant::now();
        let (field, _) = blur.field(&[surface], None).unwrap();
        let operator = BlurOperator::new(blur.gaussian_sigma_px(WAVELENGTH_M, 0.0));
        assert!(operator.reach_px(&field) <= f64::from(MARGIN));
        let out = operator
            .apply_with_margin(&input, &field, SCALE, MARGIN)
            .unwrap();
        seconds.push(t.elapsed().as_secs_f64());
        let full = f64::from((1u32 << BITS) - 1);
        let raw = RawImage {
            width: w,
            height: h,
            bits: BITS,
            dn: out
                .rgb
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| {
                    (f64::from(c[0]) / (PAPER / 0.9) * full)
                        .round()
                        .clamp(0.0, full) as u16
                })
                .collect(),
        };
        write_png_raw(&raw, &dir.join(image)).unwrap();
    }
    println!(
        "blur (field + operator) per {}×{} image: median {:.2} s",
        gt.cameras[0].resolution[0],
        gt.cameras[0].resolution[1],
        median(seconds)
    );

    // Detect and calibrate.
    let mut spec = DatasetSpec::from_path(dir.join("dataset.json")).unwrap();
    spec.detector =
        Some(serde_json::from_value::<DetectorSpec>(json!({"measure_blur": true})).unwrap());
    let patch = json!({
        "camera": {"model": {"sensor": "scheimpflug"}},
        "target": {"blur_shift": {}},
    });
    let config = etendue_cli::real::calibration_config(spec.topology, &patch).unwrap();
    let run = DatasetRun::new(spec, &dir)
        .config(config)
        .calibrate()
        .unwrap();
    println!(
        "views {} of {}, {} detections rejected",
        run.usable_views,
        run.total_views,
        run.rejected.len()
    );
    let export = serde_json::to_value(&run.export).unwrap();
    std::fs::write(
        dir.join("export.json"),
        serde_json::to_string_pretty(&export).unwrap(),
    )
    .unwrap();
    let shifts = find(&export, "blur_shifts").expect("the export has blur shifts");
    let shifts: Vec<[f64; 2]> = shifts
        .as_array()
        .unwrap()
        .iter()
        .map(|s| [s["u"].as_f64().unwrap(), s["v"].as_f64().unwrap()])
        .collect();
    let spreads = blur_spreads(&dir, &gt);
    let mut worst: f64 = 0.0;
    for (k, c) in shifts.iter().enumerate() {
        let n = c[0].hypot(c[1]);
        worst = worst.max(n);
        println!(
            "G25.6 {}",
            json!({
                "camera": gt.cameras[k].id,
                "c": c,
                "c_norm": n,
                "blur_spread": spreads[k],
                "tilt_rad": tilts()[k],
            })
        );
    }
    println!(
        "G25.6 summary {}",
        json!({"focus_m": focus, "max_c": worst, "gate": GATE, "pass": worst <= GATE})
    );
    for (k, s) in spreads.iter().enumerate() {
        assert!(
            *s >= MIN_SPREAD,
            "camera {k}'s blur spread {s} is below {MIN_SPREAD}"
        );
    }
    assert!(worst <= GATE, "|c| = {worst} > {GATE}");
}

/// The first value under key `key`, anywhere in `v`.
fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m.get(key).or_else(|| m.values().find_map(|x| find(x, key))),
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        _ => None,
    }
}

/// Each camera's blur spread, the relative standard deviation of the σ calibration-rs measured,
/// from its detection cache.
fn blur_spreads(dir: &Path, gt: &GroundTruth) -> Vec<f64> {
    use vision_calibration_pipeline::dataset_runner::detect_target;
    let spec = DatasetSpec::from_path(dir.join("dataset.json")).unwrap();
    let detector: DetectorSpec = serde_json::from_value(json!({"measure_blur": true})).unwrap();
    gt.cameras
        .iter()
        .map(|c| {
            let mut sigmas = Vec::new();
            for capture in &gt.captures {
                let Some(view) = capture.views.iter().find(|v| v.camera == c.id) else {
                    continue;
                };
                let img = etendue_synth::images::read_png_luma8(&dir.join(&view.image)).unwrap();
                let Ok(features) = detect_target(
                    vision_calibration_detect::GrayImageView::new(img.width, img.height, &img.data)
                        .unwrap(),
                    &spec.target,
                    Some(&detector),
                ) else {
                    continue;
                };
                for f in features {
                    if let Some(b) = f.blur {
                        sigmas.push((0.5 * (b.psf_px[0] + b.psf_px[2])).max(0.0).sqrt());
                    }
                }
            }
            let n = sigmas.len() as f64;
            let mean = sigmas.iter().sum::<f64>() / n;
            let var = sigmas.iter().map(|s| (s - mean).powi(2)).sum::<f64>() / n;
            var.sqrt() / mean
        })
        .collect()
}
