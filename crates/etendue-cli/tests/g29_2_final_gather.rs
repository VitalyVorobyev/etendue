//! Gate G29.2 (P29 step 1b), the empty cell: G28.2's cell rendered by final gather against the
//! same radiosity solve.
//!
//! G28.2's set-up (`g28/mod.rs`): an empty closed 1 × 1 × 1 m cell of wall reflectance 0.56, 0.90
//! and 0.95, four cove strips, the centre of each face and two cards. Each shot (one probe each)
//! takes its own gather. Two seeds at the studio's final 256 samples per pixel; the walls'
//! radiance and the cards' irradiance (the mean of both seeds) within [`G29_2_TOLERANCE`] of the
//! solve. Reported: the wall over a strip against the solve's final gather, the noise per pixel
//! (half the seeds' difference over √2, relative to the level), the standard error of the mean
//! from the two seeds, and the time per frame with its gather.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g29_2_final_gather -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run; `ETENDUE_G24_SAMPLES` overrides the
//! samples per pixel. The furnished cell's part of the gate is measured on private documents
//! (docs/measurements/g29_2_final_gather.md).

mod g24;
mod g28;

use std::f64::consts::PI;
use std::sync::Mutex;
use std::time::Instant;

use etendue_cli::progress::{Control, Progress};
use etendue_cli::render::{Blender, run_blender};
use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{EnclosureLight, RenderJob};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{out_dir, reuse, root, samples};
use g28::{CARD_RHO, DIVISIONS, SIZE, cell, cell_job, probes, read, solve};

const G29_2_TOLERANCE: f64 = 0.03;

/// Renders `job` into `dir` (or reuses an earlier run) and returns, per shot in order, its
/// gather's time and the time from the gather's end to the frame's.
fn render_gathered(job: &RenderJob, dir: &std::path::Path) -> Vec<(f64, f64)> {
    let path = dir.join("times.json");
    if reuse(dir) && path.is_file() {
        return serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    }
    let marks: Mutex<Vec<(Instant, String)>> = Mutex::new(Vec::new());
    let report = |p: Progress| {
        if let Progress::Log { line } = p
            && line.starts_with("etendue: ")
        {
            marks.lock().unwrap().push((Instant::now(), line));
        }
    };
    let blender = Blender::find(None, &[&root()]).unwrap();
    run_blender(&blender.exe, job, dir, &Control::new(&report, None)).unwrap();
    let marks = marks.into_inner().unwrap();
    let mut times = Vec::new();
    let mut gathered: Option<(Instant, f64)> = None;
    for (at, line) in marks {
        if let Some(rest) = line.strip_prefix("etendue: gathered ") {
            let seconds: f64 = rest
                .rsplit_once(" in ")
                .and_then(|(_, s)| s.trim_end_matches(" s").parse().ok())
                .unwrap();
            gathered = Some((at, seconds));
        } else if line.starts_with("etendue: rendered ")
            && let Some((end, seconds)) = gathered.take()
        {
            times.push((seconds, (at - end).as_secs_f64()));
        }
    }
    std::fs::write(&path, serde_json::to_string(&times).unwrap()).unwrap();
    times
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g29_2_the_empty_cell_by_final_gather_against_its_radiosity() {
    let spp = samples(256);
    let wide = CanonicalCamera::pinhole(160.0, [160, 160], PixelCentre::Integer);
    let tele = CanonicalCamera::pinhole(800.0, [160, 160], PixelCentre::Integer);
    let probes = probes();
    println!(
        "G29.2: G28.2's closed {SIZE} m cell by final gather, {spp} samples/px, seeds 0 and 1, \
         reference on {DIVISIONS}³ patches"
    );
    let mut worst = 0.0_f64;
    for rho in [0.56, 0.90, 0.95] {
        let scene = cell(rho);
        let solved = solve(&scene, DIVISIONS);
        let mut readings = Vec::new();
        let mut times = Vec::new();
        for seed in [0, 1] {
            let mut job = cell_job(
                &scene,
                &probes,
                spp,
                None,
                EnclosureLight::FinalGather,
                [&wide, &tele],
            );
            job.render.seed = seed;
            let dir = out_dir(&format!(
                "g29_2/rho{:02}_seed{seed}",
                (rho * 100.0_f64).round() as u32
            ));
            times.extend(render_gathered(&job, &dir));
            readings.push(
                probes
                    .iter()
                    .enumerate()
                    .map(|(k, probe)| {
                        let img = read_exr_combined(&dir.join(format!("exr/p{k}.exr"))).unwrap();
                        read(probe, &img, if probe.wide { &wide } else { &tele }, &solved)
                    })
                    .collect::<Vec<_>>(),
            );
        }
        let n = times.len() as f64;
        let gather = times.iter().map(|t| t.0).sum::<f64>() / n;
        let frame = times.iter().map(|t| t.1).sum::<f64>() / n;
        println!(
            "ρ = {rho}: per shot (160 × 160 px), gather {gather:.2} s, frame {frame:.2} s after it"
        );
        println!(
            "  {:<11} {:>5} {:>10} {:>10} {:>9} {:>8} {:>9} {:>10} {:>9}",
            "probe", "px", "render", "reference", "error", "SE", "noise/px", "gathered", "error"
        );
        for (k, probe) in probes.iter().enumerate() {
            let (a, b) = (&readings[0][k], &readings[1][k]);
            let rendered = 0.5 * (a.rendered + b.rendered);
            let error = rendered / a.reference - 1.0;
            let se = 0.5 * (a.rendered - b.rendered).abs() / a.reference;
            let diffs: Vec<f64> = a
                .values
                .iter()
                .zip(&b.values)
                .map(|(x, y)| (x - y) / 2.0_f64.sqrt())
                .collect();
            let noise =
                (diffs.iter().map(|d| d * d).sum::<f64>() / diffs.len() as f64).sqrt() / rendered;
            if probe.gated {
                worst = worst.max(error.abs());
            }
            let scale = if probe.card.is_some() {
                PI / CARD_RHO
            } else {
                1.0
            };
            let gathered = a.gathered.map_or(String::new(), |g| {
                format!("{g:>10.5} {:>+8.3}%", 100.0 * (rendered / g - 1.0))
            });
            println!(
                "  {:<11} {:>5} {:>10.5} {:>10.5} {:>+8.3}% {:>7.3}% {:>8.3}% {gathered:>21}{}",
                probe.name,
                a.pixels,
                scale * rendered,
                scale * a.reference,
                100.0 * error,
                100.0 * se,
                100.0 * noise,
                if probe.gated { "" } else { "  (reported)" }
            );
        }
    }
    println!(
        "  worst gated error {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G29_2_TOLERANCE,
        if worst <= G29_2_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G29_2_TOLERANCE, "{worst}");
}
