//! Does one detector ratio per camera hold across calibration patterns (P25b, the owner's
//! expectation)? A test-only harness on runs kept on disk: two runs of the same cameras (the
//! six-camera rig's plain and coded ring-grid datasets) fitted each on its own, then jointly (one
//! set of optics, one ratio and one floor per camera over both runs' features), and the residual
//! `σ_model − σ_measured` against the model's σ in bands, per run, under the joint fit. With the
//! runs' replays, each replay's own fit too: its detector reads renders whose blur is the model's
//! exactly, so a trend of its ratio with σ is the detector's, not the optics model's.
//!
//! `ETENDUE_BLUR_RUNS=<run a>,<run b> ETENDUE_BLUR_CELL=<cell> [ETENDUE_BLUR_REPLAYS=<replay a>,<replay b>]
//! cargo test --release -p etendue-cli pattern_dependence -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use super::features::{Feature, RunFeatures, run_features};
use super::fit::{Data, Params};
use super::model::StatedOptics;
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

fn fit(
    found: &[&Feature],
    camera: &etendue_synth::twin::TwinCamera,
    s: StatedOptics,
) -> CameraBlurFit {
    let o = BlurOptions::default();
    fit_camera(camera, found.to_vec(), s, o.loss_px, 1.0, false).unwrap()
}

fn params(f: &CameraBlurFit) -> Params {
    Params {
        m_p: f.pupil_magnification.value,
        focus_m: f.focus_m.value,
        azimuth_rad: f.tilt_azimuth_deg.map_or(0.0, |a| a.value.to_radians()),
        k: f.detector_ratio.value,
        floor_px: f.floor_sigma_px.value,
    }
}

/// The residuals of `p` over `features`.
fn residuals(
    features: &[&Feature],
    camera: &etendue_synth::twin::TwinCamera,
    s: StatedOptics,
    p: &Params,
) -> (Vec<f64>, Vec<f64>) {
    let measured: Vec<f64> = features.iter().map(|f| f.sigma_px()).collect();
    let data = Data {
        camera,
        features: features.to_vec(),
        measured: measured.clone(),
        fixed: s,
        loss_px: BlurOptions::default().loss_px,
    };
    (data.residuals(p).unwrap(), measured)
}

fn rms(r: &[f64]) -> f64 {
    let v: Vec<f64> = r.iter().copied().filter(|x| x.is_finite()).collect();
    (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt()
}

/// Mean residual (px) in bands of the model's σ, `[lo, hi, n, mean]` where a band has 30 or more.
fn bands(r: &[f64], measured: &[f64]) -> Vec<[f64; 4]> {
    BANDS
        .windows(2)
        .filter_map(|w| {
            let v: Vec<f64> = r
                .iter()
                .zip(measured)
                .filter(|(r, m)| r.is_finite() && (w[0]..w[1]).contains(&(*m + *r)))
                .map(|(r, _)| *r)
                .collect();
            (v.len() >= 30).then(|| {
                [
                    w[0],
                    w[1],
                    v.len() as f64,
                    v.iter().sum::<f64>() / v.len() as f64,
                ]
            })
        })
        .collect()
}

fn show(b: &[[f64; 4]]) -> String {
    b.iter()
        .map(|[lo, hi, n, m]| {
            format!(
                "[{lo}, {}) {n}: {m:+.3}",
                if *hi > 50.0 {
                    "∞".to_owned()
                } else {
                    hi.to_string()
                }
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn est(e: &super::Estimate, scale: f64, digits: usize) -> String {
    match e.sigma {
        Some(s) => format!("{:.digits$} ± {:.digits$}", e.value * scale, s * scale),
        None => format!("{:.digits$}", e.value * scale),
    }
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
        "ratios at f/{} (one per camera; no correction over σ or pattern)",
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
        let both: Vec<&Feature> = a.iter().chain(&b).copied().collect();
        let joint = fit(&both, camera, s);
        let p = params(&joint);
        let (ra, ma) = residuals(&a, camera, s, &p);
        let (rb, mb) = residuals(&b, camera, s, &p);
        let ka = fa.detector_ratio;
        let kb = fb.detector_ratio;
        let diff = kb.value - ka.value;
        let se = (ka.sigma.unwrap_or(0.0).powi(2) + kb.sigma.unwrap_or(0.0).powi(2)).sqrt();
        println!(
            "{}: k {} (a) / {} (b), difference {diff:+.3} = {:.1} σ; joint k {}, m_p {}, focus {} mm, \
             floor {} px, azimuth {}°",
            camera.id,
            est(&ka, 1.0, 3),
            est(&kb, 1.0, 3),
            diff / se,
            est(&joint.detector_ratio, 1.0, 3),
            est(&joint.pupil_magnification, 1.0, 3),
            est(&joint.focus_m, 1e3, 1),
            est(&joint.floor_sigma_px, 1.0, 3),
            joint
                .tilt_azimuth_deg
                .as_ref()
                .map_or("—".to_owned(), |e| est(e, 1.0, 1)),
        );
        println!(
            "  RMS on a {:.3} px alone, {:.3} joint; on b {:.3} alone, {:.3} joint; joint over both {:.3}",
            fa.rms_px,
            rms(&ra),
            fb.rms_px,
            rms(&rb),
            joint.rms_px
        );
        println!("  joint residual by model σ, a: {}", show(&bands(&ra, &ma)));
        println!("  joint residual by model σ, b: {}", show(&bands(&rb, &mb)));
        for (k, (r, name)) in replayed.iter().zip(["a", "b"]).enumerate() {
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
            let (rr, rm) = residuals(&f, &r.cameras[c], s, &params(&rf));
            println!(
                "  replay of {name} (run {k}): k {} at f/{}, RMS {:.3} px; residual by model σ: {}",
                est(&rf.detector_ratio, 1.0, 3),
                s.f_number,
                rf.rms_px,
                show(&bands(&rr, &rm))
            );
        }
    }
}
