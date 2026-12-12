//! Gate G25.2 (P25b): the production blur against the exact image.
//!
//! A planar target (plain and coded ring grids, a chessboard) 0.55 m in front of a 12 mm f/2.8
//! lens on 5 µm pixels, turned 20° about its vertical, behind a sensor tilted 0°, 5° and 15°,
//! focused before and beyond it so the target's centre has a defocus σ of 0.5, 1, 2 and 4 px
//! (`g25/bench.rs`). Each case is imaged
//!
//! - exactly, by sampling the pupil (`etendue_synth::blur::reference`), and
//! - by the production path: the sharp image over the frame and a margin around it, supersampled
//!   (each sub-pixel integrated over its area, as the box remap gives it), the PSF field of
//!   `BlurCamera::with_margin` over the target's plane, `BlurOperator::apply_with_margin`.
//!
//! **G25.2**: over the pixels whose σ is 0.5–4 px (the whole frame, borders included), the images
//! differ by less than 0.5 % of the print's contrast; calibration-rs (blur measurement on,
//! photometric ring centres) detects the same features in both, their centres within 0.005 px
//! and their σ within 2 %. The detector reads 8 bits: each image is detected at 32 dither offsets
//! across one DN and each feature's centre and σ are the medians over the offsets that found it
//! (`detect::detect_mean`); a feature is in an image's set if half the offsets or more found it.
//!
//! Each case prints, at 2× and at the gate's 4×:
//!
//! - `i`: the gate's criteria, as approved;
//! - `ii`: the same without the reference's unstable features (centres multimodal over the
//!   dithers, `detect::multimodal`) and marginal ones (found at 25–75 % of the offsets), with
//!   their counts — no verdict;
//! - `iii`: the centre differences fitted as a translation and an affine map (translation, the
//!   residual's RMS and largest), beside the detector's floor: the same for the exact image with
//!   uniform noise of the production image's RMS difference added, two seeds — no verdict.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_2_blur -- --ignored --nocapture --test-threads 1
//! ```
//! Each case prints a `G25 {json}` line.

#[path = "g25/bench.rs"]
mod bench;
#[path = "g25/detect.rs"]
mod detect;
#[path = "g25/pattern.rs"]
mod pattern;

use std::collections::{BTreeSet, HashMap};

use bench::{Images, SCALE, Side, difference, focus_for, model_sigma, render, sigma_of, targets};
use detect::{MeanFeature, affine_fit, detect_mean, matched, perturbed, spread};
use serde_json::{Value, json};

/// G25.2's thresholds.
const IMAGE_FRACTION: f64 = 0.005;
const CENTRE_PX: f64 = 0.005;
const SIGMA_FRACTION: f64 = 0.02;
/// The Gaussian of G25.2's cases (diffraction and a floor), px.
const GAUSSIAN_PX: f64 = 0.3;

/// The detection criteria over the reference's features `keep` passes: the sets, the centres'
/// largest difference, the σ ratio's largest over the features whose model σ is 0.5–4 px.
fn criteria(
    images: &Images,
    r: &[MeanFeature],
    p: &[MeanFeature],
    keep: impl Fn(&MeanFeature) -> bool + Copy,
) -> Value {
    let counted = |f: &&MeanFeature| f.counted();
    let excluded: BTreeSet<_> = r.iter().filter(|f| !keep(f)).map(|f| f.key).collect();
    let set = |v: &[MeanFeature]| -> BTreeSet<_> {
        v.iter()
            .filter(counted)
            .map(|f| f.key)
            .filter(|k| !excluded.contains(k))
            .collect()
    };
    let (rs, ps) = (set(r), set(p));
    let d = matched(r, p, keep);
    let (centre, median, over) = spread(&d, CENTRE_PX);
    let by: HashMap<_, _> = p.iter().filter(counted).map(|f| (f.key, f)).collect();
    let mut ratio = 0.0_f64;
    let mut sigma_features = 0;
    for f in r.iter().filter(counted).filter(|f| keep(f)) {
        let Some(g) = by.get(&f.key) else { continue };
        if let (Some(a), Some(b)) = (f.psf_px, g.psf_px)
            && (0.5..=4.0).contains(&model_sigma(&images.camera, f.image_xy))
        {
            sigma_features += 1;
            ratio = ratio.max((sigma_of(b) / sigma_of(a) - 1.0).abs());
        }
    }
    let same = rs == ps;
    json!({
        "features": [rs.len(), ps.len()], "matched": d.len(), "same": same,
        "only_reference": rs.difference(&ps).count(), "only_production": ps.difference(&rs).count(),
        "centre_max_px": centre, "centre_median_px": median, "centres_over": over,
        "sigma_ratio_max": ratio, "sigma_features": sigma_features,
        "pass_detection": same && centre <= CENTRE_PX && ratio <= SIGMA_FRACTION,
    })
}

fn fit(d: &[detect::Pair]) -> Value {
    match affine_fit(d) {
        Some((t, rms, worst)) => json!({
            "translation_px": t, "translation_norm_px": t[0].hypot(t[1]),
            "residual_rms_px": rms, "residual_max_px": worst,
        }),
        None => Value::Null,
    }
}

/// One scale's G25.2 numbers.
fn at_scale(images: &Images, target: &bench::Target, r: &[MeanFeature], scale: u32) -> Value {
    let production = &images
        .production
        .iter()
        .find(|(s, _)| *s == scale)
        .unwrap()
        .1;
    let (image_max, image_rms, pixels) =
        difference(production, &images.reference, &images.field, [0.5, 4.0]);
    let (all_max, all_rms, _) = difference(
        production,
        &images.reference,
        &images.field,
        [0.0, f64::INFINITY],
    );
    let (p, p_found) = detect_mean(target, production);
    let pass_image = pixels == 0 || image_max < IMAGE_FRACTION;
    let mut i = criteria(images, r, &p, |_| true);
    let pass = pass_image && i["pass_detection"].as_bool().unwrap();
    i["pass"] = json!(pass);
    let unstable = r.iter().filter(|f| f.unstable).count();
    let marginal = r.iter().filter(|f| f.marginal()).count();
    let mut ii = criteria(images, r, &p, |f| !f.unstable && !f.marginal());
    ii["unstable"] = json!(unstable);
    ii["marginal"] = json!(marginal);
    let floor: Vec<Value> = [1, 2]
        .iter()
        .map(|&seed| {
            let (noisy, _) = detect_mean(target, &perturbed(&images.reference, all_rms, seed));
            let d = matched(r, &noisy, |_| true);
            let (max, median, _) = spread(&d, CENTRE_PX);
            json!({"seed": seed, "centre_max_px": max, "centre_median_px": median, "fit": fit(&d)})
        })
        .collect();
    json!({
        "scale": scale,
        "image": {"max": image_max, "rms": image_rms, "pixels": pixels,
                  "all_pixels_max": all_max, "all_pixels_rms": all_rms},
        "dithers_found": p_found,
        "i": i, "ii": ii,
        "iii": {"fit": fit(&matched(r, &p, |_| true)), "floor": floor,
                "image_shift_px": bench::image_shift(production, &images.reference)},
    })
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
                    let (r, r_found) = detect_mean(target, &images.reference);
                    let one = &images.production[0].1;
                    let (one_max, one_rms, _) =
                        difference(one, &images.reference, &images.field, [0.5, 4.0]);
                    let scales: Vec<Value> = [2, SCALE]
                        .iter()
                        .map(|&s| at_scale(&images, target, &r, s))
                        .collect();
                    let gate = &scales[1]["i"];
                    let pass = gate["pass"].as_bool().unwrap();
                    let line = json!({
                        "target": target.name, "tilt_deg": tilt_deg, "side": side, "sigma": sigma,
                        "focus_m": focus, "image_1x": {"max": one_max, "rms": one_rms},
                        "reference_features": r.iter().filter(|f| f.counted()).count(),
                        "reference_dithers_found": r_found,
                        "scales": scales, "seconds": images.seconds, "pass": pass,
                        "tested": r.iter().any(MeanFeature::counted),
                    });
                    println!("G25 {line}");
                    if !pass {
                        failures.push(line);
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} case(s) fail G25.2", failures.len());
}
