//! `etendue real …`: real datasets (calibration-rs's `dataset.toml` manifests, P20).

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Subcommand;
use etendue_cli::calibrate::{self, RunOptions};
use etendue_cli::progress::Control;
use etendue_cli::real;
use etendue_synth::observe::ObservationNoise;

mod print;

use print::{
    print, print_blur, print_blur_comparison, print_noise, print_replay, print_split_half,
    print_station, print_twin,
};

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
    /// Fit a real run's blur (P25b): from the blur its detector measured at every feature (a ring
    /// grid always measures it, a chessboard with the manifest's `detector.measure_blur`) and its
    /// calibration, each camera's pupil magnification and focus (its plane of best focus), its
    /// detector ratio at the cell's f-number and its blur floor. Writes `blur_report.json` (the
    /// fit, its residuals over σ, its uncertainty) and `cell.json`: the cell with that blur, which
    /// `real replay` renders.
    Blur {
        /// The real run's folder (`real calibrate`'s, with its `.detections`; the dataset's images
        /// must still be where it found them).
        run: PathBuf,
        /// The photometric cell whose optics the fit uses (pixel pitch, f-number, wavelength).
        #[arg(long)]
        cell: PathBuf,
        /// The output folder: `blur_report.json` and `cell.json`.
        #[arg(short, long)]
        output: PathBuf,
        /// The lens's f-number, if not the cell's `optics.f_number`: the detector ratio is fitted
        /// against it.
        #[arg(long)]
        f_number: Option<f64>,
        /// The replay's own detector ratio on its discs (by default the board's, gate G25.3): the
        /// cell renders at the f-number that gives the fitted blur under it.
        #[arg(long)]
        render_ratio: Option<f64>,
        /// Keep the physical tilt where the calibrated tilt puts it (by default its azimuth about
        /// the axis is fitted too, which turns the plane of best focus).
        #[arg(long)]
        fixed_tilt: bool,
        /// A replay of the run (`real replay`'s output folder): also compare its blur and
        /// detections, read against its truth, with the run's (gate G25.5) and write
        /// `blur_comparison.json`. Its calibration need not have succeeded.
        #[arg(long)]
        replay: Option<PathBuf>,
    },
    /// Measure a dataset's pixel noise against level from single frames (P29): per camera (its
    /// region of the frames), a high-pass residual on flat pixels binned by level, the law
    /// `var = a + b·(level − black)` fitted to it and the sensor it implies, for the target frames
    /// and the laser frames (the manifest's `laser_images`, or `laser_<k>.png` beside each
    /// `target_<k>.png`). With `--sensor`, the photometric document's sensor model is measured
    /// the same way on its own frames and set against the dataset, level for level.
    Noise {
        /// The dataset: a manifest or its folder (a rendered dataset's `dataset.json` too), or an
        /// id of `local/datasets.toml`.
        dataset: String,
        /// The report (JSON).
        #[arg(short, long)]
        output: PathBuf,
        /// A photometric document (`render --photometric`'s) whose sensor model the frames are set
        /// against: its target frames, and its laser frames if it has a `laser_frame`.
        #[arg(long)]
        sensor: Option<PathBuf>,
        /// The black level, DN (by default the laser frames' floor, else the target frames').
        #[arg(long)]
        black_level: Option<f64>,
        /// The largest smoothed gradient of a flat pixel's neighbourhood, DN per pixel (or 1 % of
        /// its level per pixel, if larger).
        #[arg(long, default_value_t = 0.5)]
        max_gradient: f64,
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
        /// The robot poses the views are posed by: as `recorded`, or as the real calibration
        /// `corrected` them (the poses its hand-eye was found with).
        #[arg(long, value_enum, default_value_t = real::RobotPoses::Recorded)]
        robot_poses: real::RobotPoses,
        /// Blender executable (default: $ETENDUE_BLENDER, then the platform default).
        #[arg(long)]
        blender: Option<PathBuf>,
        /// Render even if Blender's version differs from the etendue.toml pin.
        #[arg(long)]
        allow_blender_version: bool,
    },
    /// Write a real run's rig as a library component: its cameras as calibrated (and its lasers,
    /// from the run's laser planes or a plane file), in the rig's symmetric frame (the pupils'
    /// centroid at the origin, the mean viewing direction along +Z, camera 0 on +X). Writes
    /// `<id>.json` (a library rig whose units are the ones as built), `target_poses.json` (where
    /// each view put the target in that frame) and `station.json` (the rig in numbers, with the
    /// lasers' assembly check: stripes along the image rows, a regular polygon around the axis).
    Station {
        /// The real run's folder (`real calibrate`'s; the dataset's images must still be where
        /// it found them).
        run: PathBuf,
        /// The output folder.
        #[arg(short, long)]
        output: PathBuf,
        /// The component's id (its file stem).
        #[arg(long, default_value = "rig")]
        id: String,
        /// The component's name (by default its id).
        #[arg(long)]
        name: Option<String>,
        /// Laser planes from another calibration of the device: `{"version": 1, "planes":
        /// [{"frame": <camera id>, "convention": "unit_normal_offset_m", "normal": [..],
        /// "distance": d}]}`, each plane in its own camera's frame, metres. By default the run's
        /// own laser planes, if it calibrated any.
        #[arg(long)]
        lasers: Option<PathBuf>,
        /// The cameras' pixel pitch, micrometres. With `--f-number` and `--focus-distance-m`
        /// each camera gets physical optics (the thin lens of its calibrated focal length) and
        /// the pinhole they derive; without them it keeps its calibrated pinhole.
        #[arg(long, requires_all = ["f_number", "focus_distance_m"])]
        pixel_pitch_um: Option<f64>,
        /// The lenses' f-number.
        #[arg(long, requires = "pixel_pitch_um")]
        f_number: Option<f64>,
        /// The focus distance from the image plane, metres.
        #[arg(long, requires = "pixel_pitch_um")]
        focus_distance_m: Option<f64>,
        /// The heights along the rig's axis the lasers' fans cover, metres: near, far. By
        /// default the range of the run's target heights.
        #[arg(long, num_args = 2, value_names = ["NEAR", "FAR"])]
        range_m: Option<Vec<f64>>,
        /// The lasers' wavelength, nanometres.
        #[arg(long, default_value_t = 405.0)]
        wavelength_nm: f64,
        /// The lasers' beam-waist radius (1/e²), micrometres.
        #[arg(long, default_value_t = 100.0)]
        beam_waist_um: f64,
        /// The lasers' optical power, milliwatts.
        #[arg(long)]
        laser_power_mw: Option<f64>,
        /// The emitters' height along the rig's axis, millimetres: a calibration gives a
        /// laser's plane, not where its emitter sits in it.
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        emitter_height_mm: f64,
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
        RealCommand::Blur {
            run,
            cell,
            output,
            f_number,
            render_ratio,
            fixed_tilt,
            replay,
        } => {
            let options = real::BlurOptions {
                f_number,
                render_ratio,
                fixed_tilt,
                ..real::BlurOptions::default()
            };
            let cell_path = cell;
            let (report, cell) = real::blur(&run, &cell_path, &options)?;
            print_blur(&report);
            std::fs::create_dir_all(&output)?;
            let write = |name: &str, text: String| -> Result<()> {
                std::fs::write(output.join(name), text + "\n")?;
                Ok(())
            };
            write(real::BLUR_REPORT, serde_json::to_string_pretty(&report)?)?;
            write("cell.json", serde_json::to_string_pretty(&cell)?)?;
            if let Some(replay) = replay {
                let comparison = real::compare_replay(&run, &replay, &options)?;
                print_blur_comparison(&comparison);
                write(
                    "blur_comparison.json",
                    serde_json::to_string_pretty(&comparison)?,
                )?;
            }
            println!("blur → {}", output.display());
            Ok(())
        }
        RealCommand::Noise {
            dataset,
            output,
            sensor,
            black_level,
            max_gradient,
        } => {
            let source = real::resolve(&dataset, &std::env::current_dir()?)?;
            let options = real::NoiseOptions {
                estimator: real::EstimatorSettings {
                    max_gradient_dn_per_px: max_gradient,
                    ..real::EstimatorSettings::default()
                },
                black_level_dn: black_level,
                sensor: sensor
                    .as_deref()
                    .map(etendue_cli::render::photometric::read)
                    .transpose()?,
                ..real::NoiseOptions::default()
            };
            let report = real::noise(&source, &options)?;
            print_noise(&report);
            std::fs::write(&output, serde_json::to_string_pretty(&report)? + "\n")?;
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
            robot_poses,
            blender,
            allow_blender_version,
        } => {
            let blender = crate::checked_blender(blender.as_deref(), allow_blender_version, &cell)?;
            let options = real::ReplayOptions {
                output: output.clone(),
                samples,
                cpu,
                cover_model,
                robot_poses,
            };
            let report = real::replay(&run, &cell, &options, &blender, &crate::console())?;
            print_replay(&report);
            println!("replay → {}", output.join(real::REPLAY_REPORT).display());
            match report.calibration_error {
                Some(error) => Err(anyhow::anyhow!("the replay's calibration failed: {error}")),
                None => Ok(()),
            }
        }
        RealCommand::Station {
            run,
            output,
            id,
            name,
            lasers,
            pixel_pitch_um,
            f_number,
            focus_distance_m,
            range_m,
            wavelength_nm,
            beam_waist_um,
            laser_power_mw,
            emitter_height_mm,
        } => {
            let optics = match (pixel_pitch_um, f_number, focus_distance_m) {
                (Some(pitch), Some(f_number), Some(focus_distance_m)) => Some(real::ThinLens {
                    pixel_pitch_m: pitch * 1e-6,
                    f_number,
                    focus_distance_m,
                }),
                _ => None,
            };
            let options = real::StationOptions {
                name: name.unwrap_or_else(|| id.clone()),
                id,
                optics,
                planes: lasers,
                beam: real::Beam {
                    wavelength_nm,
                    beam_waist_m: beam_waist_um * 1e-6,
                    power_w: laser_power_mw.map(|mw| mw * 1e-3),
                    emitter_height_m: emitter_height_mm * 1e-3,
                },
                range_m: range_m.map(|r| [r[0], r[1]]),
            };
            let station = real::station(&run, &options)?;
            print_station(&station.summary);
            std::fs::create_dir_all(&output)?;
            let write = |name: &str, text: String| -> Result<()> {
                std::fs::write(output.join(name), text + "\n")?;
                Ok(())
            };
            let file = format!("{}.json", station.item.id);
            write(&file, serde_json::to_string_pretty(&station.item)?)?;
            write(
                "target_poses.json",
                serde_json::to_string_pretty(&station.rig_se3_target)?,
            )?;
            write(
                "station.json",
                serde_json::to_string_pretty(&serde_json::json!({
                    "rig": file,
                    "target": station.target,
                    "summary": station.summary,
                }))?,
            )?;
            println!("station → {}", output.display());
            Ok(())
        }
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
