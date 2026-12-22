//! `etendue` — command-line interface.
//!
//! ```text
//! etendue validate <scene.json> [<scenario.json>]
//! etendue bake <scene.json> <scenario.json> -o <baked.json> [--pretty]
//! etendue render <scene.json> <scenario.json> -o <out_dir> [--samples N] [--supersample S]
//! etendue gt <scene.json> <scenario.json> -o <out_dir>
//! etendue detect <dataset_dir>
//! etendue calibrate <dataset_dir> [--noise <noise.json>] [--trials N] [--camera ID] [--features <features.json>] [-o <report.json>]
//! etendue real calibrate <id | dataset.toml> -o <run_dir>
//! etendue glare <scene.json> <scenario.json> [-o <report.json>] [--height MIN MAX]
//! etendue light score <scene.json> <scenario.json> --photometric <document.json>
//! etendue scenario from-poses <poses.json> --robot <id> -o <scenario.json> [--scene <scene.json>]
//! ```
//!
//! The pipeline itself is the `etendue_cli` library; this is its command
//! line, plus the gate measurements (`measure`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use etendue_cli::progress::{self, Control};
use etendue_cli::render::{Blender, RenderOptions};
use etendue_cli::{bake_file, detect, export, gt, load, read_json, render};
use etendue_kinematics::{BakeOptions, RobotModel, compile};
use etendue_scene::{ScenarioSpec, SceneSpec};
use etendue_synth::sensor::SensorModel;

mod calibrate_cmd;
mod corners;
mod glare_cmd;
mod library_cmd;
mod light_cmd;
mod measure;
mod real_cmd;
mod scenario_cmd;

#[derive(Parser)]
#[command(
    name = "etendue",
    version,
    about = "etendue: calibration-cell scenes and scenarios, ground truth, Blender rendering and detection"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a scene (robot models, frame tree) and optionally a
    /// scenario (compiled in full: limits, IK reachability).
    Validate {
        /// Scene file.
        scene: PathBuf,
        /// Scenario file.
        scenario: Option<PathBuf>,
    },
    /// Work with project folders: a manifest, its cells and its component library.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Work with component libraries: a user bank, a project's library, the built-ins.
    Library {
        #[command(subcommand)]
        command: library_cmd::LibraryCommand,
    },
    /// Compile a scenario and write the baked scenario (the world pose of
    /// every frame at every sample).
    Bake {
        /// Scene file.
        scene: PathBuf,
        /// Scenario file.
        scenario: PathBuf,
        /// Output file.
        #[arg(short, long)]
        output: PathBuf,
        /// Indent the JSON output.
        #[arg(long)]
        pretty: bool,
        /// Also record joint velocities and accelerations in every sample.
        #[arg(long)]
        derivatives: bool,
    },
    /// Export a scenario's motion: the tool pose and joints at every capture
    /// (CSV or JSON), the timed joint trajectory (CSV), the motion report
    /// (limit use, joint margins, singularities), and the scenario with every
    /// IK solution stored.
    Export {
        /// Scene file.
        scene: PathBuf,
        /// Scenario file.
        scenario: PathBuf,
        /// The robot to export (default: the scene's only robot).
        #[arg(long)]
        robot: Option<String>,
        /// Tool pose and joints at every capture (`.csv` or `.json`).
        #[arg(long)]
        captures: Option<PathBuf>,
        /// Timed joint trajectory: positions, velocities, accelerations (`.csv`).
        #[arg(long)]
        trajectory: Option<PathBuf>,
        /// Motion report (`.json`).
        #[arg(long)]
        report: Option<PathBuf>,
        /// The scenario with every `ptp_pose`'s joint configuration stored (`.json`).
        #[arg(long)]
        resolved: Option<PathBuf>,
    },
    /// Write the analytic ground truth of a scenario: `dataset.json`
    /// (a calibration-rs dataset), `robot_poses.json` and `gt.json`. The
    /// images it names are what `etendue render` writes into the same directory.
    Gt {
        /// Scene file.
        scene: PathBuf,
        /// Scenario file.
        scenario: PathBuf,
        /// Output directory.
        #[arg(short, long)]
        output: PathBuf,
        /// Leave the robot's and the parts' meshes out: no point is hidden by them.
        #[arg(long)]
        no_occlusion: bool,
    },
    /// Detect the target in a rendered dataset (`etendue gt` plus `etendue
    /// render` in one directory) with calibration-rs's detector (calib-targets'
    /// for a marker board and a PuzzlePole) and write `features.json`: the
    /// detected pixel of each target point per view, checked against the
    /// analytic ground truth.
    Detect {
        /// Dataset directory (gt.json, images/).
        dir: PathBuf,
        /// How corners are found and placed (calibration-rs's `[detector.chess_corners]`):
        /// `chess`, `radon`, `saddle_point` (ChESS placed by the saddle-point refiner) or
        /// `radon_locator` (ChESS placed by Radon). Without it, the saddle point on a
        /// chessboard or PuzzleBoard and the Radon locator on the other kinds. They were compared on
        /// synthetic renders only.
        #[arg(long)]
        corners: Option<etendue_cli::detect::Corners>,
        /// How a ring grid's marker centres are estimated: `ellipse` (calibration-rs's default)
        /// or `photometric` (its fit of each marker's image).
        #[arg(long, value_enum, default_value_t = RinggridCenters::Ellipse)]
        ringgrid_centers: RinggridCenters,
    },
    /// Calibrate a dataset (`etendue gt`'s directory) with calibration-rs and
    /// compare the result with its ground truth. On exact observations this is
    /// the closed-loop check: the calibration (and the laser plane, with
    /// lasers) must recover the ground truth within tolerance, or the command fails.
    Calibrate {
        /// Dataset directory (gt.json).
        dir: PathBuf,
        /// Observation noise: a JSON file of noise levels and a seed (see the
        /// book's Command line page); without it, the exact ground-truth pixels.
        #[arg(long)]
        noise: Option<PathBuf>,
        /// Repeat with seeds `seed, seed + 1, …` and report each row's spread.
        #[arg(long, default_value_t = 1)]
        trials: u32,
        /// Calibrate this camera of a rig alone (single-camera hand-eye).
        #[arg(long)]
        camera: Option<String>,
        /// The calibration procedure: a built-in's id (intrinsics, stereo, handeye, rig_handeye,
        /// laser_head, laser_rig) or a procedure file; without it, the choice by the dataset's
        /// shape.
        #[arg(long)]
        procedure: Option<String>,
        /// Observations from `etendue detect` instead of the ground truth.
        #[arg(long)]
        features: Option<PathBuf>,
        /// Laser pixels from `etendue detect` (default: laser_features.json
        /// next to --features).
        #[arg(long)]
        laser_features: Option<PathBuf>,
        /// The cover the calibration models over the target: `auto` (the dataset's cover,
        /// `stated`, in every workflow; a laser line read where the cover scatters it),
        /// `stated`, `estimate` its thickness (one camera holds the stated one), or `none`.
        #[arg(long, value_enum, default_value_t = CoverModelArg::Auto)]
        cover_model: CoverModelArg,
        /// A ring grid's distortion-aware second pass (calibration-rs's
        /// `detector.ringgrid.distortion_aware`): calibrate from --features, detect each
        /// calibrated camera's images again through the lens it gave, and calibrate again from
        /// those detections (about four times the run time). A procedure's `distortion_aware`
        /// asks for it too. Needs --features.
        #[arg(long)]
        distortion_aware: bool,
        /// Write the report (JSON) here.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Keep the run in this folder: config.json, report.json, and calibration-rs's own
        /// export as result.json (a project's `runs/<name>`).
        #[arg(long)]
        run: Option<PathBuf>,
    },
    /// Real datasets: calibration-rs's dataset.toml manifests of real images and robot poses.
    Real {
        #[command(subcommand)]
        command: real_cmd::RealCommand,
    },
    /// A designed light station (calib-light's station document).
    Station {
        #[command(subcommand)]
        command: StationCommand,
    },
    /// The mirror-footprint glare criterion at every capture: where each camera sees the light
    /// mirrored in the target's cover, an edge of it across the pattern, the veil's contrast.
    Glare(glare_cmd::GlareArgs),
    /// Predict what a cell's light lets the detector find, without a render.
    #[command(subcommand)]
    Light(light_cmd::LightCommand),
    /// Build scenarios.
    Scenario {
        #[command(subcommand)]
        command: scenario_cmd::ScenarioCommand,
    },
    /// Render every capture of a scenario with Blender: canonical
    /// pinhole EXRs, remapped onto each calibrated camera as PNGs.
    Render {
        /// Scene file.
        scene: PathBuf,
        /// Scenario file, or a baked scenario (`etendue real replay`'s `baked.json`).
        scenario: PathBuf,
        /// Output directory (job.json, exr/, images/).
        #[arg(short, long)]
        output: PathBuf,
        /// Render backend.
        #[arg(long, value_enum, default_value_t = Backend::Blender)]
        backend: Backend,
        /// Cycles samples per pixel.
        #[arg(long, default_value_t = render::DEFAULT_SAMPLES)]
        samples: u32,
        /// Cycles seed.
        #[arg(long, default_value_t = render::DEFAULT_SEED)]
        seed: u32,
        /// Render on the CPU instead of the GPU.
        #[arg(long)]
        cpu: bool,
        /// Canonical pixels per camera pixel at the image centre.
        #[arg(long, default_value_t = render::DEFAULT_SUPERSAMPLE)]
        supersample: f64,
        /// Linear scale before sRGB encoding (without `--sensor`).
        #[arg(long, default_value_t = render::DEFAULT_EXPOSURE)]
        exposure: f32,
        /// Radiance of a uniform white environment (0 = scene lights only). Without it a
        /// photometric render takes the scene's `ambient` (none = 0) and a picture render 1.
        #[arg(long)]
        ambient: Option<f64>,
        /// Laser images: the fraction of the scene's light left on with the laser.
        #[arg(long, default_value_t = render::DEFAULT_LASER_AMBIENT)]
        laser_ambient: f32,
        /// Blender executable (default: $ETENDUE_BLENDER, then the platform default).
        #[arg(long)]
        blender: Option<PathBuf>,
        /// Render even if Blender's version differs from the etendue.toml pin.
        #[arg(long)]
        allow_blender_version: bool,
        /// Render only these cameras (repeatable).
        #[arg(long = "camera")]
        cameras: Vec<String>,
        /// A sensor model JSON file (see the book's Rendering page): exposure, noise,
        /// quantisation; images become raw mono PNGs. Without it, `--exposure` and sRGB PNGs.
        #[arg(long)]
        sensor: Option<PathBuf>,
        /// A photometric sensor JSON file instead of `--sensor` (the book's Rendering page): the
        /// camera equation, a library sensor and an exposure; writes photometric_report.json.
        #[arg(long, conflicts_with = "sensor")]
        photometric: Option<PathBuf>,
        /// How a scene's enclosure is lit: by final gather (each pose bakes its walls' radiance,
        /// then the walls emit it), or by brute-force path tracing, the reference.
        #[arg(long, value_enum, default_value_t = EnclosureLightArg::FinalGather)]
        enclosure_light: EnclosureLightArg,
    },
    /// Measure a gate that needs Blender (development only; results go to
    /// docs/measurements/).
    #[command(hide = true)]
    Measure {
        /// Which gate.
        #[arg(value_enum)]
        gate: Gate,
        /// Output directory.
        #[arg(short, long)]
        output: PathBuf,
        /// Cycles samples per pixel.
        #[arg(long, default_value_t = 256)]
        samples: u32,
        /// Canonical supersampling.
        #[arg(long, default_value_t = 4.0)]
        supersample: f64,
        /// Blender executable.
        #[arg(long)]
        blender: Option<PathBuf>,
        /// Run even if Blender's version differs from the pin.
        #[arg(long)]
        allow_blender_version: bool,
        /// Scene (gates that render a scene).
        #[arg(long, default_value = "examples/eye_in_hand_ur5e/scene.json")]
        scene: PathBuf,
        /// Scenario (gates that render a scene).
        #[arg(long, default_value = "examples/eye_in_hand_ur5e/scenario.json")]
        scenario: PathBuf,
    },
}

/// `etendue calibrate --cover-model`.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum CoverModelArg {
    Auto,
    Stated,
    Estimate,
    None,
}

impl From<CoverModelArg> for Option<etendue_cli::calibrate::CoverModel> {
    fn from(v: CoverModelArg) -> Self {
        use etendue_cli::calibrate::CoverModel;
        match v {
            CoverModelArg::Auto => None,
            CoverModelArg::Stated => Some(CoverModel::Stated),
            CoverModelArg::Estimate => Some(CoverModel::Estimate),
            CoverModelArg::None => Some(CoverModel::None),
        }
    }
}

/// `etendue detect --ringgrid-centers`.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum RinggridCenters {
    Ellipse,
    Photometric,
}

impl From<RinggridCenters> for detect::RingCentres {
    fn from(v: RinggridCenters) -> Self {
        match v {
            RinggridCenters::Ellipse => Self::Ellipse,
            RinggridCenters::Photometric => Self::Photometric,
        }
    }
}

/// Gates measured by `etendue measure`.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum Gate {
    /// Pixel-centre convention probe with emissive spheres.
    #[value(name = "g4-1")]
    G41,
    /// Chess-corners bias against the analytic ground truth,
    /// supersampling 1, 2, 4, 8 (ignores --supersample).
    #[value(name = "g4-2")]
    G42,
    /// Render determinism, GPU and CPU (needs --scene / --scenario).
    #[value(name = "p4-5")]
    Determinism,
}

/// `etendue project …`.
#[derive(Subcommand)]
enum StationCommand {
    /// Turn calib-light's station document (`calib-light station-design --export`) into what
    /// etendue renders with: `lights.json` (scene lights in the station frame, a soft-edged
    /// table as an annulus with an edge taper), `photometric_<rig>.json` per rig (the design's
    /// sensor, wavelength, lens transmission and the exposure of each frame kind),
    /// `levels.json` (its predicted electrons per pose, in etendue's target frame) and
    /// `import_report.json` (where each sensor number comes from).
    Import {
        /// The station document.
        document: PathBuf,
        /// Output directory.
        #[arg(short, long)]
        output: PathBuf,
        /// A rig's measured readout, `<rig>=<file>` (repeatable): `bits`, `gain_dn_per_electron`,
        /// `read_noise_e`, `black_level_dn` (`etendue real noise`'s matched values) replace the
        /// design's, the exposures scaled so its levels stay.
        #[arg(long = "sensor", value_parser = etendue_cli::station_import::measured::parse_override)]
        sensors: Vec<(String, PathBuf)>,
    },
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// Check a project folder: its manifest, every cell (scene and scenario), every library
    /// item, its defaults and its robots.
    Check {
        /// The project folder (holding `etendue-project.json`).
        dir: PathBuf,
        /// A user bank: also note the copies whose source in it has changed.
        #[arg(long)]
        bank: Option<PathBuf>,
    },
}

/// How `render` lights an enclosure (`etendue_synth::job::EnclosureLight`).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum EnclosureLightArg {
    /// Bake the walls' radiance per pose, then render the walls as its emitters.
    FinalGather,
    /// Path-trace every diffuse bounce (the reference).
    PathTraced,
}

impl From<EnclosureLightArg> for render::EnclosureLight {
    fn from(arg: EnclosureLightArg) -> Self {
        match arg {
            EnclosureLightArg::FinalGather => Self::FinalGather,
            EnclosureLightArg::PathTraced => Self::PathTraced,
        }
    }
}

/// Render backends (Blender is the only one).
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum Backend {
    /// Blender / Cycles.
    Blender,
}

/// Load and validate the scene and every robot model it references.
fn load_scene(path: &Path) -> Result<(SceneSpec, Vec<RobotModel>)> {
    let l = load(path)?;
    Ok((l.scene, l.models))
}

/// The CLI's progress: log lines to stdout, never cancelled.
pub(crate) fn console() -> Control<'static> {
    Control::new(&progress::print, None)
}

/// Blender, checked against the `etendue.toml` pin nearest `from` (then the
/// working directory); warnings go to stderr.
pub(crate) fn checked_blender(
    arg: Option<&Path>,
    allow_other: bool,
    from: &Path,
) -> Result<Blender> {
    let cwd = std::env::current_dir()?;
    Blender::checked(arg, allow_other, &[from, &cwd], |w| eprintln!("{w}"))
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Validate { scene, scenario } => {
            let (spec, models) = load_scene(&scene)?;
            println!(
                "scene ok: {} robot(s), {} rig(s), {} camera(s), {} laser(s), {} light(s), {} target(s), {} part(s)",
                spec.robots.len(),
                spec.rigs.len(),
                spec.cameras.len(),
                spec.lasers.len(),
                spec.lights.len(),
                spec.targets.len(),
                spec.parts.len()
            );
            if let Some(path) = scenario {
                let scenario: ScenarioSpec = read_json(&path, "scenario")?;
                let trajectory = compile(&spec, &scenario, &models)
                    .map_err(|e| anyhow!("scenario {}: {e}", path.display()))?;
                let captures = trajectory
                    .samples
                    .iter()
                    .filter(|s| s.capture.is_some())
                    .count();
                println!(
                    "scenario ok: {} step(s), {:.3} s, {} sample(s) at dt = {} s, {captures} capture(s)",
                    scenario.steps.len(),
                    (trajectory.samples.len() - 1) as f64 * trajectory.dt,
                    trajectory.samples.len(),
                    trajectory.dt
                );
            }
            Ok(())
        }
        Command::Project {
            command: ProjectCommand::Check { dir, bank },
        } => {
            let s = etendue_cli::project::check(&dir, bank.as_deref())?;
            for note in &s.notes {
                println!("note: {note}");
            }
            let library: Vec<String> = s
                .library
                .iter()
                .map(|(folder, n)| format!("{n} {folder}"))
                .collect();
            println!(
                "project ok: {}: {} cell(s), library {}, {} robot(s)",
                s.name,
                s.cells,
                if library.is_empty() {
                    "empty".to_owned()
                } else {
                    library.join(", ")
                },
                s.robots
            );
            Ok(())
        }
        Command::Library { command } => library_cmd::run(command),
        Command::Bake {
            scene,
            scenario,
            output,
            pretty,
            derivatives,
        } => {
            let baked = bake_file(&load(&scene)?, &scenario, BakeOptions { derivatives })?;
            let text = if pretty {
                serde_json::to_string_pretty(&baked)?
            } else {
                serde_json::to_string(&baked)?
            };
            std::fs::write(&output, text + "\n")
                .with_context(|| format!("writing {}", output.display()))?;
            let captures = baked.capture_indices().count();
            if captures == 0 {
                eprintln!("warning: the scenario has no capture step");
            }
            println!(
                "baked {} sample(s) × {} frame(s), {captures} capture(s) → {}",
                baked.samples.len(),
                baked.frames.len(),
                output.display()
            );
            Ok(())
        }
        Command::Export {
            scene,
            scenario,
            robot,
            captures,
            trajectory,
            report,
            resolved,
        } => {
            let loaded = load(&scene)?;
            let spec: ScenarioSpec = read_json(&scenario, "scenario")?;
            let options = export::ExportOptions {
                robot,
                captures,
                trajectory,
                report,
                resolved,
            };
            for line in export::run(&loaded, &spec, &options)? {
                println!("{line}");
            }
            Ok(())
        }
        Command::Gt {
            scene,
            scenario,
            output,
            no_occlusion,
        } => {
            let loaded = load(&scene)?;
            let baked = bake_file(&loaded, &scenario, BakeOptions::default())?;
            let summary = gt::write_with(&loaded, &baked, &output, !no_occlusion)?;
            if let Some(w) = summary.warning() {
                eprintln!("warning: {w}");
            }
            println!("{summary} → {}", output.display());
            Ok(())
        }
        Command::Detect {
            dir,
            corners,
            ringgrid_centers,
        } => {
            let features =
                detect::run_with_options(&dir, corners, ringgrid_centers.into(), &console())?;
            for line in detect::summary_table(&features.summary()) {
                println!("{line}");
            }
            println!("features → {}", dir.join("features.json").display());
            // `detect::run` logs the laser-stripe table itself (the studio shows it too).
            let lasers = dir.join(detect::LASER_FEATURES);
            if lasers.is_file() {
                println!("laser stripes → {}", lasers.display());
            }
            Ok(())
        }
        Command::Calibrate {
            dir,
            noise,
            trials,
            camera,
            procedure,
            features,
            laser_features,
            cover_model,
            distortion_aware,
            output,
            run,
        } => calibrate_cmd::run_calibrate(
            &dir,
            noise.as_deref(),
            trials,
            (camera, procedure),
            (features.as_deref(), laser_features.as_deref()),
            (cover_model.into(), distortion_aware),
            (output.as_deref(), run.as_deref()),
        ),
        Command::Real { command } => real_cmd::run(command),
        Command::Station {
            command:
                StationCommand::Import {
                    document,
                    output,
                    sensors,
                },
        } => {
            let report = etendue_cli::station_import::import(
                &document,
                &output,
                &sensors.into_iter().collect(),
            )?;
            println!(
                "station `{}`: {} W emitted (the document: {} W) → {}",
                report.station,
                report.power_w,
                report.document_power_w,
                output.display()
            );
            for rig in &report.rigs {
                println!(
                    "  {}: {} (levels for f/{})",
                    rig.rig,
                    rig.photometric.display(),
                    rig.f_number
                );
                if let Some(m) = &rig.measured {
                    println!(
                        "    measured readout from {}: exposures × {:.4}",
                        m.file.display(),
                        m.exposure_factor
                    );
                }
                for (name, source) in &rig.provenance {
                    println!("    {name}: {source}");
                }
            }
            Ok(())
        }
        Command::Glare(args) => glare_cmd::run(&args),
        Command::Light(command) => light_cmd::run(&command),
        Command::Scenario { command } => scenario_cmd::run(command),
        Command::Render {
            scene,
            scenario,
            output,
            backend: Backend::Blender,
            samples,
            seed,
            cpu,
            supersample,
            exposure,
            ambient,
            laser_ambient,
            blender,
            allow_blender_version,
            cameras,
            sensor,
            photometric,
            enclosure_light,
        } => {
            // The sensor model first: a bad file should not cost a render.
            let sensor: Option<SensorModel> = match &sensor {
                Some(p) => Some(read_json(p, "sensor model")?),
                None => None,
            };
            let photometric = photometric
                .as_deref()
                .map(render::photometric::read)
                .transpose()?;
            let loaded = load(&scene)?;
            let baked = bake_file(&loaded, &scenario, BakeOptions::default())?;
            let blender = checked_blender(blender.as_deref(), allow_blender_version, &loaded.dir)?;
            render::run(
                &loaded,
                &baked,
                &blender,
                &RenderOptions {
                    output,
                    samples,
                    seed,
                    cpu,
                    supersample,
                    exposure,
                    ambient,
                    cameras,
                    sensor,
                    photometric,
                    laser_ambient,
                    enclosure_light: enclosure_light.into(),
                    reuse: None,
                },
                &console(),
            )?;
            Ok(())
        }
        Command::Measure {
            gate,
            output,
            samples,
            supersample,
            blender,
            allow_blender_version,
            scene,
            scenario,
        } => {
            let args = measure::ProbeArgs {
                output,
                samples,
                supersample,
                blender,
                allow_blender_version,
            };
            match gate {
                Gate::G41 => measure::g4_1(&args),
                Gate::G42 => corners::g4_2(&args),
                Gate::Determinism => {
                    let loaded = load(&scene)?;
                    let baked = bake_file(&loaded, &scenario, BakeOptions::default())?;
                    measure::determinism(&loaded, &baked, &args)
                }
            }
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
