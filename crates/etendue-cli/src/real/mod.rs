//! Real datasets (P20): calibration-rs's `dataset.toml` manifests of real images and robot poses.
//!
//! [`calibrate`] runs calibration-rs's dataset runner on one (detection, cached under the output
//! folder, then the manifest's workflow with its default configuration) and reports what a run
//! without truth can: residuals per feature and per view, calibration-rs's σ and quality verdict,
//! and the views the runner left out ([`RealSummary`]). The run is kept like a synthetic one
//! ([`crate::calibrate::write_real_run`]).
//!
//! [`twin`] builds a real run's twin (P20b): the same cell, robot poses and seen points,
//! simulated, calibrated by the same workflow; [`versus`] sets the real run against it.
//!
//! [`split_half_run`] checks the P18 planner on the real poses (P20c): its σ, predicted on the
//! twin, against the real calibration's σ and the scatter between calibrations of halves of the
//! real views.
//!
//! [`import`] reads a calibration calibration-rs ran elsewhere (`vcal run`'s export) as a real
//! run, so it is twinned like one etendue calibrated. [`twin_report`] twins a real run and sets
//! it against the real one in one document ([`TwinReport`]), which the CLI writes and the studio
//! shows (P20e).
//!
//! [`station`] writes a real run's rig as a library component: its cameras (and lasers) as
//! calibrated, in the rig's symmetric frame.
//!
//! [`noise`] measures a dataset's pixel noise against level from single frames (P29), optionally
//! against a photometric document's sensor model.
//!
//! A dataset is named by a manifest path or an id ([`resolve`]): the git-ignored
//! `local/datasets.toml` maps ids to manifests, so a private dataset's path never leaves the
//! machine.

mod blur;
mod config;
mod control;
mod first_pass;
mod import;
mod laser;
mod noise;
mod replay;
mod report;
mod resolve;
mod run;
mod split_half;
mod splits;
mod station;
mod twin;
mod twin_report;
mod versus;

pub use blur::{
    BLUR_REPORT, BLUR_REPORT_VERSION, BlurComparison, BlurOptions, BlurReport, CameraBlurFit,
    CameraComparison, Corrections, Estimate, Feature, FocusPlaneFit, FreePlane, GeometryCheck,
    RenderBlur, RunFeatures, Sight, SigmaBand, StatedOptics, UndeterminedCamera, blur,
    compare_replay, compare_runs, replay_features, run_features,
};
pub use config::{DETECTOR, calibration_config, detector_spec, distortion_aware, read_config};
pub use first_pass::{FirstPassCamera, FirstPassSummary};
pub use import::import;
pub use laser::{LaserResiduals, laser_residuals};
pub use noise::{
    BlackFrom, CameraNoise, Codes, EquivalentSensor, EstimatorSettings, FrameNoise, LevelBin,
    LevelVersus, ModelNoise, NOISE_REPORT_VERSION, NoiseOptions, NoiseReport, PhotonTransfer,
    SensorTemplate, SigmaAt, noise,
};
pub use replay::*;
pub use report::{RealSummary, RejectedView, ViewResiduals, report};
pub use resolve::{DatasetSource, LOCAL_DATASETS, LocalDataset, PUBLIC, local_datasets, resolve};
pub use run::{DETECTIONS, calibrate, calibrate_with};
pub use split_half::{
    GroupRow, P1, ParamRow, SplitCalibrations, SplitHalf, SplitHalfOptions, SplitRow,
    calibrate_splits, judge, learnt_model, planner_procedure, split_half, split_half_run,
};
pub use splits::{Split, splits};
pub use station::{
    AssemblySummary, Beam, PLANE_FILE_VERSION, PlaneFile, Spread, Station, StationOptions,
    StationSummary, ThinLens, assembly_summary, station, symmetric_se3_rig,
};
pub use twin::{
    DistortionAwareViews, OtherCalibrationRs, TakenView, Twin, taken_views, twin, twin_of,
};
pub use twin_report::{
    Calibration, Estimated, MapBin, ResidualMap, TWIN_REPORT, TWIN_REPORT_VERSION, TwinReport,
    ViewStat, ViewVersus, twin_report,
};
pub use versus::{
    CameraVersus, LaserVersus, MIN_BIN, ParamVersus, Versus, Whiteness, versus, whiteness,
};
