//! A real dataset's calibration: calibration-rs's dataset runner, its detections cached under the
//! output folder.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;
use vision_calibration_dataset::{DatasetSpec, DeviceSpec};
use vision_calibration_detect::{DetectionCache, FsDetectionCache};
use vision_calibration_pipeline::dataset_runner::{
    CalibrateDatasetError, CalibrationExport, DatasetRun,
};
use vision_calibration_pipeline::device_seed::DeviceSeed;

use super::control::with_upstream;
use super::{DatasetSource, report};
use crate::calibrate::Run;
use crate::detect::laser::StripeExtractor;
use crate::progress::{Cancelled, Control};

/// The detection cache's folder in the output folder: never in the dataset's, which may be
/// read-only or shared.
pub const DETECTIONS: &str = ".detections";

/// Calibrate the real dataset `source` with calibration-rs's dataset runner: the manifest's
/// topology picks the workflow, run with its default configuration. A laser topology's stripes are
/// found by etendue's stripe detector ([`StripeExtractor`], P20d). Detections and stripe pixels are
/// cached in `out`/[`DETECTIONS`], so a second run detects nothing again. Each image detected is
/// a step reported to `ctl`, which can cancel the run.
///
/// # Errors
///
/// An unreadable manifest or upstream calibration, or a failed detection, extraction, pairing or
/// solve; [`Cancelled`] once `ctl` is.
pub fn calibrate(source: &DatasetSource, out: &Path, ctl: &Control) -> Result<Run> {
    calibrate_with(source, None, None, out, ctl)
}

/// [`calibrate`] with changes to the workflow's default configuration (`config`, calibration-rs's
/// keys: [`super::calibration_config`]; its `detector` part changes the manifest's detector
/// settings, [`super::detector_spec`]) and the initial values a device spec gives
/// (`device_spec`, calibration-rs's `spec.json`, as `vcal run --device-spec` reads it: the
/// cameras' nominal lenses and tilts, the rig's layout, the hand-eye mount); `None, None` is
/// [`calibrate`].
///
/// # Errors
///
/// As [`calibrate`], a configuration calibration-rs does not read or refuses, and a device spec
/// that does not read or does not fit the dataset.
pub fn calibrate_with(
    source: &DatasetSource,
    config: Option<&Value>,
    device_spec: Option<&Path>,
    out: &Path,
    ctl: &Control,
) -> Result<Run> {
    let cache = FsDetectionCache::new(out.join(DETECTIONS));
    calibrate_cached(source, config, device_spec, out, &cache, ctl)
}

/// [`calibrate_with`] on the detections `cache` holds or makes.
///
/// # Errors
///
/// As [`calibrate_with`].
pub(super) fn calibrate_cached(
    source: &DatasetSource,
    config: Option<&Value>,
    device_spec: Option<&Path>,
    out: &Path,
    cache: &dyn DetectionCache,
    ctl: &Control,
) -> Result<Run> {
    let manifest = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let spec = super::detector_spec(&manifest, config)?;
    let config = config
        .map(|patch| super::calibration_config(spec.topology, patch))
        .transpose()?;
    let seed = device_spec.map(read_seed).transpose()?;
    let base = source.base_dir();
    let run = with_upstream(ctl, |rc| {
        let mut run = DatasetRun::new(spec.clone(), &base)
            .cache(cache)
            .laser_extractor(&StripeExtractor)
            .control(rc);
        if let Some(config) = config.clone() {
            run = run.config(config);
        }
        if let Some(seed) = &seed {
            run = run.seed(seed);
        }
        run.calibrate()
    });
    let mut run = match run {
        Err(CalibrateDatasetError::Cancelled) => return Err(Cancelled.into()),
        run => run.with_context(|| format!("calibrating {}", source.name()))?,
    };
    rebase_images(&mut run.export, &base, out, &base);
    Ok(Run {
        reports: vec![report(&spec, &base, &run)?],
        row_stats: None,
        param_stats: None,
    })
}

/// The initial values the device spec at `path` gives.
fn read_seed(path: &Path) -> Result<DeviceSeed> {
    let spec = DeviceSpec::from_path(path)
        .with_context(|| format!("reading the device spec {}", path.display()))?;
    DeviceSeed::from_spec(&spec).with_context(|| format!("the device spec {}", path.display()))
}

/// Restate the root of `export`'s image manifest, read relative to `from`, for the export kept in
/// `out`, as `vcal run -o` does (calibration-rs 1.0.0-rc.2 on): relative when the images and `out`
/// lie inside the dataset folder `base`, the images' absolute folder otherwise. The runner's root
/// is `.`, the dataset folder.
pub(super) fn rebase_images(export: &mut CalibrationExport, from: &Path, out: &Path, base: &Path) {
    if let Some(images) = export.diagnostics_mut().image_manifest.as_mut() {
        *images = images.rebased(from, out, base);
    }
}
