//! Gates G25.2 and G25.3 (P25b): the production blur against the exact image, and the
//! detector's blur constant.
//!
//! A planar target (plain and coded ring grids, a chessboard; G25.3 adds a PuzzleBoard) 0.55 m in
//! front of a 12 mm f/2.8 lens on 5 µm pixels, turned 20° about its vertical, behind a sensor tilted
//! 0°, 5° and 15°, focused before and beyond it so the target's centre has a defocus σ of 0.5, 1,
//! 2 and 4 px (`g25/bench.rs`). Each case is imaged
//!
//! - exactly, by sampling the pupil (`etendue_synth::blur::reference`), and
//! - by the production path: the sharp image supersampled 4× (each sub-pixel integrated over its
//!   area, as the box remap gives it), the PSF field of `BlurCamera` over the target's plane,
//!   `BlurOperator::apply_supersampled`.
//!
//! **G25.2**: over the pixels whose σ is 0.5–4 px, the images differ by less than 0.5 % of the
//! print's contrast; calibration-rs (blur measurement on, photometric ring centres) detects the
//! same features in both, their centres within 0.005 px and their σ within 2 %.
//!
//! **G25.3**: on the exact images (no Gaussian), the ratio `k_d = √(σ_det² − 1/12) / σ_model` of
//! the detector's σ (`FeatureBlur::psf_px`, which holds the pixel's 1/12) to the model's
//! second-moment σ, per target kind, over σ 0.5–4: a constant if stable within ±0.02.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_2_blur -- --ignored --nocapture --test-threads 1
//! ```
//! Each case prints a `G25 {json}` line.

#[path = "g25/bench.rs"]
mod bench;
#[path = "g25/pattern.rs"]
mod pattern;

use std::collections::HashMap;

use bench::{SCALE, Side, difference, focus_for, model_sigma, render, sigma_of, targets};
use serde_json::json;
use vision_calibration_detect::Feature;

/// G25.2's thresholds.
const IMAGE_FRACTION: f64 = 0.005;
const CENTRE_PX: f64 = 0.005;
const SIGMA_FRACTION: f64 = 0.02;
/// The Gaussian of G25.2's cases (diffraction and a floor), px.
const GAUSSIAN_PX: f64 = 0.3;

fn key(f: &Feature) -> [u64; 3] {
    f.world_xyz.map(f64::to_bits)
}

#[test]
#[ignore = "gate G25.2: minutes, release build"]
fn g25_2_production_against_reference() {
    let mut failures = Vec::new();
    for target in targets().iter().filter(|t| t.name != "puzzleboard") {
        for tilt_deg in [0.0_f64, 5.0, 15.0] {
            for side in [Side::Far, Side::Near] {
                for sigma in [0.5, 1.0, 2.0, 4.0] {
                    let tilt = tilt_deg.to_radians();
                    let Some(focus) = focus_for(sigma, side, tilt) else {
                        println!(
                            "G25 {}",
                            json!({"target": target.name, "tilt_deg": tilt_deg,
                            "side": side, "sigma": sigma, "skipped": "σ out of reach"})
                        );
                        continue;
                    };
                    let images = render(target, focus, tilt, GAUSSIAN_PX, &[1, 2, SCALE]);
                    let image: Vec<_> = images
                        .production
                        .iter()
                        .map(|(s, p)| {
                            let (max, rms, n) =
                                difference(p, &images.reference, &images.field, [0.5, 4.0]);
                            json!({"scale": s, "max": max, "rms": rms, "pixels": n})
                        })
                        .collect();
                    let production = &images.production.last().unwrap().1;
                    let (max, _, n) =
                        difference(production, &images.reference, &images.field, [0.5, 4.0]);
                    let r = bench::detect(target, &images.reference);
                    let p = bench::detect(target, production);
                    let by: HashMap<_, _> = p.iter().map(|f| (key(f), f)).collect();
                    let (mut centre, mut ratio, mut matched, mut in_range) =
                        (0.0_f64, 0.0_f64, 0, 0);
                    let mut ratios = Vec::new();
                    for f in &r {
                        let Some(g) = by.get(&key(f)) else { continue };
                        matched += 1;
                        let d =
                            (f.image_xy[0] - g.image_xy[0]).hypot(f.image_xy[1] - g.image_xy[1]);
                        centre = centre.max(d);
                        if let (Some(a), Some(b)) = (&f.blur, &g.blur) {
                            let q = sigma_of(b.psf_px) / sigma_of(a.psf_px) - 1.0;
                            let s = model_sigma(&images.camera, f.image_xy);
                            if (0.5..=4.0).contains(&s) {
                                in_range += 1;
                                ratio = ratio.max(q.abs());
                                ratios.push(q);
                            }
                        }
                    }
                    let same = matched == r.len() && matched == p.len();
                    let mean_ratio = ratios.iter().sum::<f64>() / ratios.len().max(1) as f64;
                    let pass_image = n == 0 || max < IMAGE_FRACTION;
                    let pass = pass_image && same && centre <= CENTRE_PX && ratio <= SIGMA_FRACTION;
                    let line = json!({
                        "target": target.name, "tilt_deg": tilt_deg, "side": side, "sigma": sigma,
                        "focus_m": focus, "image": image,
                        "features": {"reference": r.len(), "production": p.len(), "matched": matched},
                        "centre_max_px": centre, "sigma_ratio_max": ratio,
                        "sigma_ratio_mean": mean_ratio, "sigma_features": in_range,
                        "seconds": images.seconds, "pass": pass,
                    });
                    println!("G25 {line}");
                    if !pass {
                        failures.push(line);
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} case(s) fail G25.2: {failures:#?}",
        failures.len()
    );
}

#[test]
#[ignore = "gate G25.3: minutes, release build"]
fn g25_3_detector_constant() {
    for target in &targets() {
        let mut all = Vec::new();
        for sigma in [0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0] {
            let Some(focus) = focus_for(sigma, Side::Far, 0.0) else {
                continue;
            };
            let images = render(target, focus, 0.0, 0.0, &[]);
            let found = bench::detect(target, &images.reference);
            let ks: Vec<f64> = found
                .iter()
                .filter_map(|f| {
                    let det = sigma_of(f.blur.as_ref()?.psf_px);
                    let model = model_sigma(&images.camera, f.image_xy);
                    let v = det * det - 1.0 / 12.0;
                    (v > 0.0 && model > 0.0).then(|| v.sqrt() / model)
                })
                .collect();
            let n = ks.len().max(1) as f64;
            let mean = ks.iter().sum::<f64>() / n;
            let sd = (ks.iter().map(|k| (k - mean).powi(2)).sum::<f64>() / n).sqrt();
            println!(
                "G25 {}",
                json!({"gate": "G25.3", "target": target.name, "sigma": sigma, "features": found.len(),
                       "blurred": ks.len(), "k_mean": mean, "k_sd": sd})
            );
            all.push((sigma, mean));
        }
        let means: Vec<f64> = all
            .iter()
            .map(|(_, m)| *m)
            .filter(|m| m.is_finite())
            .collect();
        let lo = means.iter().copied().fold(f64::MAX, f64::min);
        let hi = means.iter().copied().fold(f64::MIN, f64::max);
        let mean = means.iter().sum::<f64>() / means.len().max(1) as f64;
        println!(
            "G25 {}",
            json!({"gate": "G25.3", "target": target.name, "k": mean, "k_min": lo, "k_max": hi,
                   "constant": hi - mean <= 0.02 && mean - lo <= 0.02})
        );
    }
}
