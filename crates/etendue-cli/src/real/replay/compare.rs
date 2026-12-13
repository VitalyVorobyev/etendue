//! The replay's calibration against its truth, the real run's calibration.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;
use vision_calibration_dataset::ProblemKind;

use super::{DatasetSource, RealRun, ReplayCalibration, calibrate_with, report, twin};
use crate::calibrate::{Run, write_configured_run};
use crate::progress::Control;

/// Calibrate the replay's dataset (`source`) as the real run was, keep the run in `run_dir`, and
/// set it against the truth. `cell_cover_m`: an estimated cover's thickness in the cell.
#[allow(clippy::too_many_arguments)]
pub(super) fn calibrate_replay(
    real: &RealRun,
    source: &DatasetSource,
    patch: Option<&Value>,
    run_dir: &Path,
    workflow: ProblemKind,
    same_target: bool,
    cell_cover_m: Option<f64>,
    ctl: &Control,
) -> Result<ReplayCalibration> {
    let device_spec = real.device_spec.as_deref();
    let replayed = calibrate_with(source, patch, device_spec, run_dir, ctl)?;
    write_configured_run(run_dir, source, None, patch, device_spec, &replayed)?;
    compare_replay(real, &replayed, workflow, same_target, cell_cover_m)
}

/// A calibration of the replay (`replayed`) against the truth, the real run's calibration.
pub(super) fn compare_replay(
    real: &RealRun,
    replayed: &Run,
    workflow: ProblemKind,
    same_target: bool,
    cell_cover_m: Option<f64>,
) -> Result<ReplayCalibration> {
    let replay = replayed
        .reports
        .first()
        .context("the replay has no report")?;
    let estimate = twin::calibrated(workflow, &real.ids, &real.sizes, &replay.export)?;
    let cover_thickness_m = cell_cover_m.and_then(|cell| {
        replay
            .export
            .pointer("/target_cover/thickness_m")
            .and_then(Value::as_f64)
            .map(|e| [e, cell])
    });
    report::compare(
        &estimate,
        &real.truth,
        same_target,
        (&replay.residuals).into(),
        cover_thickness_m,
    )
}
