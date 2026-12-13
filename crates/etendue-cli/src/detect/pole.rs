//! PuzzlePoles: calib-targets' PuzzlePole detector, the PuzzleBoard decode
//! with the pole's circumference as the code's period; corners are matched to
//! the pole by their pole id (`cyclic · (axial_squares + 1) + axial`).
//!
//! calibration-rs has no PuzzlePole detector, so this one is calib-targets'
//! own, end to end (its corner pass with the Radon preset), at the version
//! calibration-rs's detectors resolve to.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::core::{DetectorConfig, GrayImageView};
use calib_targets::printable::PuzzlePoleTargetSpec;
use calib_targets::puzzleboard::{PuzzlePoleDetectError, PuzzlePoleDetector, PuzzlePoleParams};
use etendue_synth::gt::BoardPoint;

use super::{Detection, ViewStatus, by_id, labelled};

/// A PuzzlePole and its detector.
pub(super) struct PuzzlePole {
    detector: PuzzlePoleDetector,
    by_id: HashMap<u32, usize>,
}

impl PuzzlePole {
    /// The detector for `spec`, matching to `points` (the pole's, with ids).
    ///
    /// # Errors
    ///
    /// If calib-targets rejects the pole, or a point has no id.
    pub(super) fn new(spec: &PuzzlePoleTargetSpec, points: &[BoardPoint]) -> Result<Self> {
        let pole = spec
            .to_pole_spec()
            .map_err(|e| anyhow!("PuzzlePole: {e}"))?;
        let mut params = PuzzlePoleParams::for_pole(pole);
        // chess-corners' Radon detector finds the corners (calib-targets' own corner pass with
        // the Radon preset): on etendue's renders its corners are 2–3 times nearer the truth
        // than the default ChESS pass's, which also places a PuzzlePole's grazing corners
        // more than a pixel off (`one_detection_path.md`).
        params.chess = DetectorConfig::radon();
        let detector = PuzzlePoleDetector::new(params).map_err(|e| anyhow!("PuzzlePole: {e}"))?;
        Ok(Self {
            detector,
            by_id: by_id(points)?,
        })
    }

    /// Detect and label the pole in one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Detection {
        match self.detector.detect(image) {
            Ok(found) => labelled(
                &self.by_id,
                found.corners.iter().map(|c| {
                    (
                        Some(c.id),
                        [f64::from(c.position.x), f64::from(c.position.y)],
                    )
                }),
            ),
            Err(e) => {
                let status = match e {
                    PuzzlePoleDetectError::ChessboardNotDetected => ViewStatus::NoBoard,
                    PuzzlePoleDetectError::NotEnoughEdges { .. }
                    | PuzzlePoleDetectError::FragmentTooSmall { .. }
                    | PuzzlePoleDetectError::NotEnoughLogicalBits { .. } => ViewStatus::Partial,
                    PuzzlePoleDetectError::InconsistentPosition { .. } => ViewStatus::Ambiguous,
                    _ => ViewStatus::Undecoded,
                };
                Detection::failed(status, e.to_string())
            }
        }
    }
}
