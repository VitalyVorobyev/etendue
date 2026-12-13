//! A distortion-aware run's first pass (`detector.ringgrid.distortion_aware`, calibration-rs
//! 1.2.0): calibration-rs calibrates once from the plain ring detections, detects each camera's
//! images again through the lens it calibrated, and calibrates again. [`FirstPassSummary`] is its
//! record in a real run's report, by camera id, and what the CLI prints of it.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vision_calibration_core::CameraParams;
use vision_calibration_pipeline::dataset_runner::{FirstPass, LensFallback};

/// A distortion-aware run's first calibration, and which cameras the result detected through it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FirstPassSummary {
    /// Each camera, in the manifest's order.
    pub cameras: Vec<FirstPassCamera>,
    /// Why the second calibration failed, when it did: the result is then the first calibration,
    /// from every camera's plain detections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_pass_error: Option<String>,
}

/// One camera of a [`FirstPassSummary`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FirstPassCamera {
    /// The camera, by id.
    pub camera: String,
    /// Its features in the first calibration.
    pub features: usize,
    /// Their root-mean-square reprojection error (px); `None` without residuals.
    pub rms_px: Option<f64>,
    /// Whether the result's detections of this camera went through `lens`: re-detected, and the
    /// second calibration is the result.
    pub through_lens: bool,
    /// Why the camera kept its plain detections; `None` when it was re-detected through `lens`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<LensFallback>,
    /// The camera the first calibration gave (calibration-rs's `CameraParams`): the lens its images
    /// were re-detected through.
    #[schemars(with = "CameraParams")]
    pub lens: Value,
}

impl FirstPassSummary {
    /// calibration-rs's record, its cameras named by `ids`.
    ///
    /// # Errors
    ///
    /// A lens that does not serialise.
    pub fn of(first: &FirstPass, ids: &[String]) -> Result<Self> {
        let cameras = first
            .cameras
            .iter()
            .enumerate()
            .map(|(i, c)| {
                Ok(FirstPassCamera {
                    camera: ids.get(i).cloned().unwrap_or_else(|| format!("camera{i}")),
                    features: c.features,
                    rms_px: c.rms_px,
                    through_lens: first.detection_lens(i).is_some(),
                    fallback: c.fallback.clone(),
                    lens: serde_json::to_value(&c.lens)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            cameras,
            second_pass_error: first.second_pass_error.clone(),
        })
    }

    /// The lens camera `camera`'s detections in the result went through, `None` when it used its
    /// plain detections.
    ///
    /// # Errors
    ///
    /// A lens that does not read as calibration-rs's camera.
    pub fn detection_lens(&self, camera: usize) -> Result<Option<CameraParams>> {
        match self.cameras.get(camera) {
            Some(c) if c.through_lens => Ok(Some(serde_json::from_value(c.lens.clone())?)),
            _ => Ok(None),
        }
    }

    /// What the CLI prints: a line per camera (its features and RMS, and whether it was
    /// re-detected through its lens or why not), then what the result is when it is the first
    /// calibration.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec!["distortion-aware detection, first calibration:".to_owned()];
        for c in &self.cameras {
            let rms = c
                .rms_px
                .map_or_else(|| "no residuals".to_owned(), |r| format!("rms {r:.4} px"));
            let detected = match (&c.fallback, c.through_lens) {
                (None, true) => "re-detected through its lens".to_owned(),
                (None, false) => {
                    "re-detected through its lens, not used: the second calibration failed"
                        .to_owned()
                }
                (Some(f), _) => format!("kept its plain detections: {}", reason(f)),
            };
            lines.push(format!(
                "  {}: {} features, {rms}; {detected}",
                c.camera, c.features
            ));
        }
        if let Some(error) = &self.second_pass_error {
            lines.push(format!(
                "  the second calibration failed ({error}); the result is the first calibration"
            ));
        } else if self.cameras.iter().all(|c| c.fallback.is_some()) {
            lines.push(
                "  no camera was re-detected through its lens; the result is the first calibration"
                    .to_owned(),
            );
        }
        lines
    }
}

/// Why a camera kept its plain detections, in a few words.
fn reason(fallback: &LensFallback) -> String {
    match fallback {
        LensFallback::QualityFailed { checks } => {
            let names: Vec<String> = checks
                .iter()
                .map(|c| {
                    serde_json::to_value(c)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_else(|| format!("{c:?}"))
                })
                .collect();
            format!("its first calibration failed {}", names.join(", "))
        }
        LensFallback::OutsideDomain { pixel } => format!(
            "its lens model cannot map pixel ({:.0}, {:.0})",
            pixel[0], pixel[1]
        ),
        LensFallback::Folds { pixel } => format!(
            "its lens model folds near pixel ({:.0}, {:.0})",
            pixel[0], pixel[1]
        ),
        LensFallback::Invalid { message } => format!("no lens model: {message}"),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn first(second_pass_error: Option<&str>) -> FirstPass {
        let lens = json!({
            "projection": {"type": "pinhole"},
            "distortion": {"type": "none"},
            "sensor": {"type": "identity"},
            "intrinsics": {"fx": 900.0, "fy": 900.0, "cx": 640.0, "cy": 480.0},
        });
        let mut value = json!({"cameras": [
            {"features": 120, "rms_px": 0.012, "lens": lens},
            {"features": 80, "rms_px": null, "lens": lens,
             "fallback": {"reason": "quality_failed", "checks": ["feature_coverage"]}},
        ]});
        if let Some(e) = second_pass_error {
            value["second_pass_error"] = e.into();
        }
        serde_json::from_value(value).unwrap()
    }

    /// Which camera went through its lens, which fell back and why, and a failed second pass, by
    /// camera id; the lens reads back as calibration-rs's camera.
    #[test]
    fn the_first_pass_names_each_camera_and_the_result() {
        let ids = ["left".to_owned(), "right".to_owned()];
        let s = FirstPassSummary::of(&first(None), &ids).unwrap();
        assert!(s.cameras[0].through_lens && !s.cameras[1].through_lens);
        let lines = s.lines();
        assert_eq!(lines.len(), 3, "{lines:?}");
        assert!(
            lines[1].contains("left: 120 features, rms 0.0120 px; re-detected through its lens")
        );
        assert!(lines[2].contains("right: 80 features, no residuals; kept its plain detections"));
        assert!(lines[2].contains("feature_coverage"), "{}", lines[2]);
        let lens = s.detection_lens(0).unwrap().unwrap();
        assert_eq!(lens.intrinsics.fx, 900.0);
        assert!(s.detection_lens(1).unwrap().is_none());
        let back: FirstPassSummary =
            serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back, s);

        let failed = FirstPassSummary::of(&first(Some("too few views")), &ids).unwrap();
        assert!(!failed.cameras[0].through_lens);
        let lines = failed.lines();
        assert!(
            lines[1]
                .contains("re-detected through its lens, not used: the second calibration failed")
        );
        assert!(lines[3].contains("failed (too few views); the result is the first calibration"));
        assert!(failed.detection_lens(0).unwrap().is_none());
    }
}
