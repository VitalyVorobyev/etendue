//! `etendue scenario …`: stop-and-shoot scenarios from tool poses, the sphere generator and the
//! pose planner.

use std::path::PathBuf;

use anyhow::{Context, Result, anyhow};
use clap::Subcommand;
use etendue_cli::{load, poses, read_json};
use etendue_kinematics::compile;
use etendue_scene::GeneratorSpec;

use crate::load_scene;

/// `etendue scenario …`.
#[derive(Subcommand)]
pub enum ScenarioCommand {
    /// A stop-and-shoot scenario from tool poses: for each pose a `ptp_pose`
    /// move, then a capture. The poses file is a JSON array of tool poses in
    /// the robot's base frame (`{"rotation": [qx, qy, qz, qw], "translation":
    /// [x, y, z]}`), or `robot_poses.json` rows (`tx … qw`, optional `capture` id).
    FromPoses {
        /// Poses file.
        poses: PathBuf,
        /// Robot id in the scene.
        #[arg(long)]
        robot: String,
        /// Output scenario file.
        #[arg(short, long)]
        output: PathBuf,
        /// Fraction of the joint velocity and acceleration limits.
        #[arg(long, default_value_t = 0.5)]
        speed_scale: f64,
        /// Baking sample period, seconds.
        #[arg(long, default_value_t = 0.01)]
        dt: f64,
        /// Check the scenario against this scene (IK reachability, limits).
        #[arg(long)]
        scene: Option<PathBuf>,
    },
    /// Calibration poses on spheres around a target: the sensor (a frame the
    /// robot's tool carries) at every radius, polar angle and azimuth of the
    /// spec, looking at the centre; kept when the robot reaches it and every
    /// camera sees the target, then ordered into a short stop-and-shoot tour.
    Sphere {
        /// Scene file.
        scene: PathBuf,
        /// Generator spec (JSON, `{"type": "sphere", …}`), or a scenario with a `generator`, to
        /// regenerate it.
        #[arg(long)]
        spec: PathBuf,
        /// Output scenario file.
        #[arg(short, long)]
        output: PathBuf,
        /// Also write every candidate and why it was kept or not.
        #[arg(long)]
        candidates: Option<PathBuf>,
        /// Baking sample period, seconds.
        #[arg(long, default_value_t = 0.01)]
        dt: f64,
        /// Leave the robot's and the parts' meshes out: no point is hidden by them.
        #[arg(long)]
        no_occlusion: bool,
    },
    /// Plan calibration poses: from the sphere generator's feasible candidates, the `budget`
    /// that minimise the predicted system σ (how far, in mm, the calibrated cell would misplace
    /// a point it knows in the robot's base frame).
    Plan {
        /// Scene file.
        scene: PathBuf,
        /// Generator spec, or a scenario with a `generator` (as for `sphere`).
        #[arg(long)]
        spec: PathBuf,
        /// How many poses to keep.
        #[arg(long)]
        budget: usize,
        /// The pixel noise σ the prediction assumes.
        #[arg(long, default_value_t = 0.5)]
        noise_px: f64,
        /// Output scenario file (the chosen poses).
        #[arg(short, long)]
        output: PathBuf,
        /// Also write the plan: the picks, the σ after each, the grid's σ, each parameter's σ.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Baking sample period, seconds.
        #[arg(long, default_value_t = 0.01)]
        dt: f64,
        /// Leave the robot's and the parts' meshes out: no point is hidden by them.
        #[arg(long)]
        no_occlusion: bool,
    },
}
pub fn run(command: ScenarioCommand) -> Result<()> {
    match command {
        ScenarioCommand::FromPoses {
            poses,
            robot,
            output,
            speed_scale,
            dt,
            scene,
        } => {
            let text = std::fs::read_to_string(&poses)
                .with_context(|| format!("reading {}", poses.display()))?;
            let spec = poses::scenario(&text, &robot, speed_scale, dt)
                .with_context(|| format!("poses {}", poses.display()))?;
            if let Some(scene) = scene {
                let (scene_spec, models) = load_scene(&scene)?;
                let trajectory = compile(&scene_spec, &spec, &models)
                    .map_err(|e| anyhow!("the poses on {}: {e}", scene.display()))?;
                println!(
                    "reachable: {:.3} s of motion",
                    (trajectory.samples.len() - 1) as f64 * trajectory.dt
                );
            }
            std::fs::write(&output, serde_json::to_string_pretty(&spec)? + "\n")
                .with_context(|| format!("writing {}", output.display()))?;
            println!("{} capture(s) → {}", spec.steps.len() / 2, output.display());
            Ok(())
        }
        ScenarioCommand::Sphere {
            scene,
            spec,
            output,
            candidates,
            dt,
            no_occlusion,
        } => {
            let loaded = load(&scene)?;
            let occluders = etendue_cli::occluders::read_if(&loaded, !no_occlusion)?;
            let (scene_spec, models) = (loaded.scene, loaded.models);
            // A generator spec, or a scenario that keeps one (to regenerate it).
            let mut json: serde_json::Value = read_json(&spec, "generator spec")?;
            if let Some(generator) = json.get_mut("generator") {
                json = generator.take();
            }
            let GeneratorSpec::Sphere(sphere) = serde_json::from_value(json)
                .with_context(|| format!("generator spec {}", spec.display()))?;
            let generated =
                etendue_synth::poses::generate(&scene_spec, &models, &sphere, dt, &occluders)
                    .with_context(|| format!("generator {}", spec.display()))?;
            let trajectory = compile(&scene_spec, &generated.scenario, &models)
                .map_err(|e| anyhow!("the generated scenario: {e}"))?;
            let kept = generated
                .candidates
                .iter()
                .filter(|c| c.capture.is_some())
                .count();
            std::fs::write(
                &output,
                serde_json::to_string_pretty(&generated.scenario)? + "\n",
            )
            .with_context(|| format!("writing {}", output.display()))?;
            if let Some(path) = candidates {
                std::fs::write(
                    &path,
                    serde_json::to_string_pretty(&generated.candidates)? + "\n",
                )
                .with_context(|| format!("writing {}", path.display()))?;
            }
            println!(
                "{kept} of {} candidate poses kept, {:.2} s of motion → {}",
                generated.candidates.len(),
                (trajectory.samples.len() - 1) as f64 * trajectory.dt,
                output.display()
            );
            Ok(())
        }
        ScenarioCommand::Plan {
            scene,
            spec,
            budget,
            noise_px,
            output,
            report,
            dt,
            no_occlusion,
        } => {
            let loaded = load(&scene)?;
            let occluders = etendue_cli::occluders::read_if(&loaded, !no_occlusion)?;
            let (scene_spec, models) = (loaded.scene, loaded.models);
            let mut json: serde_json::Value = read_json(&spec, "generator spec")?;
            if let Some(generator) = json.get_mut("generator") {
                json = generator.take();
            }
            let GeneratorSpec::Sphere(sphere) = serde_json::from_value(json)
                .with_context(|| format!("generator spec {}", spec.display()))?;
            let generated =
                etendue_synth::poses::generate(&scene_spec, &models, &sphere, dt, &occluders)
                    .with_context(|| format!("generator {}", spec.display()))?;
            let planned = etendue_synth::plan::plan(
                &scene_spec,
                &models,
                &generated,
                &sphere,
                &etendue_synth::plan::PlanSpec { budget, noise_px },
                &occluders,
            )
            .context("planning")?;
            compile(&scene_spec, &planned.scenario, &models)
                .map_err(|e| anyhow!("the planned scenario: {e}"))?;
            std::fs::write(
                &output,
                serde_json::to_string_pretty(&planned.scenario)? + "\n",
            )
            .with_context(|| format!("writing {}", output.display()))?;
            if let Some(path) = report {
                std::fs::write(&path, serde_json::to_string_pretty(&planned)? + "\n")
                    .with_context(|| format!("writing {}", path.display()))?;
            }
            println!(
                "{} of {} feasible poses: system σ {:.4} mm (the grid thinned to {}: {:.4} mm; every feasible pose: {:.4} mm) → {}",
                planned.chosen.len(),
                planned.feasible,
                planned.sigma_mm.last().copied().unwrap_or(f64::NAN),
                budget,
                planned.grid_sigma_mm,
                planned.all_sigma_mm,
                output.display()
            );
            Ok(())
        }
    }
}
