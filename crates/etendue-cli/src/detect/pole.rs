//! PuzzlePoles: calib-targets' PuzzlePole detector, the PuzzleBoard decode
//! with the pole's circumference as the code's period; corners are matched to
//! the pole by their pole id (`cyclic · (axial_squares + 1) + axial`).
//!
//! calibration-rs has no PuzzlePole detector, so this one is calib-targets'
//! own, at the version calibration-rs's detectors resolve to, on the corners of
//! [`CornerPass`] (by default ChESS located by Radon, as calibration-rs's
//! detectors' Radon locator).

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::core::GrayImageView;
use calib_targets::printable::PuzzlePoleTargetSpec;
use calib_targets::puzzleboard::{PuzzlePoleDetectError, PuzzlePoleDetector, PuzzlePoleParams};
use etendue_synth::gt::BoardPoint;

use super::front::{CornerPass, Corners};
use super::{Detection, ViewStatus, by_id, labelled};

/// A PuzzlePole and its detector.
pub(super) struct PuzzlePole {
    detector: PuzzlePoleDetector,
    corners: Corners,
    pass: CornerPass,
    by_id: HashMap<u32, usize>,
}

impl PuzzlePole {
    /// The detector for `spec`, matching to `points` (the pole's, with ids).
    ///
    /// # Errors
    ///
    /// If calib-targets rejects the pole or chess-corners the corner setting, or a point has no
    /// id.
    pub(super) fn new(
        spec: &PuzzlePoleTargetSpec,
        points: &[BoardPoint],
        corners: Corners,
    ) -> Result<Self> {
        let pole = spec
            .to_pole_spec()
            .map_err(|e| anyhow!("PuzzlePole: {e}"))?;
        let detector = PuzzlePoleDetector::new(PuzzlePoleParams::for_pole(pole))
            .map_err(|e| anyhow!("PuzzlePole: {e}"))?;
        Ok(Self {
            detector,
            corners,
            pass: CornerPass::new(corners)?,
            by_id: by_id(points)?,
        })
    }

    /// The corner setting it detects with.
    pub(super) fn corners(&self) -> Corners {
        self.corners
    }

    /// Detect and label the pole in one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Detection {
        match self
            .detector
            .detect_with_corners(image, &self.pass.detect(image))
        {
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
