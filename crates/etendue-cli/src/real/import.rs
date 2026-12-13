//! A calibration calibration-rs ran elsewhere (`vcal run`'s `calibration.json`, or a calibration-rs
//! 1.0 export from any other tool) read as a real run, as if etendue had calibrated the dataset:
//! the dataset runner's detection (cached in the run's folder, so the twin finds the views) gives
//! the views it kept and left out, and the export the rest of the report.

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::de::DeserializeOwned;
use serde_json::Value;
use vision_calibration_dataset::{DatasetSpec, ProblemKind};
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::common::CalibratedCameras;
use vision_calibration_pipeline::dataset_runner::{
    CalibrationExport, Detection, RejectedDetection, RunError, build_laserline_device_input,
    build_planar_input, build_rig_extrinsics_input, build_rig_handeye_input,
    build_rig_handeye_laserline_input, build_rig_laserline_device_input,
    build_single_cam_handeye_input, camera_image_sizes,
};

use super::control::with_upstream;
use super::report::{Calibration, report_of};
use super::{DETECTIONS, DatasetSource};
use crate::calibrate::Run;
use crate::detect::laser::StripeExtractor;
use crate::progress::{Cancelled, Control};

/// The real run of `source` whose calibration is calibration-rs's export in `export` (a JSON
/// file), as [`super::calibrate`] would make it: the dataset is detected (cached in
/// `out`/[`DETECTIONS`]) but not calibrated. The export must be of the manifest's topology and of
/// the views the runner keeps (its residuals name them), as a calibration of the same manifest with
/// calibration-rs's dataset runner is.
///
/// # Errors
///
/// An unreadable manifest or export, an export of another topology or of other views, a failed
/// detection or pairing; [`Cancelled`] once `ctl` is.
pub fn import(source: &DatasetSource, export: &Path, out: &Path, ctl: &Control) -> Result<Run> {
    let spec = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let base = source.base_dir();
    let value: Value = crate::read_json(export, "calibration-rs export")?;
    let topology = serde_json::to_value(spec.topology)?;
    ensure!(
        value.get("kind") == Some(&topology),
        "{} is a {} calibration, the manifest's topology is {topology}",
        export.display(),
        value.get("kind").unwrap_or(&Value::Null)
    );
    let image_sizes = camera_image_sizes(&spec, &base)
        .with_context(|| format!("reading the images of {}", source.name()))?;
    let cache = FsDetectionCache::new(out.join(DETECTIONS));
    let detected = with_upstream(ctl, |rc| {
        let detection = Detection::Cached(&cache);
        let extractor = &StripeExtractor;
        macro_rules! kept {
            ($variant:ident, $build:expr) => {{
                $build.map_err(upstream).map(|r| {
                    (
                        typed(&value).map(CalibrationExport::$variant),
                        r.usable_views,
                        r.total_views,
                        r.rejected,
                    )
                })
            }};
        }
        match spec.topology {
            ProblemKind::PlanarIntrinsics => kept!(
                PlanarIntrinsics,
                build_planar_input(&spec, &base, detection, rc)
            ),
            ProblemKind::SingleCamHandeye => kept!(
                SingleCamHandeye,
                build_single_cam_handeye_input(&spec, &base, detection, rc)
            ),
            ProblemKind::LaserlineDevice => kept!(
                LaserlineDevice,
                build_laserline_device_input(&spec, &base, detection, extractor, rc)
            ),
            ProblemKind::RigExtrinsics => kept!(
                RigExtrinsics,
                build_rig_extrinsics_input(&spec, &base, detection, rc)
            ),
            ProblemKind::RigHandeye => kept!(
                RigHandeye,
                build_rig_handeye_input(&spec, &base, detection, rc)
            ),
            ProblemKind::RigLaserlineDevice => kept!(
                RigLaserlineDevice,
                build_rig_laserline_device_input(&spec, &base, detection, extractor, rc)
            ),
            ProblemKind::RigHandeyeLaserline => kept!(
                RigHandeyeLaserline,
                build_rig_handeye_laserline_input(&spec, &base, detection, extractor, rc)
            ),
            other => Err(anyhow::anyhow!(
                "a {other:?} dataset, which etendue does not read"
            )),
        }
    });
    let (parsed, usable_views, total_views, rejected): (_, usize, usize, Vec<RejectedDetection>) =
        match detected {
            Err(e) if e.is::<Cancelled>() => return Err(e),
            run => run.with_context(|| format!("detecting {}", source.name()))?,
        };
    let mut export_doc = parsed.with_context(|| format!("reading {}", export.display()))?;
    // Its image root is relative to the export's folder; the run keeps it in `out`.
    let from = export.parent().unwrap_or(Path::new("."));
    super::run::rebase_images(&mut export_doc, from, out, &base);
    of_the_views(&export_doc, usable_views, spec.cameras.len()).with_context(|| {
        format!(
            "{} is not a calibration of {}",
            export.display(),
            source.name()
        )
    })?;
    let report = report_of(
        &spec,
        &base,
        &Calibration {
            export: &export_doc,
            image_sizes: &image_sizes,
            usable_views,
            total_views,
            rejected: &rejected,
            first_pass: None,
        },
    )?;
    Ok(Run {
        reports: vec![report],
        row_stats: None,
        param_stats: None,
    })
}

/// calibration-rs's detection error; its cancellation as etendue's.
fn upstream(e: RunError) -> anyhow::Error {
    match e {
        RunError::Cancelled => Cancelled.into(),
        e => e.into(),
    }
}

/// An export of type `T`.
fn typed<T: DeserializeOwned>(export: &Value) -> Result<T> {
    serde_json::from_value(export.clone()).map_err(|e| {
        let e = anyhow::Error::from(e);
        if format!("{e:#}").contains("schema_version") {
            e.context("not a calibration-rs 1.0 export (it has no `schema_version`)")
        } else {
            e
        }
    })
}

/// That `export`'s residuals are of `views` views and `cameras` cameras, every view among them: a
/// calibration of the views the runner keeps.
fn of_the_views(export: &CalibrationExport, views: usize, cameras: usize) -> Result<()> {
    let target = &export.diagnostics().per_feature_residuals.target;
    ensure!(!target.is_empty(), "it has no residuals");
    let mut seen = vec![false; views];
    for r in target {
        if r.view >= views || r.camera >= cameras {
            bail!(
                "it has a residual of view {} of camera {}; the runner keeps {views} views of \
                 {cameras} cameras",
                r.view,
                r.camera
            );
        }
        seen[r.view] = true;
    }
    if let Some(missing) = seen.iter().position(|s| !s) {
        bail!("it has no residual in view {missing} of the {views} the runner keeps");
    }
    Ok(())
}
