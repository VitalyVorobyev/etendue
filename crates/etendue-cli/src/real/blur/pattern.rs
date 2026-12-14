//! Does one detector ratio per camera hold across calibration patterns (P25b, the owner's
//! expectation)? A test-only harness on runs kept on disk: two runs of the same cameras (the
//! six-camera rig's plain and coded ring-grid datasets), each projected with its own calibration.
//!
//! Per camera:
//! - each run fitted on its own ([`fit_camera`]: its ratio with both standard errors);
//! - the two runs fitted together with **shared optics and floor** (pupil magnification, focus,
//!   the tilt's azimuth, floor) and **a ratio per run**, and the same with **one ratio** for both:
//!   the ratio difference `Δk = k_b − k_a` with its view-clustered standard error (a jackknife
//!   over the views of both runs, each left out in turn), and what one ratio costs in RMS;
//! - under the shared optics, each run's ratio band by band over the model's σ where both runs
//!   have features (the overlapping σ range), so a difference is not read off different σ ranges;
//! - with the runs' replays, each replay's own fit: its detector reads renders whose blur is the
//!   model's exactly.
//!
//! `ETENDUE_BLUR_RUNS=<run a>,<run b> ETENDUE_BLUR_CELL=<cell> [ETENDUE_BLUR_REPLAYS=<replay a>,<replay b>]
//! cargo test --release -p etendue-cli pattern_dependence -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use etendue_core::solver::nelder_mead::{Options, minimise};
use etendue_synth::twin::TwinCamera;

use super::features::{Feature, RunFeatures, run_features};
use super::fit::Data;
use super::model::{StatedOptics, sigma};
use super::report::CameraBlurFit;
use super::stats::BANDS;
use super::truth::replay_features;
use super::{BlurOptions, fit_camera};
use crate::real::replay::read_cell;

fn stated(cell: &Path) -> StatedOptics {
    let read = read_cell(cell).unwrap();
    StatedOptics {
        f_number: read.cell.optics.f_number,
        pixel_pitch_m: read
            .cell
            .optics
            .pixel_pitch_m
            .unwrap_or(read.sensor.pixel_pitch_m),
        wavelength_m: read.cell.wavelength_nm * 1e-9,
    }
}

fn of(found: &RunFeatures, camera: usize) -> Vec<&Feature> {
    found
        .features
        .iter()
        .filter(|f| f.camera == camera)
        .collect()
}

fn data<'a>(camera: &'a TwinCamera, features: Vec<&'a Feature>, s: StatedOptics) -> Data<'a> {
    Data {
        camera,
        measured: features.iter().map(|f| f.sigma_px()).collect(),
        features,
        fixed: s,
        loss_px: BlurOptions::default().loss_px,
    }
}

fn fit(features: &[&Feature], camera: &TwinCamera, s: StatedOptics) -> CameraBlurFit {
    let o = BlurOptions::default();
    fit_camera(camera, features.to_vec(), s, o.loss_px, 1.0, false).unwrap()
}

/// A fit of two runs together: shared `[m_p, focus, azimuth]` and floor, and a ratio per run (or
/// one for both).
#[derive(Clone, Debug)]
struct Shared {
    outer: [f64; 3],
    k: [f64; 2],
    floor: f64,
    cost: f64,
}

/// The shared fit of `runs` from `start` (`one_k`: one ratio for both).
fn fit_shared(runs: &[Data<'_>; 2], start: &Shared, one_k: bool) -> Option<Shared> {
    let defocus = |outer: &[f64]| -> Option<[(Vec<f64>, f64); 2]> {
        let mut out = Vec::with_capacity(2);
        for d in runs {
            let (model, v) = d.evaluate(outer)?;
            out.push((v, model.airy_sigma_px));
        }
        out.try_into().ok()
    };
    let inner = |dv: &[(Vec<f64>, f64); 2], from: [f64; 3]| {
        let cost = |p: &[f64]| {
            let (ka, kb, floor) = if one_k {
                (p[0], p[0], p[1])
            } else {
                (p[0], p[1], p[2])
            };
            if ka <= 0.0 || kb <= 0.0 || floor < 0.0 {
                return f64::INFINITY;
            }
            runs[0].cost(&dv[0].0, dv[0].1, ka, floor) + runs[1].cost(&dv[1].0, dv[1].1, kb, floor)
        };
        let start: Vec<f64> = if one_k {
            vec![from[0], from[2]]
        } else {
            from.to_vec()
        };
        let mut simplex = vec![start.clone()];
        for i in 0..start.len() {
            let mut v = start.clone();
            v[i] += if i + 1 == start.len() { 0.1 } else { 0.05 };
            simplex.push(v);
        }
        let m = minimise(
            cost,
            simplex,
            Options {
                cost_tolerance: 1e-10,
                max_iterations: 1000,
            },
        );
        let p = &m.point;
        let found = if one_k {
            [p[0], p[0], p[1]]
        } else {
            [p[0], p[1], p[2]]
        };
        (found, m.cost)
    };
    let mut last = [start.k[0], start.k[1], start.floor];
    let outer_cost = |o: &[f64]| -> f64 {
        let Some(dv) = defocus(o) else {
            return f64::INFINITY;
        };
        let (found, c) = inner(&dv, last);
        last = found;
        c
    };
    let o = start.outer;
    let simplex = vec![
        o.to_vec(),
        vec![o[0] + 0.2, o[1], o[2]],
        vec![o[0], o[1] * 1.02, o[2]],
        vec![o[0], o[1], o[2] + 2f64.to_radians()],
    ];
    let m = minimise(
        outer_cost,
        simplex,
        Options {
            cost_tolerance: 1e-9,
            max_iterations: 900,
        },
    );
    let dv = defocus(&m.point)?;
    let (k, cost) = inner(&dv, [start.k[0], start.k[1], start.floor]);
    Some(Shared {
        outer: [m.point[0], m.point[1], m.point[2]],
        k: [k[0], k[1]],
        floor: k[2],
        cost,
    })
}

/// The view-clustered standard error of `Δk` (and of each `k`): every view of either run left out
/// in turn, the shared fit repeated from `full`.
fn jackknife(runs: &[Data<'_>; 2], full: &Shared) -> [f64; 3] {
    let mut fits: Vec<[f64; 3]> = Vec::new();
    for r in 0..2 {
        let mut views: Vec<usize> = runs[r].features.iter().map(|f| f.view).collect();
        views.sort_unstable();
        views.dedup();
        for v in views {
            let keep: Vec<usize> = (0..runs[r].features.len())
                .filter(|&i| runs[r].features[i].view != v)
                .collect();
            let reduced = if r == 0 {
                [
                    runs[0].subset(&keep),
                    runs[1].subset(&(0..runs[1].features.len()).collect::<Vec<_>>()),
                ]
            } else {
                [
                    runs[0].subset(&(0..runs[0].features.len()).collect::<Vec<_>>()),
                    runs[1].subset(&keep),
                ]
            };
            if let Some(f) = fit_shared(&reduced, full, false) {
                fits.push([f.k[1] - f.k[0], f.k[0], f.k[1]]);
            }
        }
    }
    let g = fits.len() as f64;
    [0, 1, 2].map(|i| {
        let mean = fits.iter().map(|f| f[i]).sum::<f64>() / g;
        ((g - 1.0) / g * fits.iter().map(|f| (f[i] - mean).powi(2)).sum::<f64>()).sqrt()
    })
}

/// Residuals `σ_model − σ_measured` of run `d` under the shared fit, with ratio `k`.
fn residuals(d: &Data<'_>, s: &Shared, k: f64) -> Vec<f64> {
    let (model, v) = d.evaluate(&s.outer).unwrap();
    let gauss = model.airy_sigma_px.powi(2) + s.floor * s.floor;
    v.iter()
        .zip(&d.measured)
        .map(|(v, m)| sigma(*v, k, gauss) - m)
        .collect()
}

fn rms(r: &[f64]) -> f64 {
    let v: Vec<f64> = r.iter().copied().filter(|x| x.is_finite()).collect();
    (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt()
}

/// Under the shared optics and floor, run `d`'s ratio alone in each band of the model's σ with 30
/// or more features: `[lo, hi, n, k]`.
fn band_ratios(d: &Data<'_>, s: &Shared, k: f64) -> Vec<[f64; 4]> {
    let (model, v) = d.evaluate(&s.outer).unwrap();
    let gauss = model.airy_sigma_px.powi(2) + s.floor * s.floor;
    BANDS
        .windows(2)
        .filter_map(|w| {
            let subset: Vec<usize> = (0..v.len())
                .filter(|&i| v[i].is_finite() && (w[0]..w[1]).contains(&sigma(v[i], k, gauss)))
                .collect();
            if subset.len() < 30 {
                return None;
            }
            let m = minimise(
                |q: &[f64]| {
                    if q[0] <= 0.0 {
                        return f64::INFINITY;
                    }
                    let dv: Vec<f64> = subset.iter().map(|&i| v[i]).collect();
                    let sub = d.subset(&subset);
                    sub.cost(&dv, model.airy_sigma_px, q[0], s.floor)
                },
                vec![vec![k], vec![k * 1.1]],
                Options {
                    cost_tolerance: 1e-12,
                    max_iterations: 300,
                },
            );
            Some([w[0], w[1], subset.len() as f64, m.point[0]])
        })
        .collect()
}

fn show(b: &[[f64; 4]], lo: f64, hi: f64) -> String {
    b.iter()
        .filter(|x| x[0] >= lo && x[1] <= hi)
        .map(|[a, b, n, k]| format!("[{a}, {b}) {n}: {k:.3}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn est(e: &super::Estimate) -> String {
    let f = |v: Option<f64>| v.map_or("—".to_owned(), |s| format!("{s:.3}"));
    format!("{:.3} ± {} / {}", e.value, f(e.sigma), f(e.cluster_sigma))
}

#[test]
#[ignore = "runs on disk (ETENDUE_BLUR_RUNS, ETENDUE_BLUR_CELL)"]
fn pattern_dependence_of_the_ratio() {
    let paths = |k: &str| -> Vec<PathBuf> {
        std::env::var(k)
            .map(|v| v.split(',').map(PathBuf::from).collect())
            .unwrap_or_default()
    };
    let runs = paths("ETENDUE_BLUR_RUNS");
    assert_eq!(runs.len(), 2, "ETENDUE_BLUR_RUNS=<run a>,<run b>");
    let s = stated(&paths("ETENDUE_BLUR_CELL")[0]);
    let found: Vec<RunFeatures> = runs.iter().map(|r| run_features(r).unwrap()).collect();
    let replays = paths("ETENDUE_BLUR_REPLAYS");
    let replayed: Vec<Option<RunFeatures>> = replays
        .iter()
        .zip(&runs)
        .map(|(o, r)| replay_features(o, r).ok())
        .collect();
    println!(
        "ratios at f/{} (± Gauss–Newton / view-clustered errors; one ratio per camera and run)",
        s.f_number
    );
    for (i, camera) in found[0].cameras.iter().enumerate() {
        let j = found[1]
            .cameras
            .iter()
            .position(|c| c.id == camera.id)
            .unwrap();
        let (a, b) = (of(&found[0], i), of(&found[1], j));
        let (fa, fb) = (fit(&a, camera, s), fit(&b, &found[1].cameras[j], s));
        println!(
            "{}: alone k {} (a), {} (b)",
            camera.id,
            est(&fa.detector_ratio),
            est(&fb.detector_ratio)
        );
        let pair = [
            data(camera, a.clone(), s),
            data(&found[1].cameras[j], b.clone(), s),
        ];
        let start = Shared {
            outer: [
                fa.pupil_magnification.value,
                fa.focus_m.value,
                fa.tilt_azimuth_deg.map_or(0.0, |x| x.value.to_radians()),
            ],
            k: [fa.detector_ratio.value, fb.detector_ratio.value],
            floor: fa.floor_sigma_px.value,
            cost: f64::NAN,
        };
        let two = fit_shared(&pair, &start, false).unwrap();
        let one = fit_shared(&pair, &two, true).unwrap();
        let [se_d, se_a, se_b] = jackknife(&pair, &two);
        let dk = two.k[1] - two.k[0];
        let (r2a, r2b) = (
            residuals(&pair[0], &two, two.k[0]),
            residuals(&pair[1], &two, two.k[1]),
        );
        let (r1a, r1b) = (
            residuals(&pair[0], &one, one.k[0]),
            residuals(&pair[1], &one, one.k[0]),
        );
        let both = |x: &[f64], y: &[f64]| rms(&[x, y].concat());
        println!(
            "  shared optics (m_p {:.3}, focus {:.2} mm, azimuth {:.1}°, floor {:.3} px): k {:.3} ± {se_a:.3} (a), {:.3} ± {se_b:.3} (b), Δk {dk:+.3} ± {se_d:.3} (clustered) = {:.1} σ",
            two.outer[0],
            two.outer[1] * 1e3,
            two.outer[2].to_degrees(),
            two.floor,
            two.k[0],
            two.k[1],
            dk / se_d
        );
        println!(
            "  RMS alone {:.3} / {:.3}; shared, k per run {:.3} / {:.3} (both {:.3}); shared, one k {:.3}: {:.3} / {:.3} (both {:.3}, {:+.1} %); costs {:.1} / {:.1}",
            fa.rms_px,
            fb.rms_px,
            rms(&r2a),
            rms(&r2b),
            both(&r2a, &r2b),
            one.k[0],
            rms(&r1a),
            rms(&r1b),
            both(&r1a, &r1b),
            100.0 * (both(&r1a, &r1b) / both(&r2a, &r2b) - 1.0),
            two.cost,
            one.cost
        );
        println!(
            "  band ratios under the shared optics, 1–2.5 px: a {}; b {}",
            show(&band_ratios(&pair[0], &two, two.k[0]), 1.0, 2.5),
            show(&band_ratios(&pair[1], &two, two.k[1]), 1.0, 2.5)
        );
        println!(
            "  all bands: a {}; b {}",
            show(&band_ratios(&pair[0], &two, two.k[0]), 0.0, 99.0),
            show(&band_ratios(&pair[1], &two, two.k[1]), 0.0, 99.0)
        );
        for (r, name) in replayed.iter().zip(["a", "b"]) {
            let Some(r) = r else { continue };
            let Some(c) = r.cameras.iter().position(|c| c.id == camera.id) else {
                continue;
            };
            let f = of(r, c);
            if f.len() < 300 {
                println!("  replay of {name}: {} features, not fitted", f.len());
                continue;
            }
            let rf = fit(&f, &r.cameras[c], s);
            println!(
                "  replay of {name}: k {}, floor {} px, RMS {:.3} px; bands {}",
                est(&rf.detector_ratio),
                est(&rf.floor_sigma_px),
                rf.rms_px,
                rf.bands
                    .iter()
                    .map(|b| format!(
                        "[{}, {}) {:+.3} k {:.3}",
                        b.sigma_px[0], b.sigma_px[1], b.mean_residual_px, b.local_ratio
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
    }
}
