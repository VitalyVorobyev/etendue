//! `etendue real …`: real datasets (calibration-rs's `dataset.toml` manifests, P20).

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use etendue_cli::calibrate::{self, Report, RunOptions};
use etendue_cli::progress::Control;
use etendue_cli::real;
use etendue_synth::observe::ObservationNoise;

/// `etendue real …`.
#[derive(Subcommand)]
pub enum RealCommand {
    /// Calibrate a real dataset with calibration-rs's dataset runner (detection, then the
    /// manifest's workflow) and keep the run: residuals, σ, the quality verdict and the views
    /// left out. There is no truth, so there is no closed-loop check. A laser manifest's stripes
    /// are found by etendue's stripe detector, and the run reports each camera's laser plane and
    /// stripe residuals.
    Calibrate {
        /// The dataset: a manifest (`dataset.toml`) or its folder, or an id of
        /// `local/datasets.toml` (calibration-rs's public `kuka_1` and `DS8` too).
        dataset: String,
        /// The run's folder (a project's `runs/<name>`): config.json, report.json and
        /// calibration-rs's export as result.json, with the detection cache in `.detections`.
        #[arg(short, long)]
        output: PathBuf,
        /// Read the calibration from calibration-rs's export of it (`vcal run`'s
        /// `calibration.json`, calibration-rs 1.0) instead of calibrating: the dataset is
        /// detected, not solved. The export must be of the manifest's topology and views.
        #[arg(long)]
        export: Option<PathBuf>,
        /// Changes to calibration-rs's default configuration of the manifest's workflow, a TOML
        /// (or `.json`) file as `vcal run --config` reads (`handeye_init.handeye_mode`,
        /// `camera.model`, `target.cover`, …). Give only what differs from the default: a key
        /// calibration-rs does not read is refused, and so is one set to a default it does not
        /// write back. A `detector` table changes the manifest's detector settings
        /// (calibration-rs's `[detector]`): `detector.ringgrid.distortion_aware = {}` detects a
        /// ring grid again through the lens a first calibration gave and calibrates again (about
        /// four times calibration-rs's run time). Kept in the run's config.json; `real replay`
        /// calibrates with it too.
        #[arg(long, conflicts_with = "export")]
        config: Option<PathBuf>,
        /// Start the calibration from a device spec's nominal values (calibration-rs's
        /// `spec.json`, as `vcal run --device-spec` reads it: each camera's lens, pixel pitch and
        /// tilt, the rig's layout, the hand-eye mount) instead of calibration-rs's own
        /// initialisation. Copied into the run's folder (`device_spec.json`); `real replay`
        /// calibrates with it too.
        #[arg(long, conflicts_with = "export")]
        device_spec: Option<PathBuf>,
    },
    /// Build the twin of a real run (`real calibrate`'s output): its result as the truth, its
    /// robot poses, and in each view the points its detector found (with a laser, its planes and
    /// the stripes where the extractor found them), observed with the noise the real residuals
    /// imply. Calibrate it with the real run's workflow and configuration over seeded trials, keep
    /// the run, and set the real run against it: the report, `twin_report.json` in the twin's
    /// folder, is what the studio's Real workspace shows.
    Twin {
        /// The real run's folder (with its `.detections`; the dataset's images must still be
        /// where it found them).
        run: PathBuf,
        /// Trials, with seeds `seed, seed + 1, …`.
        #[arg(long, default_value_t = 1)]
        trials: u32,
        /// The first trial's seed.
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// Calibrate exact (noise-free) observations once: the closed-loop check (G5.1).
        #[arg(long, conflicts_with_all = ["trials", "seed"])]
        exact: bool,
        /// The twin run's folder: config.json, report.json, result.json and the twin's gt.json.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Check the pose planner's σ on a real run's own poses (P20c): its system σ, predicted on
    /// the twin, against the real calibration's σ and a split-half estimate (each half of the
    /// views calibrated on its own, several splits pooled). Gate P1: within 25 %.
    SplitHalf {
        /// The real run's folder (`real calibrate`'s, with its `.detections`).
        run: PathBuf,
        /// Random splits, beside the interleaved one and the halves in capture order.
        #[arg(long, default_value_t = 8)]
        random: usize,
        /// The first random split's seed.
        #[arg(long, default_value_t = 0)]
        seed: u64,
        /// The procedure of every calibration (a built-in id or a procedure file, as
        /// `calibrate --procedure`); by default the planner's model: a rig's hand-eye with the
        /// rig refined, a single camera's own workflow.
        #[arg(long)]
        procedure: Option<String>,
        /// The report (JSON): planner, real and split-half σ, per split and per parameter.
        #[arg(short, long)]
        output: PathBuf,
    },
    /// Replay a real run (P24d): rebuild its cell from the calibration (cameras, rig, hand-eye,
    /// target pose, robot poses) with a light table, a target surface and a sensor
    /// (`cell.json`), render it photometrically at every recorded pose, write the images as a
    /// calibration-rs dataset and calibrate it as the real data was. `replay_report.json` sets
    /// the replay's calibration against its truth and the real run.
    Replay {
        /// The real run's folder (`real calibrate`'s, with its `.detections`; the dataset's
        /// images must still be where it found them).
        run: PathBuf,
        /// The photometric cell (`examples/cell_table.json`).
        #[arg(long)]
        cell: PathBuf,
        /// The output folder: scene, ground truth, images and dataset, the replay's run, the
        /// report.
        #[arg(short, long)]
        output: PathBuf,
        /// Cycles samples per pixel (the cell's by default).
        #[arg(long)]
        samples: Option<u32>,
        /// Render on the CPU instead of the GPU.
        #[arg(long)]
        cpu: bool,
        /// The cover the replay's calibration models: `stated` (default with a cover in the
        /// cell) or `estimate` its thickness, or `none` (default without one).
        #[arg(long, value_enum)]
        cover_model: Option<real::CoverModel>,
        /// Blender executable (default: $ETENDUE_BLENDER, then the platform default).
        #[arg(long)]
        blender: Option<PathBuf>,
        /// Render even if Blender's version differs from the etendue.toml pin.
        #[arg(long)]
        allow_blender_version: bool,
    },
}

pub fn run(command: RealCommand) -> Result<()> {
    match command {
        RealCommand::Calibrate {
            dataset,
            output,
            export,
            config,
            device_spec,
        } => {
            let source = real::resolve(&dataset, &std::env::current_dir()?)?;
            let config = config.as_deref().map(real::read_config).transpose()?;
            match &source.id {
                Some(id) => println!("{id}: {}", source.manifest),
                None => println!("{}", source.manifest),
            }
            let quiet = Control::new(&|_| {}, None);
            let run = match &export {
                Some(export) => {
                    println!("calibration read from {}", export.display());
                    real::import(&source, export, &output, &quiet)?
                }
                None => real::calibrate_with(
                    &source,
                    config.as_ref(),
                    device_spec.as_deref(),
                    &output,
                    &quiet,
                )?,
            };
            print(&run.reports[0]);
            calibrate::write_configured_run(
                &output,
                &source,
                export.as_deref(),
                config.as_ref(),
                device_spec.as_deref(),
                &run,
            )?;
            println!("run → {}", output.display());
            Ok(())
        }
        RealCommand::Twin {
            run,
            trials,
            seed,
            exact,
            output,
        } => twin(&run, trials, seed, exact, &output),
        RealCommand::SplitHalf {
            run,
            random,
            seed,
            procedure,
            output,
        } => {
            let procedure = procedure
                .map(|name| {
                    let (id, procedure) = etendue_cli::procedure::named(&name)?;
                    anyhow::Ok(calibrate::RunProcedure { id, procedure })
                })
                .transpose()?;
            let options = real::SplitHalfOptions {
                random,
                seed,
                procedure,
            };
            let (twin, s) = real::split_half_run(&run, &options, &Control::new(&|_| {}, None))?;
            print_split_half(&twin.source.name(), &s);
            std::fs::write(&output, serde_json::to_string_pretty(&s)? + "\n")?;
            println!("report → {}", output.display());
            Ok(())
        }
        RealCommand::Replay {
            run,
            cell,
            output,
            samples,
            cpu,
            cover_model,
            blender,
            allow_blender_version,
        } => {
            let blender = crate::checked_blender(blender.as_deref(), allow_blender_version, &cell)?;
            let options = real::ReplayOptions {
                output: output.clone(),
                samples,
                cpu,
                cover_model,
            };
            let report = real::replay(&run, &cell, &options, &blender, &crate::console())?;
            print_replay(&report);
            println!("replay → {}", output.join(real::REPLAY_REPORT).display());
            match report.calibration_error {
                Some(error) => Err(anyhow::anyhow!("the replay's calibration failed: {error}")),
                None => Ok(()),
            }
        }
    }
}

fn print_replay(r: &real::ReplayReport) {
    println!(
        "{}: {} views replayed as {} (real: {}), cover model {:?}",
        r.dataset, r.views, r.workflow, r.real_workflow, r.cover.model
    );
    for c in &r.cameras {
        println!(
            "  {:<8} exposure {:.3e} s, white {:.1} black {:.1} DN (Michelson {:.3}), \
             {}/{} features, detection RMS {}",
            c.camera,
            c.exposure.exposure_s,
            c.white_dn,
            c.black_dn,
            c.michelson,
            c.features_detected,
            c.features_expected,
            c.detection_rms_px
                .map_or("—".to_owned(), |x| format!("{x:.4} px"))
        );
    }
    for line in r.first_pass.iter().flat_map(real::FirstPassSummary::lines) {
        println!("{line}");
    }
    match (&r.calibration, &r.calibration_error) {
        (Some(cal), _) => {
            println!(
                "replay reprojection RMS {:.4} px (real {:.4} px); hand-eye {:.4}° {:.4} mm",
                cal.residuals.rms_px, r.real.rms_px, cal.handeye[0], cal.handeye[1]
            );
            if let Some([e, t]) = cal.cover_thickness_m {
                println!("cover thickness {:.4} mm (cell {:.4} mm)", e * 1e3, t * 1e3);
            }
        }
        (None, error) => println!(
            "the replay's calibration failed: {}",
            error.as_deref().unwrap_or("unknown")
        ),
    }
    if let Some(s) = &r.station {
        let [lo, mid, hi] = s.target_height_m;
        println!(
            "station: target {:.3} / {:.3} / {:.3} m above the table, {} view(s) through it, \
             cameras look through the hole: {}",
            lo, mid, hi, s.views_through_table, s.looks_through_hole
        );
    }
    if let Some(c) = &r.closure {
        let handeye = match (
            c.handeye_invariant_mm,
            c.handeye_invariant_deg,
            &c.reference_camera,
        ) {
            (Some(m), Some(d), Some(r)) => format!(
                "{m:.4} mm, {d:.5}° without {r}'s principal-point turn (as calibrated {:.4} mm, \
                 {:.5}°)",
                c.handeye_mm, c.handeye_deg
            ),
            _ => format!("{:.4} mm, {:.5}°", c.handeye_mm, c.handeye_deg),
        };
        println!(
            "G24.4 closure: RMS {:.4} px, hand-eye {handeye}: {}",
            c.reprojection_rms_px,
            if c.pass { "PASS" } else { "FAIL" }
        );
    }
    for n in &r.notes {
        println!("note: {n}");
    }
}

fn print_split_half(dataset: &str, s: &real::SplitHalf) {
    println!(
        "{dataset}: {} views, {}; planner noise {:.4} px{}, view scatter {:.2}",
        s.views,
        s.procedure,
        s.model.pixel_sigma_px,
        s.model.robot.map_or(String::new(), |r| format!(
            ", robot {:.3e} rad, {:.3e} m",
            r.rot_sigma_rad, r.trans_sigma_m
        )),
        s.model.view_scatter
    );
    for r in &s.splits {
        println!(
            "  split {:<12} {:>3} + {:<3} views: halves differ by {:.4} mm, predicted {:.4} mm ({:.2})",
            r.split,
            r.views[0],
            r.views[1],
            r.measured_mm,
            r.predicted_mm,
            r.measured_mm / r.predicted_mm
        );
    }
    for f in &s.failed {
        println!("  split left out: {f}");
    }
    let opt = |x: Option<f64>| x.map_or("—".to_owned(), |x| format!("{x:.4}"));
    println!(
        "system σ: planner {:.4} mm (exact robot poses {:.4}), real {} mm, split-half {:.4} mm",
        s.planner_mm,
        s.planner_exact_robot_mm,
        opt(s.real_mm),
        s.split_half_mm
    );
    if let (Some(w), Some(m)) = (s.white_model, s.planner_white_mm) {
        println!(
            "  white views and the run's robot error{} (P20c's model): {m:.4} mm",
            w.robot.map_or(String::new(), |r| format!(
                " ({:.3e} rad, {:.3e} m)",
                r.rot_sigma_rad, r.trans_sigma_m
            ))
        );
    }
    println!(
        "P1: planner / split-half = {:.3} (within {:.0} %): {}",
        s.ratio(),
        real::P1 * 100.0,
        if s.pass() { "PASS" } else { "FAIL" }
    );
    println!(
        "parameters (RMS over each group): σ planner, real, split-half; real / planner, split-half / planner"
    );
    for g in s.groups() {
        println!(
            "  {:<28} {:>3} {:>10} {:>10} {:>10}   {:>5}  {:.2}",
            g.group,
            g.unit,
            opt(g.planner),
            opt(g.real),
            opt(g.split_half),
            g.real_ratio.map_or("—".to_owned(), |x| format!("{x:.2}")),
            g.split_ratio
        );
    }
}

fn twin(run: &Path, trials: u32, seed: u64, exact: bool, output: &Path) -> Result<()> {
    let quiet = Control::new(&|_| {}, None);
    if exact {
        let twin = real::twin(run)?;
        print_twin(run, &twin, &ObservationNoise::default());
        let options = RunOptions {
            noise: ObservationNoise::default(),
            ..RunOptions::default()
        };
        let doc = calibrate::run_trials(&twin.gt, None, &options, &quiet)?;
        let first = &doc.reports[0];
        println!("{}:", first.workflow);
        print!("{}", first.table());
        calibrate::write_twin_run(output, run, &twin, &options, &doc)?;
        println!("run → {}", output.display());
        return if first.pass {
            Ok(())
        } else {
            Err(anyhow::anyhow!(
                "the twin did not recover its truth ({})",
                first.check_name()
            ))
        };
    }
    let (twin, doc, report) = real::twin_report(run, trials, seed, output, &quiet)?;
    print_twin(run, &twin, &report.noise);
    let first = &doc.reports[0];
    println!("{}:", first.workflow);
    print!("{}", first.table());
    println!("run → {}", output.display());
    let v = &report.versus;
    println!("real against twin, per camera (whiteness: 1 when white):");
    for c in &v.cameras {
        println!(
            "  {}: rms {:.4} / {:.4} px = {:.2}; across the image {:.2} / {:.2}, within views {:.2} / {:.2}",
            c.camera,
            c.real.rms_axis_px,
            c.twin.rms_axis_px,
            c.rms_ratio,
            c.real.spatial,
            c.twin.spatial,
            c.real.view,
            c.twin.view
        );
        if let Some(l) = &c.laser {
            println!(
                "    laser: rms {:.4} / {:.4} px = {:.2} ({:.1} / {:.1} µm from the plane), {} / {} pixels",
                l.real.rms_px,
                l.twin.rms_px,
                l.rms_ratio,
                l.real.rms_m * 1e6,
                l.twin.rms_m * 1e6,
                l.real.pixels,
                l.twin.pixels
            );
        }
    }
    if let Some(scatter) = twin.view_scatter {
        println!(
            "the real σ is scaled by its view scatter, {scatter:.2} (its views vary more than its \
             residual noise predicts)"
        );
    }
    if doc.reports.len() > 1 {
        println!(
            "parameters: real σ, twin σ and std over {} trials, real − twin mean:",
            doc.reports.len()
        );
        for p in &v.params {
            let s = |x: Option<f64>| x.map_or("—".to_owned(), |x| format!("{x:.3e}"));
            println!(
                "  {:<22} {:>3}  real σ {:>10}  twin σ {:>10}  std {:.3e}  {:+.2} σ",
                p.label,
                p.unit,
                s(p.real_sigma),
                s(p.twin_sigma),
                p.twin_std,
                p.distance_sigma
            );
        }
    }
    println!("report → {}", output.join(real::TWIN_REPORT).display());
    Ok(())
}

/// The twin's size and the noise its observations get.
fn print_twin(run: &Path, twin: &real::Twin, noise: &ObservationNoise) {
    let views = || twin.gt.captures.iter().flat_map(|c| &c.views);
    let stripe: usize = views()
        .flat_map(|v| &v.laser_points)
        .map(|s| s.points.len())
        .sum();
    println!(
        "twin of {} ({}): {} views, {} points{}; noise σ {:.4} px{}, robot {:.3e} rad, {:.3e} m",
        run.display(),
        twin.source.name(),
        twin.gt.captures.len(),
        views().map(|v| v.points.len()).sum::<usize>(),
        if stripe > 0 {
            format!(", {stripe} laser pixels")
        } else {
            String::new()
        },
        noise.pixel_sigma_px,
        if stripe > 0 {
            format!(", laser {:.4} px", noise.laser_sigma_px)
        } else {
            String::new()
        },
        noise.robot_rot_sigma_rad,
        noise.robot_trans_sigma_m,
    );
}

/// A JSON enum's name (`warn`, `view_outliers`).
fn name(v: &impl serde::Serialize) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn print(report: &Report) {
    let Some(summary) = &report.real else {
        return;
    };
    println!(
        "{} ({}): {} of {} views used",
        report.workflow, summary.topology, summary.usable_views, summary.total_views
    );
    for r in &summary.rejected {
        println!("  left out {} {}: {}", r.camera, r.image, r.reason);
    }
    for line in summary
        .first_pass
        .iter()
        .flat_map(real::FirstPassSummary::lines)
    {
        println!("{line}");
    }
    let sigma = |i: usize, label: &str| {
        let u = report.uncertainty.as_ref()?;
        let at = |l: &str| u.labels.iter().position(|x| x == l);
        let k = at(&format!("cam{i}.{label}")).or_else(|| at(label))?;
        u.sigma.get(k).copied()
    };
    for (i, cam) in report.estimate.cameras.iter().enumerate() {
        println!("camera {}:", cam.id);
        for (label, value) in ["fx", "fy", "cx", "cy"].iter().zip(cam.intrinsics) {
            match sigma(i, label) {
                Some(s) => println!("  {label} = {value:.3} ± {s:.3} px"),
                None => println!("  {label} = {value:.3} px"),
            }
        }
    }
    let r = &report.residuals;
    println!(
        "reprojection: mean {:.4} px, rms per axis {:.4} px, max {:.4} px over {} points",
        r.mean_px, r.rms_axis_px, r.max_px, r.count
    );
    if let Some(noise) = report.uncertainty.as_ref().and_then(|u| u.noise_px) {
        println!("  noise σ the residuals imply: {noise:.4} px");
    }
    let mut worst: Vec<_> = summary.views.iter().collect();
    worst.sort_by(|a, b| b.mean_px.total_cmp(&a.mean_px));
    for v in worst.iter().take(3) {
        println!(
            "  view {} {}: mean {:.4} px, max {:.4} px",
            v.view, v.camera, v.mean_px, v.max_px
        );
    }
    for l in &summary.lasers {
        println!(
            "laser {}: {} views, {} stripe pixels, rms {:.3} px from the line ({:.1} µm from the \
             plane), max {:.2} px",
            l.camera,
            l.views,
            l.pixels,
            l.rms_px,
            l.rms_m * 1e6,
            l.max_px
        );
    }
    if let Some(q) = &report.quality {
        println!("verdict: {}", name(&q.verdict));
        for c in q.checks.iter().filter(|c| name(&c.status) != "pass") {
            let camera = c.camera.map_or(String::new(), |i| format!(" camera {i}"));
            println!(
                "  {} {}{camera}: {}",
                name(&c.status),
                name(&c.kind),
                c.message
            );
        }
    }
}
