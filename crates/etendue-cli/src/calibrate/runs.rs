//! Trials of a dataset and the runs kept from them (ADR 0009 `runs/<name>/`).

use anyhow::{Context, Result, ensure};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, Observations};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::distortion_aware::{DetectedSource, check_target, second_pass};
use super::observations::from_features;
use super::report::Report;
use super::stats::{ParamStats, RowStats, param_stats, row_stats};
use super::{CoverModel, Options, calibrate};

/// How [`run_dir`] calibrates a dataset directory.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct RunOptions {
    /// Noise on the analytic observations (`seed` is the first trial's).
    pub noise: ObservationNoise,
    /// Trials, with seeds `seed, seed + 1, …` (at least one).
    pub trials: u32,
    /// Calibrate this camera of a rig alone.
    pub camera: Option<String>,
    /// Calibrate `etendue detect`'s observations (`features.json`, `laser_features.json`)
    /// instead of the ground truth's.
    pub detected: bool,
    /// The procedure to run, by value (so a kept run says exactly what ran); `None` for `auto`.
    pub procedure: Option<RunProcedure>,
    /// The cover the calibration models over the target; `None` for the automatic choice (the
    /// dataset's cover, stated, where its workflow has one).
    pub cover_model: Option<CoverModel>,
    /// A ring grid's distortion-aware second pass (calibration-rs's
    /// `detector.ringgrid.distortion_aware`): detect each calibrated camera's images again
    /// through the lens the procedure gave, and run the procedure again on those detections.
    /// Detected observations only. A procedure's own `distortion_aware` asks for it too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub distortion_aware: bool,
}

/// A procedure as a run keeps it: its id and its stages.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunProcedure {
    pub id: String,
    pub procedure: etendue_scene::ProcedurePart,
}

/// What [`run_dir`] found: every trial's report and, with several, each row's spread.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Run {
    pub reports: Vec<Report>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_stats: Option<Vec<RowStats>>,
    /// With several trials, each estimated parameter's spread ([`param_stats`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param_stats: Option<Vec<ParamStats>>,
}

/// Calibrate the dataset in `dir` (`gt.json`, and `etendue detect`'s files when `detected`),
/// reporting each trial through `ctl`. [`write_run`] keeps the run.
///
/// # Errors
///
/// Unreadable files, bad noise, a failed workflow, or cancellation (`progress::Cancelled`).
pub fn run_dir(
    dir: &std::path::Path,
    options: &RunOptions,
    ctl: &crate::progress::Control,
) -> Result<Run> {
    let gt: GroundTruth = crate::read_json(&dir.join("gt.json"), "ground truth")?;
    let source = if options.detected {
        Some(DetectedSource::read(
            &gt,
            dir,
            &dir.join("features.json"),
            &dir.join(crate::detect::LASER_FEATURES),
        )?)
    } else {
        None
    };
    let detected = source.as_ref().map(|s| s.observations(&gt)).transpose()?;
    run_trials_from(&gt, detected, source.as_ref(), options, ctl)
}

/// `etendue detect`'s observations of `gt`'s dataset: `features`, and `laser` when the dataset
/// has lasers.
///
/// # Errors
///
/// Unreadable files, or files that do not match the ground truth.
pub fn read_detected(
    gt: &GroundTruth,
    features: &std::path::Path,
    laser: &std::path::Path,
) -> Result<Observations> {
    let found: crate::detect::Features = crate::read_json(features, "features")?;
    let stripes: Option<crate::detect::laser::LaserFeatures> = if gt.lasers.is_empty() {
        None
    } else {
        Some(crate::read_json(laser, "laser features")?)
    };
    from_features(gt, &found, stripes.as_ref())
}

/// Calibrate `gt`'s dataset `options.trials` times: on `detected` observations (once), or on
/// the truth's own with `options.noise`, seeded `seed, seed + 1, …`. Each trial is reported
/// through `ctl`.
///
/// # Errors
///
/// Bad noise, noise or trials on detected observations, a failed workflow, or cancellation
/// (`progress::Cancelled`).
pub fn run_trials(
    gt: &GroundTruth,
    detected: Option<Observations>,
    options: &RunOptions,
    ctl: &crate::progress::Control,
) -> Result<Run> {
    run_trials_from(gt, detected, None, options, ctl)
}

/// [`run_trials`], with the files the `detected` observations were read from (`source`): what a
/// distortion-aware run ([`RunOptions::distortion_aware`], or its procedure's) detects again.
///
/// # Errors
///
/// As [`run_trials`]; and a distortion-aware run of analytic observations (asked for by the
/// options), without `source`, of a target that is not a ring grid, or whose detections cannot
/// be made again.
pub fn run_trials_from(
    gt: &GroundTruth,
    detected: Option<Observations>,
    source: Option<&DetectedSource>,
    options: &RunOptions,
    ctl: &crate::progress::Control,
) -> Result<Run> {
    use crate::progress::Stage;
    let problems = options.noise.problems();
    ensure!(
        problems.is_empty(),
        "observation noise: {}",
        problems.join("; ")
    );
    ensure!(
        options.detected == detected.is_some(),
        "the run's options and its observations disagree on whether they are detected"
    );
    let trials = options.trials.max(1);
    ensure!(
        detected.is_none() || (options.noise == ObservationNoise::default() && trials == 1),
        "noise and trials apply to the analytic observations, not to detected ones"
    );
    let calibrate_options = Options {
        camera: options.camera.clone(),
        detected: options.detected,
        procedure: options
            .procedure
            .as_ref()
            .map(|p| (p.id.clone(), p.procedure.clone())),
        cover_model: options.cover_model,
    };
    if let Some(note) = super::laser_scatter_note(gt, options.cover_model) {
        ctl.log(note);
    }
    let aware = distortion_aware(detected.is_some(), source, options, ctl)?;
    let mut reports = Vec::with_capacity(trials as usize);
    for k in 0..trials {
        ctl.check()?;
        ctl.step(Stage::Calibrate, k as usize, trials as usize);
        let obs = match &detected {
            Some(obs) => obs.clone(),
            None => etendue_synth::observe::observe(
                gt,
                &ObservationNoise {
                    seed: options.noise.seed.wrapping_add(u64::from(k)),
                    ..options.noise
                },
            ),
        };
        let mut report = calibrate(gt, &obs, &calibrate_options)?;
        if let Some(source) = aware {
            report = second_pass(gt, report, source, &calibrate_options, ctl)?;
        }
        if k > 0 {
            // Every point's residual is kept for the first trial only.
            report.residuals.features.clear();
        }
        ctl.log(format!(
            "trial {}: {}, mean reprojection {:.4} px, {}",
            k + 1,
            report.workflow,
            report.residuals.mean_px,
            if !report.gated {
                "closed-loop check not applied"
            } else if report.pass {
                "closed-loop check: PASS"
            } else {
                "closed-loop check: FAIL"
            }
        ));
        reports.push(report);
    }
    ctl.step(Stage::Calibrate, trials as usize, trials as usize);
    Ok(Run {
        row_stats: (reports.len() > 1).then(|| row_stats(&reports)),
        param_stats: (reports.len() > 1).then(|| param_stats(gt, &reports)),
        reports,
    })
}

/// The files a distortion-aware run detects again, when the run is one: asked for by
/// `options` or its procedure, of `detected` observations read from `source`. A procedure's
/// pass does not apply to analytic observations (logged); the options' is refused there.
fn distortion_aware<'a>(
    detected: bool,
    source: Option<&'a DetectedSource>,
    options: &RunOptions,
    ctl: &crate::progress::Control,
) -> Result<Option<&'a DetectedSource>> {
    let by_procedure = (options.procedure.as_ref()).is_some_and(|p| p.procedure.distortion_aware);
    if !options.distortion_aware && !by_procedure {
        return Ok(None);
    }
    if !detected {
        ensure!(
            !options.distortion_aware,
            "the distortion-aware pass detects the images again: it needs detected observations \
             (`etendue detect`'s features.json), not the ground truth's"
        );
        ctl.log("the procedure's distortion-aware pass does not apply to analytic observations");
        return Ok(None);
    }
    let source = source.ok_or_else(|| {
        anyhow::anyhow!(
            "the distortion-aware pass detects the images again: it needs the dataset's images \
             and features.json"
        )
    })?;
    check_target(&source.features)?;
    Ok(Some(source))
}

/// A kept run's version: the newest this etendue reads. A run is written with the oldest version
/// that reads it: 1 for a synthetic dataset's, 2 for a real one's ([`RunConfig::real`], P20a), 3
/// for a real run's twin ([`RunConfig::twin`], P20b), 4 for a real one calibrated with changes to
/// calibration-rs's default configuration ([`RunConfig::config`], P24d), so an older etendue lists
/// a run it cannot read as unreadable and still reads the others.
pub const RUN_VERSION: u32 = 4;

/// A kept run's files ([ADR 0009](https://github.com/VitalyVorobyev/etendue/blob/main/docs/adrs/0009-project-folder.md),
/// `runs/<name>/`): what was calibrated and how; the report ([`Run`]); calibration-rs's own
/// export of the first trial.
pub const RUN_CONFIG: &str = "config.json";

pub const RUN_REPORT: &str = "report.json";

pub const RUN_RESULT: &str = "result.json";
/// A run's copy of the device spec it was calibrated from (its extension the spec's).
pub const RUN_DEVICE_SPEC: &str = "device_spec";

/// What a kept run calibrated, and how.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RunConfig {
    pub version: u32,
    /// The dataset directory, as given (a real dataset's, or its twin's: the manifest's folder).
    pub dataset: String,
    /// How a synthetic dataset was calibrated (the defaults for a real one).
    pub options: RunOptions,
    /// The real dataset calibrated (P20a), or twinned: its manifest, and the id that named it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub real: Option<crate::real::DatasetSource>,
    /// For a real run's twin (P20b): the real run's folder, as given. The twin's ground truth is
    /// `gt.json` in its own run folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twin: Option<String>,
    /// For a real run read from calibration-rs's export instead of calibrated
    /// ([`crate::real::import`], P20e): the export's path, as given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<String>,
    /// For a real run calibrated with changes to calibration-rs's default configuration of its
    /// workflow (`etendue real calibrate --config`, P24d): the changes, calibration-rs's keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<Value>,
    /// For a real run calibrated from a device spec's initial values (`etendue real calibrate
    /// --device-spec`, P24d): the spec's copy in the run folder, its name there
    /// ([`RUN_DEVICE_SPEC`]); [`RunConfig::device_spec_path`] finds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_spec: Option<String>,
}

impl RunConfig {
    /// The device spec of the run kept in `run` (its folder), wherever it is read from.
    #[must_use]
    pub fn device_spec_path(&self, run: &std::path::Path) -> Option<std::path::PathBuf> {
        self.device_spec.as_ref().map(|name| run.join(name))
    }
}

/// Keep `run` of `dataset` in `folder` (created): [`RUN_CONFIG`], [`RUN_REPORT`] and
/// [`RUN_RESULT`].
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_run(
    folder: &std::path::Path,
    dataset: &std::path::Path,
    options: &RunOptions,
    run: &Run,
) -> Result<()> {
    let config = RunConfig {
        version: 1,
        dataset: dataset.to_string_lossy().into_owned(),
        options: options.clone(),
        real: None,
        twin: None,
        export: None,
        config: None,
        device_spec: None,
    };
    keep(folder, &config, run)
}

/// Keep `run`, a calibration of the real dataset `source` ([`crate::real`]), in `folder`
/// (created): the files of [`write_run`].
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_real_run(
    folder: &std::path::Path,
    source: &crate::real::DatasetSource,
    run: &Run,
) -> Result<()> {
    write_imported_run(folder, source, None, run)
}

/// Keep `run`, the real dataset `source`'s calibration read from calibration-rs's export in
/// `export` ([`crate::real::import`]; `None`: etendue calibrated it), in `folder` (created): the
/// files of [`write_run`], the export's path in the config.
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_imported_run(
    folder: &std::path::Path,
    source: &crate::real::DatasetSource,
    export: Option<&std::path::Path>,
    run: &Run,
) -> Result<()> {
    write_configured_run(folder, source, export, None, None, run)
}

/// [`write_imported_run`] of a run calibrated with `config`, the changes to calibration-rs's
/// default configuration, and from `device_spec` ([`crate::real::calibrate_with`]), both kept in
/// the config ([`RUN_VERSION`] 4 when there is either).
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_configured_run(
    folder: &std::path::Path,
    source: &crate::real::DatasetSource,
    export: Option<&std::path::Path>,
    config: Option<&Value>,
    device_spec: Option<&std::path::Path>,
    run: &Run,
) -> Result<()> {
    let device_spec = device_spec
        .map(|spec| keep_device_spec(folder, spec))
        .transpose()?;
    let config = RunConfig {
        version: if config.is_some() || device_spec.is_some() {
            4
        } else {
            2
        },
        dataset: source.base_dir().to_string_lossy().into_owned(),
        options: RunOptions::default(),
        real: Some(source.clone()),
        twin: None,
        export: export.map(|e| e.to_string_lossy().into_owned()),
        config: config.cloned(),
        device_spec,
    };
    keep(folder, &config, run)
}

/// Copy the device spec at `spec` into the run folder `folder` (created), as [`RUN_DEVICE_SPEC`]
/// with its extension, unless it is that copy; its name there.
fn keep_device_spec(folder: &std::path::Path, spec: &std::path::Path) -> Result<String> {
    let name = format!(
        "{RUN_DEVICE_SPEC}.{}",
        spec.extension().and_then(|e| e.to_str()).unwrap_or("json")
    );
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let copy = folder.join(&name);
    let same = match (spec.canonicalize(), copy.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same {
        std::fs::copy(spec, &copy)
            .with_context(|| format!("copying the device spec {} into the run", spec.display()))?;
    }
    Ok(name)
}

/// Keep `run`, the trials of the twin of the real run in `real_run` ([`crate::real::twin`]), in
/// `folder` (created): the files of [`write_run`], with the twin's ground truth as `gt.json`.
///
/// # Errors
///
/// When a file cannot be written.
pub fn write_twin_run(
    folder: &std::path::Path,
    real_run: &std::path::Path,
    twin: &crate::real::Twin,
    options: &RunOptions,
    run: &Run,
) -> Result<()> {
    let config = RunConfig {
        version: 3,
        dataset: twin.source.base_dir().to_string_lossy().into_owned(),
        options: options.clone(),
        real: Some(twin.source.clone()),
        twin: Some(real_run.to_string_lossy().into_owned()),
        export: None,
        config: None,
        device_spec: None,
    };
    keep(folder, &config, run)?;
    let path = folder.join(TWIN_GT);
    std::fs::write(&path, serde_json::to_string_pretty(&twin.gt)? + "\n")
        .with_context(|| format!("writing {}", path.display()))
}

/// A twin's ground truth, in its run's folder ([`write_twin_run`]).
pub const TWIN_GT: &str = "gt.json";

fn keep(folder: &std::path::Path, config: &RunConfig, run: &Run) -> Result<()> {
    std::fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
    let result = run
        .reports
        .first()
        .map_or(Value::Null, |r| r.export.clone());
    for (name, text) in [
        (RUN_CONFIG, serde_json::to_string_pretty(config)?),
        (RUN_REPORT, serde_json::to_string_pretty(run)?),
        (RUN_RESULT, serde_json::to_string_pretty(&result)?),
    ] {
        let path = folder.join(name);
        std::fs::write(&path, text + "\n")
            .with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

/// A kept run, read back.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
pub struct StoredRun {
    /// Its folder's name.
    pub name: String,
    pub config: RunConfig,
    pub run: Run,
}

/// The runs kept under a folder, and the folders that hold a run this etendue cannot read.
#[derive(Clone, Debug, Default, Serialize, schemars::JsonSchema)]
pub struct KeptRuns {
    /// By name.
    pub runs: Vec<StoredRun>,
    /// By name: each folder with a run config that did not read, and why.
    pub unreadable: Vec<UnreadableRun>,
}

/// A kept run that does not read: a newer etendue's, or damaged.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub struct UnreadableRun {
    /// Its folder's name.
    pub name: String,
    pub reason: String,
}

/// The run kept in `path`, checked: its config's version and its reports' are ones this etendue
/// reads.
fn read_run(path: &std::path::Path, name: String) -> Result<StoredRun> {
    #[derive(Deserialize)]
    struct Versioned {
        version: u32,
    }
    let newer = |what: &str, v: u32, reads: u32| {
        anyhow::anyhow!(
            "written by a newer etendue ({what} version {v}; this one reads up to {reads})"
        )
    };
    let v: Versioned = crate::read_json(&path.join(RUN_CONFIG), "run config")?;
    if v.version > RUN_VERSION {
        return Err(newer("run", v.version, RUN_VERSION));
    }
    #[derive(Deserialize)]
    struct Reports {
        reports: Vec<Versioned>,
    }
    let r: Reports = crate::read_json(&path.join(RUN_REPORT), "run report")?;
    if let Some(v) = r.reports.iter().map(|r| r.version).max()
        && v > super::REPORT_VERSION
    {
        return Err(newer("report", v, super::REPORT_VERSION));
    }
    Ok(StoredRun {
        name,
        config: crate::read_json(&path.join(RUN_CONFIG), "run config")?,
        run: crate::read_json(&path.join(RUN_REPORT), "run report")?,
    })
}

/// The runs kept under `folder` (one subfolder each, holding a [`RUN_CONFIG`]), by name. A run
/// that does not read is listed as [`UnreadableRun`] with the reason, never dropped silently; a
/// subfolder without a run config is not a run. A missing `folder` has none.
///
/// # Errors
///
/// When `folder` exists but cannot be listed.
pub fn read_runs(folder: &std::path::Path) -> Result<KeptRuns> {
    let mut kept = KeptRuns::default();
    if !folder.is_dir() {
        return Ok(kept);
    }
    for entry in
        std::fs::read_dir(folder).with_context(|| format!("listing {}", folder.display()))?
    {
        let path = entry?.path();
        if !path.join(RUN_CONFIG).is_file() {
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match read_run(&path, name.clone()) {
            Ok(run) => kept.runs.push(run),
            Err(e) => kept.unreadable.push(UnreadableRun {
                name,
                reason: format!("{e:#}"),
            }),
        }
    }
    kept.runs.sort_by(|a, b| a.name.cmp(&b.name));
    kept.unreadable.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run keeps its device spec's copy and names it relative to its folder, so it reads from
    /// any working directory, and a run re-kept in its own folder keeps the copy.
    #[test]
    fn a_device_spec_is_kept_in_the_run() {
        let root = std::env::temp_dir().join(format!("etendue-runs-{}", std::process::id()));
        let (specs, folder) = (root.join("specs"), root.join("run"));
        std::fs::create_dir_all(&specs).unwrap();
        let spec = specs.join("spec.json");
        std::fs::write(&spec, "{\"cameras\": []}").unwrap();
        let source = crate::real::DatasetSource {
            id: None,
            manifest: root.join("dataset.toml").to_string_lossy().into_owned(),
        };
        let run = Run {
            reports: Vec::new(),
            row_stats: None,
            param_stats: None,
        };
        write_configured_run(&folder, &source, None, None, Some(&spec), &run).unwrap();
        let config: RunConfig = crate::read_json(&folder.join(RUN_CONFIG), "run").unwrap();
        assert_eq!(config.device_spec.as_deref(), Some("device_spec.json"));
        std::fs::remove_dir_all(&specs).unwrap();
        let kept = config.device_spec_path(&folder).unwrap();
        assert_eq!(kept, folder.join("device_spec.json"));
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "{\"cameras\": []}");
        // Kept again from its own copy (a replay's run, `real calibrate` into the same folder).
        write_configured_run(&folder, &source, None, None, Some(&kept), &run).unwrap();
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "{\"cameras\": []}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
