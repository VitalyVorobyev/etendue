//! A ring grid detected again through calibrated lenses: the second detection of a
//! distortion-aware calibration (`etendue calibrate --distortion-aware`, calibration-rs's
//! `detector.ringgrid.distortion_aware`).
//!
//! Each image of a camera is detected by calibration-rs's own distortion-aware detection
//! (`detection_detail_through`, [`Detector::detect_through`]) through the camera a first
//! calibration gave, with the detector settings `etendue detect` recorded in `features.json`.
//! Nothing of the detector's correction is etendue's: its markers are labelled and checked
//! against the truth as `etendue detect` labels and checks them.

use std::path::Path;

use anyhow::{Result, anyhow, ensure};
use etendue_synth::dataset::GroundTruth;
use vision_calibration_core::CameraParams;

use super::{Detector, FeatureCapture, Features, RingCentres, checked, dataset_target};
use crate::progress::{Control, Stage};

/// The camera a first calibration gave one camera of the dataset, in the dataset's pixel
/// convention: the lens its images are detected through.
#[derive(Clone, Debug)]
pub struct Lens {
    /// The camera, by `gt.json` id.
    pub camera: String,
    /// calibration-rs's camera.
    pub params: CameraParams,
}

/// `plain`, the features `etendue detect` found in the dataset in `dir`, with every view of a
/// camera in `lenses` detected again through its lens, with the settings `plain` records. The
/// other views keep their plain detections, and so does every view of a camera from whose lens
/// calibration-rs builds no lens model: those cameras are returned with the reason.
///
/// # Errors
///
/// When `plain` records no detector settings (a `features.json` written before they were
/// recorded, or a target calibration-rs does not detect), the dataset's target or settings are
/// not `plain`'s, a file does not read, or the run is cancelled.
pub fn redetect(
    dir: &Path,
    gt: &GroundTruth,
    plain: &Features,
    lenses: &[Lens],
    ctl: &Control,
) -> Result<(Features, Vec<(String, String)>)> {
    let settings = plain.detector_settings.as_ref().ok_or_else(|| {
        anyhow!(
            "features.json records no detector settings (written before they were recorded, or \
             not by calibration-rs's detector): run `etendue detect` again"
        )
    })?;
    let ring_centres = match settings["ringgrid"]["center_method"].as_str() {
        Some("photometric") => RingCentres::Photometric,
        _ => RingCentres::Ellipse,
    };
    let detector = Detector::with_options(&dataset_target(dir, gt)?, None, ring_centres)?;
    ensure!(
        detector.settings().as_ref() == Some(settings),
        "features.json was detected with settings {settings} that the distortion-aware pass \
         does not rebuild"
    );
    ensure!(
        detector.points() == gt.target.points.as_slice()
            && plain.captures.len() == gt.captures.len(),
        "features.json is not of this dataset: run `etendue detect` again"
    );
    // The lenses in the detectors' convention (pixel `i` at `i`).
    let offset = gt.pixel_centre.offset();
    let lens_of = |camera: &str| {
        lenses.iter().find(|l| l.camera == camera).map(|l| {
            let mut p = l.params.clone();
            p.intrinsics.cx -= offset;
            p.intrinsics.cy -= offset;
            p
        })
    };
    let total = (gt.captures.iter().flat_map(|c| &c.views))
        .filter(|v| lens_of(&v.camera).is_some())
        .count();
    let mut done = 0;
    let mut refused: Vec<(String, String)> = Vec::new();
    let mut captures = Vec::with_capacity(plain.captures.len());
    for (capture, found) in gt.captures.iter().zip(&plain.captures) {
        ensure!(
            capture.id == found.id && capture.views.len() == found.views.len(),
            "features.json's capture `{}` is not gt.json's `{}`: run `etendue detect` again",
            found.id,
            capture.id
        );
        let mut views = Vec::with_capacity(found.views.len());
        for (view, before) in capture.views.iter().zip(&found.views) {
            let lens = lens_of(&view.camera);
            let path = dir.join(&view.image);
            let refused_camera = refused.iter().any(|(c, _)| *c == view.camera);
            let (Some(lens), false, true) = (lens, refused_camera, path.is_file()) else {
                views.push(before.clone());
                continue;
            };
            ctl.check()?;
            ctl.step(Stage::Detect, done, total);
            done += 1;
            match detector.detect_through(&path, &lens) {
                Ok(through) => views.push(checked(view, through, offset, gt.target.points.len())),
                Err(e) => {
                    refused.push((view.camera.clone(), format!("{e:#}")));
                    views.push(before.clone());
                }
            }
        }
        captures.push(FeatureCapture {
            id: found.id.clone(),
            views,
        });
    }
    ctl.step(Stage::Detect, total, total);
    // A camera refused part-way keeps every plain detection (a lens model is the same for
    // every image, so it is refused at its first).
    for capture in captures.iter_mut().zip(&plain.captures) {
        for (view, before) in capture.0.views.iter_mut().zip(&capture.1.views) {
            if refused.iter().any(|(c, _)| *c == view.camera) {
                *view = before.clone();
            }
        }
    }
    let features = Features {
        detector: format!(
            "{}; detected again through each camera's first calibration (calibration-rs's \
             distortion-aware pass)",
            plain.detector
        ),
        captures,
        ..plain.clone()
    };
    Ok((features, refused))
}
