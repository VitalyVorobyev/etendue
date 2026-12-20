//! Native calibration of a dataset's observations, compared with its ground truth (P13).
//!
//! This is `tools/closed-loop/closed_loop.py` in Rust, on the same calibration-rs workflows
//! (`vision-calibration-pipeline`) with the same configuration and the same comparison rows:
//! - **single-camera hand-eye**: one camera on the robot (or `camera` picks one of a rig);
//! - **rig hand-eye**: several cameras on one rig;
//! - **rig hand-eye laserline**: a rig with lasers (seeded from nominal values when a camera is
//!   Scheimpflug, as the script does);
//! - **laserline device**: one camera carrying its laser (a triangulation head), with the
//!   hand-eye solved on the same views by the single-camera workflow;
//! - **rig laserline device**: a rig's laser planes on its truth's cameras, rig and target poses,
//!   frozen: the twin of a real laser stage of that kind (P20d2), chosen by the ground truth's
//!   topology alone.
//!
//! Eye-to-hand datasets are calibrated too (the script handles eye-in-hand only).
//!
//! The observations are [`Observations`]: the ground truth's own with controlled noise
//! (`etendue_synth::observe`), or a detector's ([`from_features`]). The rows are gated by G5.1
//! (and G5.3 with lasers) only on exact analytic observations, as the script gates them.

mod cell;
mod compare;
mod cover;
mod distortion_aware;
mod observations;
mod report;
mod rig;
mod rig_laser_device;
mod runs;
mod stats;
mod truth;
mod upstream;
mod workflows;

pub use cell::{cell, covariance};
pub(crate) use compare::{difference, with_planes, with_triangulation};
pub use cover::{CoverModel, laser_scatter_note};
pub(crate) use cover::{pattern_apexes, workflow_cover};
pub use distortion_aware::DetectedSource;
pub use observations::from_features;
pub(crate) use observations::{check_observations, robot_poses};
pub use report::{
    Estimate, EstimatedCamera, FeatureResidual, Offsets, Plane, Predicted, Report, Residuals, Row,
    StageSummary, Workflow,
};
pub(crate) use rig::{rig, rig_extrinsics, rig_laser};
pub use runs::{
    KeptRuns, RUN_CONFIG, RUN_DEVICE_SPEC, RUN_REPORT, RUN_RESULT, RUN_VERSION, Run, RunConfig,
    RunOptions, RunProcedure, StoredRun, TWIN_GT, UnreadableRun, read_detected, read_runs, run_dir,
    run_trials, run_trials_from, write_configured_run, write_imported_run, write_real_run,
    write_run, write_twin_run,
};
pub(crate) use stats::values;
pub use stats::{ParamStats, RowStats, param_stats, row_stats};
pub(crate) use truth::{Truth, distortion_of, nominal_values, tilt_of};
pub use upstream::CALIBRATION_RS;
#[cfg(test)]
pub(crate) use upstream::merge;
pub(crate) use upstream::{
    SeedValues, StageRun, camera_of, check_config, config, detector, exported, handeye_mode,
    plane_of, predicted, residuals,
};
pub(crate) use workflows::{head, intrinsics, single};

use anyhow::Result;
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, Observations};
use vision_calibration_dataset::ProblemKind;

/// Report version.
pub const REPORT_VERSION: u32 = 3;

/// G5.1's limits (noise-free analytic input), as `closed_loop.py` has them.
pub mod gate {
    pub const MEAN_REPROJ_PX: f64 = 0.05;
    pub const FOCAL_REL: f64 = 1e-4;
    pub const PRINCIPAL_PX: f64 = 0.05;
    pub const HANDEYE_ROT_DEG: f64 = 0.01;
    pub const HANDEYE_TRANS_MM: f64 = 0.05;
    /// G5.3.
    pub const PLANE_NORMAL_DEG: f64 = 0.01;
    pub const PLANE_DISTANCE_MM: f64 = 0.05;
    /// G5.3c: the largest error of a stripe point triangulated in the robot's frame.
    pub const TRIANGULATION_MM: f64 = 0.05;
}

/// What to calibrate.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Calibrate this camera of a rig alone (single-camera hand-eye).
    pub camera: Option<String>,
    /// The observations are a detector's ([`from_features`]), so no gate applies.
    pub detected: bool,
    /// The procedure to run (its id and stages); `None` for `auto`'s choice by the dataset's shape.
    pub procedure: Option<(String, etendue_scene::ProcedurePart)>,
    /// The cover the calibration models over the target; `None` for the automatic choice (the
    /// dataset's cover, stated, where its workflow has one).
    pub cover_model: Option<CoverModel>,
}

/// Calibrate `obs` of `gt`'s dataset with the procedure the dataset's shape calls for (`auto`,
/// [`crate::procedure::auto`]), or for a `rig_laserline_device` truth (a twin's) its planes on
/// the truth's frozen rig, and compare with the truth. Rows are gated by G5.1 (G5.3) on the
/// exact analytic observations only.
///
/// # Errors
///
/// When the dataset has no robot, the observations do not match the truth's captures, or a
/// calibration-rs workflow fails.
pub fn calibrate(gt: &GroundTruth, obs: &Observations, options: &Options) -> Result<Report> {
    if gt.topology == ProblemKind::RigLaserlineDevice && options.procedure.is_none() {
        // A twin of a laser stage on a frozen rig calibration: its upstream is the truth.
        check_observations(gt, obs)?;
        let gated = obs.noise == ObservationNoise::default() && !options.detected;
        let mut report =
            rig_laser_device::rig_laser_device(&Truth::new(gt), obs, gated, options.cover_model)?;
        report.procedure = "rig_laserline_device".into();
        return Ok(report);
    }
    let procedure = match &options.procedure {
        Some(p) => p.clone(),
        None => crate::procedure::auto(gt, options)?,
    };
    crate::procedure::run(gt, obs, options, &procedure.0, &procedure.1)
}
