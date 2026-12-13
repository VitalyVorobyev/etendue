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
//!   uniform noise of the production image's RMS difference added, two seeds — no verdict;
//! - `restated`: the detector criteria as the owner restated them on 2026-12-13, over the features
//!   stable on the reference (neither unstable nor marginal): (a) the common shift, the
//!   translation `t` of the affine fit `d ≈ t + A (x − x̄)` to the centre differences,
//!   |t| ≤ 0.005 px; (b) the fit's residual RMS ≤ 0.01 px; (c) identical detection sets over
//!   them, with the excluded features counted; (d) the detector's σ within 5 % as the median over
//!   them of `|σ_production / σ_reference − 1|`. The image criterion is the gate's. A case with
//!   fewer than four stable features matched (nothing stable to judge) has no fit: it is reported,
//!   not counted. Printed, not gated: the detector's floor (the same residual RMS between the
//!   reference and the reference plus noise of the production image's RMS difference over the
//!   same stable features, pooled over two seeds, `√(mean rms²)`) and the residual's ratio to it.
//!   The test asserts the restated verdict at 4×; the original one is printed beside it.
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
/// The restated (b): the largest residual RMS of the centre differences' affine fit, px.
const RESIDUAL_PX: f64 = 0.01;
/// The restated (d): the largest median of the σ ratio's distance from 1.
const SIGMA_MEDIAN_FRACTION: f64 = 0.05;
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
    let mut ratios = Vec::new();
    for f in r.iter().filter(counted).filter(|f| keep(f)) {
        let Some(g) = by.get(&f.key) else { continue };
        if let (Some(a), Some(b)) = (f.psf_px, g.psf_px)
            && (0.5..=4.0).contains(&model_sigma(&images.camera, f.image_xy))
        {
            let r = (sigma_of(b) / sigma_of(a) - 1.0).abs();
            ratios.push(r);
            ratio = ratio.max(r);
        }
    }
    let same = rs == ps;
    let sigma_features = ratios.len();
    let sigma_median = detect::median(&mut ratios);
    json!({
        "features": [rs.len(), ps.len()], "matched": d.len(), "same": same,
        "only_reference": rs.difference(&ps).count(), "only_production": ps.difference(&rs).count(),
        "centre_max_px": centre, "centre_median_px": median, "centres_over": over,
        "sigma_ratio_max": ratio, "sigma_ratio_median": sigma_median,
        "sigma_features": sigma_features,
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

/// Stable on the reference: neither unstable (multimodal over the dithers) nor marginal.
fn stable(f: &MeanFeature) -> bool {
    !f.unstable && !f.marginal()
}

/// The restated detector criteria (the module's doc) over the stable features: `ii` their
/// criteria (sets, σ), `d` their centre differences, `floor_ms` each seed's squared residual RMS.
/// Fewer than four matched stable features (no fit) leave (a) and (b) without a statistic: the
/// case is not judged (`tested` false), neither passing nor failing.
fn restated(pass_image: bool, ii: &Value, d: &[detect::Pair], floor_ms: &[f64]) -> Value {
    let fit = affine_fit(d);
    let floor = (!floor_ms.is_empty())
        .then(|| (floor_ms.iter().sum::<f64>() / floor_ms.len() as f64).sqrt());
    let shift = fit.map(|(t, _, _)| t[0].hypot(t[1]));
    let residual = fit.map(|(_, rms, _)| rms);
    let ratio = match (residual, floor) {
        (Some(r), Some(f)) if f > 0.0 => Some(r / f),
        (Some(r), Some(_)) => (r == 0.0).then_some(0.0),
        _ => None,
    };
    let a = shift.is_some_and(|t| t <= CENTRE_PX);
    let b = residual.is_some_and(|r| r <= RESIDUAL_PX);
    let c = ii["same"].as_bool().unwrap();
    // A case without a stable feature carrying σ in the model's 0.5–4 px has nothing to judge.
    let median = ii["sigma_ratio_median"].as_f64();
    let dd = median.is_none_or(|m| m <= SIGMA_MEDIAN_FRACTION);
    json!({
        "shift_px": shift, "residual_rms_px": residual, "floor_residual_rms_px": floor,
        "floor_ratio": ratio, "sigma_ratio_median": median,
        "excluded": {"unstable": ii["unstable"], "marginal": ii["marginal"]},
        "a": a, "b": b, "c": c, "d": dd, "tested": fit.is_some(),
        "pass_abc": pass_image && a && b && c,
        "pass": pass_image && a && b && c && dd,
    })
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
    let mut ii = criteria(images, r, &p, stable);
    ii["unstable"] = json!(unstable);
    ii["marginal"] = json!(marginal);
    let mut floor_ms = Vec::new();
    let floor: Vec<Value> = [1, 2]
        .iter()
        .map(|&seed| {
            let (noisy, _) = detect_mean(target, &perturbed(&images.reference, all_rms, seed));
            let d = matched(r, &noisy, |_| true);
            let (max, median, _) = spread(&d, CENTRE_PX);
            let on_stable = affine_fit(&matched(r, &noisy, stable));
            if let Some((_, rms, _)) = on_stable {
                floor_ms.push(rms * rms);
            }
            json!({"seed": seed, "centre_max_px": max, "centre_median_px": median, "fit": fit(&d),
                   "stable_residual_rms_px": on_stable.map(|f| f.1)})
        })
        .collect();
    let restated = restated(pass_image, &ii, &matched(r, &p, stable), &floor_ms);
    json!({
        "scale": scale,
        "image": {"max": image_max, "rms": image_rms, "pixels": pixels,
                  "all_pixels_max": all_max, "all_pixels_rms": all_rms},
        "dithers_found": p_found,
        "i": i, "ii": ii, "restated": restated,
        "iii": {"fit": fit(&matched(r, &p, |_| true)), "floor": floor,
                "image_shift_px": bench::image_shift(production, &images.reference)},
    })
}

/// A target's cases at 4×, summed: the restated verdict per criterion beside the original one.
#[derive(Default)]
struct Summary {
    cases: usize,
    untested: usize,
    original: usize,
    restated: usize,
    abc: usize,
    met: [usize; 4],
    shift: f64,
    residual: f64,
    ratio: f64,
    sigma_median: f64,
    excluded: [u64; 2],
}

impl Summary {
    fn add(&mut self, at4: &Value) {
        let (i, r) = (&at4["i"], &at4["restated"]);
        let yes = |v: &Value| usize::from(v.as_bool().unwrap());
        self.cases += 1;
        self.untested += usize::from(!r["tested"].as_bool().unwrap());
        self.original += yes(&i["pass"]);
        self.restated += yes(&r["pass"]);
        self.abc += yes(&r["pass_abc"]);
        for (k, c) in ["a", "b", "c", "d"].iter().enumerate() {
            self.met[k] += yes(&r[*c]);
        }
        let worst = |a: f64, v: &Value| v.as_f64().map_or(a, |v| a.max(v));
        self.shift = worst(self.shift, &r["shift_px"]);
        self.residual = worst(self.residual, &r["residual_rms_px"]);
        self.ratio = worst(self.ratio, &r["floor_ratio"]);
        if let Some(m) = r["sigma_ratio_median"].as_f64() {
            self.sigma_median = self.sigma_median.max(m);
        }
        self.excluded[0] += r["excluded"]["unstable"].as_u64().unwrap();
        self.excluded[1] += r["excluded"]["marginal"].as_u64().unwrap();
    }
}

#[test]
#[ignore = "gate G25.2: minutes, release build"]
fn g25_2_production_against_reference() {
    let mut failures = Vec::new();
    for target in targets().iter().filter(|t| t.name != "puzzleboard") {
        let mut summary = Summary::default();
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
                    summary.add(&scales[1]);
                    let restated = &scales[1]["restated"];
                    let pass = restated["pass"].as_bool().unwrap();
                    let judged = restated["tested"].as_bool().unwrap();
                    let line = json!({
                        "target": target.name, "tilt_deg": tilt_deg, "side": side, "sigma": sigma,
                        "focus_m": focus, "image_1x": {"max": one_max, "rms": one_rms},
                        "reference_features": r.iter().filter(|f| f.counted()).count(),
                        "reference_dithers_found": r_found,
                        "scales": scales, "seconds": images.seconds,
                        "pass": pass, "pass_original": scales[1]["i"]["pass"],
                        "tested": r.iter().any(MeanFeature::counted),
                    });
                    println!("G25 {line}");
                    if judged && !pass {
                        failures.push(line);
                    }
                }
            }
        }
        let s = &summary;
        println!(
            "G25.2 {} at {SCALE}×: restated {}/{} pass, {} not judged ((a)–(c) {}; (a) {}, (b) {}, \
             (c) {}, (d) {}); worst |t| {:.4} px, worst residual RMS {:.4} px (/ floor {:.2}, not \
             gated), worst σ median {:.2} %; excluded {} unstable, {} marginal; original criterion \
             {}/{} pass",
            target.name,
            s.restated,
            s.cases,
            s.untested,
            s.abc,
            s.met[0],
            s.met[1],
            s.met[2],
            s.met[3],
            s.shift,
            s.residual,
            s.ratio,
            100.0 * s.sigma_median,
            s.excluded[0],
            s.excluded[1],
            s.original,
            s.cases
        );
    }
    assert!(
        failures.is_empty(),
        "{} case(s) fail G25.2 as restated",
        failures.len()
    );
}
