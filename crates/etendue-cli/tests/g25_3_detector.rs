//! Gate G25.3 (P25b): the detector's blur constant, on the exact images of the G25.2 bench
//! (`g25/bench.rs`).
//!
//! **G25.3** as approved: per target kind, `k = √(σ_det² − 1/12) / σ_model` (σ_det the detector's
//! `√(tr Σ/2)`, which holds the pixel's 1/12; σ_model the model's second-moment σ at the feature),
//! untilted, focused beyond the print, no Gaussian, σ 0.5–4 px: a constant if stable within ±0.02.
//!
//! Beside it, k on the defocus term only, `σ_det² = k(σ_def)² σ_def² + σ_g² + 1/12`, for the
//! chessboard and the PuzzleBoard at a Gaussian σ_g of 0, 0.3 and 0.6 px (tables over σ_def), and
//! the tables tested on held-out conditions (sensor tilts 0–15°, both sides of focus, σ_g 0–0.5,
//! σ off the tables' grid): σ_det predicted from the table (linear in σ_def and σ_g, held at the
//! ends) against the detector's, per feature. For the ring grids, k only.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g25_3_detector -- --ignored --nocapture --test-threads 1
//! ```
//! Each row prints a `G25 {json}` line.

#[path = "g25/bench.rs"]
mod bench;
#[path = "g25/detect.rs"]
mod detect;
#[path = "g25/pattern.rs"]
mod pattern;

use bench::{Side, Target, focus_for, model_sigma, render, sigma_of, targets};
use detect::{MeanFeature, detect_mean};
use serde_json::json;

const SIGMAS: [f64; 7] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];
const GAUSSIANS: [f64; 3] = [0.0, 0.3, 0.6];

/// Per counted feature: σ_def (the model's) and σ_det.
fn measure(
    target: &Target,
    sigma: f64,
    side: Side,
    tilt_deg: f64,
    g: f64,
) -> Option<Vec<(f64, f64)>> {
    let tilt = tilt_deg.to_radians();
    let focus = focus_for(sigma, side, tilt)?;
    let images = render(target, focus, tilt, g, &[]);
    let (found, _) = detect_mean(target, &images.reference);
    Some(
        found
            .iter()
            .filter(|f| f.counted())
            .filter_map(|f: &MeanFeature| {
                Some((model_sigma(&images.camera, f.image_xy), sigma_of(f.psf_px?)))
            })
            .filter(|(m, _)| m.is_finite() && *m > 0.0)
            .collect(),
    )
}

/// The defocus-only `k` of one feature.
fn k_of(sigma_def: f64, sigma_det: f64, g: f64) -> Option<f64> {
    let v = sigma_det * sigma_det - g * g - 1.0 / 12.0;
    (v > 0.0).then(|| v.sqrt() / sigma_def)
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    let n = v.len().max(1) as f64;
    let m = v.iter().sum::<f64>() / n;
    (
        m,
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n).sqrt(),
    )
}

/// A k table: per σ_g, the (σ_def, k) means over the features of each case.
struct Table(Vec<(f64, Vec<(f64, f64)>)>);

impl Table {
    /// Linear in σ_def within one σ_g's curve, held at its ends.
    fn curve(points: &[(f64, f64)], s: f64) -> f64 {
        if s <= points[0].0 {
            return points[0].1;
        }
        for w in points.windows(2) {
            if s <= w[1].0 {
                let t = (s - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + t * (w[1].1 - w[0].1);
            }
        }
        points[points.len() - 1].1
    }

    fn k(&self, s: f64, g: f64) -> f64 {
        let rows = &self.0;
        if g <= rows[0].0 {
            return Self::curve(&rows[0].1, s);
        }
        for w in rows.windows(2) {
            if g <= w[1].0 {
                let t = (g - w[0].0) / (w[1].0 - w[0].0);
                return (1.0 - t) * Self::curve(&w[0].1, s) + t * Self::curve(&w[1].1, s);
            }
        }
        Self::curve(&rows[rows.len() - 1].1, s)
    }
}

#[test]
#[ignore = "gate G25.3: an hour, release build"]
fn g25_3_detector_constant() {
    for target in &targets() {
        let board = matches!(target.name, "chessboard" | "puzzleboard");
        let gaussians: &[f64] = if board { &GAUSSIANS } else { &[0.0] };
        let mut table = Vec::new();
        for &g in gaussians {
            let mut curve = Vec::new();
            for sigma in SIGMAS {
                let Some(features) = measure(target, sigma, Side::Far, 0.0, g) else {
                    continue;
                };
                let ks: Vec<f64> = features
                    .iter()
                    .filter_map(|(m, d)| k_of(*m, *d, g))
                    .collect();
                let sigma_def = mean_sd(&features.iter().map(|f| f.0).collect::<Vec<_>>()).0;
                let (k, sd) = mean_sd(&ks);
                println!(
                    "G25 {}",
                    json!({"gate": "G25.3", "target": target.name, "gaussian": g, "sigma": sigma,
                           "sigma_def": sigma_def, "features": features.len(),
                           "blurred": ks.len(), "k_mean": k, "k_sd": sd})
                );
                if !ks.is_empty() {
                    curve.push((sigma_def, k));
                }
            }
            if curve.is_empty() {
                continue;
            }
            let ks: Vec<f64> = curve.iter().map(|c| c.1).collect();
            let (mean, _) = mean_sd(&ks);
            let lo = ks.iter().copied().fold(f64::MAX, f64::min);
            let hi = ks.iter().copied().fold(f64::MIN, f64::max);
            println!(
                "G25 {}",
                json!({"gate": "G25.3", "target": target.name, "gaussian": g, "k": mean,
                       "k_min": lo, "k_max": hi,
                       "constant": hi - mean <= 0.02 && mean - lo <= 0.02})
            );
            table.push((g, curve));
        }
        if !board {
            continue;
        }
        let table = Table(table);
        // Held out: σ off the grid, Gaussians between the tables', tilted, both sides.
        let held = [
            (0.0, Side::Near, 1.25, 0.15),
            (0.0, Side::Near, 2.5, 0.45),
            (5.0, Side::Far, 0.9, 0.5),
            (5.0, Side::Near, 1.75, 0.0),
            (5.0, Side::Far, 3.5, 0.2),
            (15.0, Side::Far, 1.25, 0.35),
            (15.0, Side::Near, 2.5, 0.1),
            (15.0, Side::Far, 3.0, 0.5),
        ];
        for (tilt_deg, side, sigma, g) in held {
            let Some(features) = measure(target, sigma, side, tilt_deg, g) else {
                continue;
            };
            let predict = |s: f64, k: f64| (k * k * s * s + g * g + 1.0 / 12.0).sqrt();
            let rel = |k: &dyn Fn(f64) -> f64| -> (f64, f64, f64) {
                let e: Vec<f64> = features
                    .iter()
                    .map(|(s, d)| predict(*s, k(*s)) / d - 1.0)
                    .collect();
                let (m, _) = mean_sd(&e);
                let rms = (e.iter().map(|x| x * x).sum::<f64>() / e.len().max(1) as f64).sqrt();
                (m, rms, e.iter().fold(0.0_f64, |a, x| a.max(x.abs())))
            };
            let (tm, trms, tmax) = rel(&|s| table.k(s, g));
            let (um, urms, umax) = rel(&|_| 1.0);
            println!(
                "G25 {}",
                json!({"gate": "G25.3 held out", "target": target.name, "tilt_deg": tilt_deg,
                       "side": side, "sigma": sigma, "gaussian": g, "features": features.len(),
                       "table": {"mean": tm, "rms": trms, "max": tmax},
                       "k_one": {"mean": um, "rms": urms, "max": umax}})
            );
        }
    }
}
