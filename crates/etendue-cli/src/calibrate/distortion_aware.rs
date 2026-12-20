//! The distortion-aware second pass of a ring grid's calibration (`etendue calibrate
//! --distortion-aware`, a procedure's `distortion_aware`): calibration-rs 1.5.0's
//! `detector.ringgrid.distortion_aware`, for etendue's procedures.
//!
//! Without a lens model calibration-rs's ring detector pulls each centre toward the principal
//! point under a strong lens distortion, and the calibration absorbs the pull at a small
//! reprojection error while its parameters move (P29 step 4). calibration-rs's remedy belongs to
//! its dataset run, which etendue's procedures do not go through, so this module is that run's
//! second pass around them:
//! - the procedure runs on the plain detections (`features.json`);
//! - each camera it calibrated is detected again through the lens it gave, by calibration-rs's
//!   own distortion-aware detection (`crate::detect::redetect`, its public
//!   `detection_detail_through`);
//! - the procedure runs again on those detections, with the same options; that is the result,
//!   and [`Report::first_pass`] records the first.
//!
//! As calibration-rs's run does, a camera keeps its plain detections when its first calibration
//! failed calibration-rs's quality checks (`QualityFailed`) or calibration-rs builds no lens
//! model from it (`Invalid`), and a second calibration that fails leaves the first as the result.
//! calibration-rs also checks that the lens maps the whole image one-to-one (`OutsideDomain`,
//! `Folds`); those checks are private to its run (`second_pass_lenses`), so they are not made
//! here.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, ensure};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::Observations;
use vision_calibration_pipeline::analysis::CheckStatus;
use vision_calibration_pipeline::dataset_runner::LensFallback;

use super::report::Report;
use super::upstream::params_of;
use super::{Options, calibrate, from_features};
use crate::detect::laser::LaserFeatures;
use crate::detect::{Features, Lens};
use crate::progress::{Cancelled, Control};
use crate::real::{FirstPassCamera, FirstPassSummary};

/// Detected observations' files: what the second pass detects again.
#[derive(Clone, Debug)]
pub struct DetectedSource {
    /// The dataset directory, which the features' image paths are relative to.
    pub dir: PathBuf,
    /// `etendue detect`'s `features.json`.
    pub features: Features,
    /// Its laser stripes, for a dataset with lasers.
    pub stripes: Option<LaserFeatures>,
}

impl DetectedSource {
    /// Read `features` and, when `gt` has lasers, `laser` of the dataset in `dir`.
    ///
    /// # Errors
    ///
    /// Unreadable files.
    pub fn read(gt: &GroundTruth, dir: &Path, features: &Path, laser: &Path) -> Result<Self> {
        Ok(Self {
            dir: dir.to_path_buf(),
            features: crate::read_json(features, "features")?,
            stripes: if gt.lasers.is_empty() {
                None
            } else {
                Some(crate::read_json(laser, "laser features")?)
            },
        })
    }

    /// The observations of `gt`'s dataset these files hold.
    ///
    /// # Errors
    ///
    /// Files that do not match the ground truth.
    pub fn observations(&self, gt: &GroundTruth) -> Result<Observations> {
        from_features(gt, &self.features, self.stripes.as_ref())
    }
}

/// Whether a dataset's target can take the pass: calibration-rs's ring grid.
///
/// # Errors
///
/// When it cannot, saying why.
pub(crate) fn check_target(features: &Features) -> Result<()> {
    ensure!(
        features.kind == "ringgrid",
        "the distortion-aware pass is a ring grid's (calibration-rs's \
         `detector.ringgrid.distortion_aware`); this dataset's target is {}",
        if features.kind.is_empty() {
            "a chessboard"
        } else {
            features.kind.as_str()
        }
    );
    Ok(())
}

/// The result of a distortion-aware calibration whose first pass is `first`, the procedure of
/// `options` on `source`'s plain detections: see the module's documentation.
///
/// # Errors
///
/// When the detections cannot be made again (files, settings not recorded), or cancellation.
/// A failed second calibration is not an error: the first is then the result.
pub(crate) fn second_pass(
    gt: &GroundTruth,
    first: Report,
    source: &DetectedSource,
    options: &Options,
    ctl: &Control,
) -> Result<Report> {
    check_target(&source.features)?;
    let mut cameras = Vec::with_capacity(first.estimate.cameras.len());
    let mut lenses = Vec::new();
    for (k, cam) in first.estimate.cameras.iter().enumerate() {
        let truth = (gt.cameras.iter())
            .find(|c| c.id == cam.id)
            .ok_or_else(|| anyhow!("the calibration's camera `{}` is not the dataset's", cam.id))?;
        let params = params_of(cam, &truth.params);
        let failed: Vec<_> = (first.quality.iter().flat_map(|q| &q.checks))
            .filter(|c| c.status == CheckStatus::Fail && c.camera.is_none_or(|j| j == k))
            .map(|c| c.kind)
            .collect();
        let fallback =
            (!failed.is_empty()).then_some(LensFallback::QualityFailed { checks: failed });
        if fallback.is_none() {
            lenses.push(Lens {
                camera: cam.id.clone(),
                params: params.clone(),
            });
        }
        let errors: Vec<f64> = (first.residuals.features.iter())
            .filter(|f| f.camera == cam.id)
            .map(|f| {
                (f.projected_px[0] - f.observed_px[0]).hypot(f.projected_px[1] - f.observed_px[1])
            })
            .collect();
        cameras.push(FirstPassCamera {
            camera: cam.id.clone(),
            features: errors.len(),
            rms_px: (!errors.is_empty())
                .then(|| (errors.iter().map(|e| e * e).sum::<f64>() / errors.len() as f64).sqrt()),
            through_lens: false,
            fallback,
            lens: serde_json::to_value(&params)?,
        });
    }
    let mut record = FirstPassSummary {
        cameras,
        second_pass_error: None,
    };
    if lenses.is_empty() {
        return Ok(Report {
            first_pass: Some(record),
            ..first
        });
    }
    ctl.log(format!(
        "distortion-aware pass: detecting the ring grid again through the first calibration of \
         {} camera(s)",
        lenses.len()
    ));
    let (features, refused) =
        crate::detect::redetect(&source.dir, gt, &source.features, &lenses, ctl)?;
    for (camera, message) in refused {
        if let Some(c) = record.cameras.iter_mut().find(|c| c.camera == camera) {
            c.fallback = Some(LensFallback::Invalid { message });
        }
    }
    if record.cameras.iter().all(|c| c.fallback.is_some()) {
        return Ok(Report {
            first_pass: Some(record),
            ..first
        });
    }
    let second = from_features(gt, &features, source.stripes.as_ref())
        .and_then(|obs| calibrate(gt, &obs, options));
    match second {
        Ok(second) => {
            for c in &mut record.cameras {
                c.through_lens = c.fallback.is_none();
            }
            Ok(Report {
                first_pass: Some(record),
                ..second
            })
        }
        Err(e) if e.is::<Cancelled>() => Err(e),
        Err(e) => {
            ctl.log(format!(
                "distortion-aware pass: the second calibration failed ({e:#}); the result is the \
                 first"
            ));
            record.second_pass_error = Some(format!("{e:#}"));
            Ok(Report {
                first_pass: Some(record),
                ..first
            })
        }
    }
}
