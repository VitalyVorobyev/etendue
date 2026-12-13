//! Marker boards: calib-targets' marker board detector, which places the
//! chessboard grid on the board by its three circles; corners are matched to
//! the board by their aligned grid label. Corners the alignment puts outside
//! the board carry no id and match nothing.
//!
//! calibration-rs has no marker board detector, so this one is calib-targets'
//! own, at the version calibration-rs's detectors resolve to, on the corners of
//! [`CornerPass`] (by default ChESS located by Radon, as calibration-rs's
//! detectors' Radon locator).

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::core::GrayImageView;
use calib_targets::marker::{MarkerBoardDetectError, MarkerBoardDetector, MarkerBoardParams};
use calib_targets::printable::MarkerBoardTargetSpec;
use etendue_synth::gt::BoardPoint;

use super::front::{CornerPass, Corners};
use super::{Detection, ViewStatus, labelled};

/// A marker board and its detector.
pub(super) struct MarkerBoard {
    detector: MarkerBoardDetector,
    corners: Corners,
    pass: CornerPass,
    by_grid: HashMap<[i32; 2], usize>,
}

impl MarkerBoard {
    /// The detector for `spec`, matching to `points` (the board's, with grid
    /// labels).
    ///
    /// # Errors
    ///
    /// If calib-targets rejects the board, or a point has no grid label.
    pub(super) fn new(
        spec: &MarkerBoardTargetSpec,
        points: &[BoardPoint],
        corners: Corners,
    ) -> Result<Self> {
        let params = MarkerBoardParams::for_board(spec.to_board_spec());
        let detector =
            MarkerBoardDetector::new(params).map_err(|e| anyhow!("marker board: {e}"))?;
        let by_grid = points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                p.grid
                    .map(|g| (g, i))
                    .ok_or_else(|| anyhow!("board point {i} has no grid label"))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            detector,
            corners,
            pass: CornerPass::new(corners)?,
            by_grid,
        })
    }

    /// The corner setting it detects with.
    pub(super) fn corners(&self) -> Corners {
        self.corners
    }

    /// Detect and label the board in one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Detection {
        match self
            .detector
            .detect_with_corners(image, &self.pass.detect(image))
        {
            Ok(found) => labelled(
                &self.by_grid,
                found.corners.iter().map(|c| {
                    (
                        c.id.map(|_| [c.grid.u, c.grid.v]),
                        [f64::from(c.position.x), f64::from(c.position.y)],
                    )
                }),
            ),
            Err(e) => {
                let status = match e {
                    MarkerBoardDetectError::ChessboardNotDetected => ViewStatus::NoBoard,
                    MarkerBoardDetectError::AlignmentAmbiguous { .. } => ViewStatus::Ambiguous,
                    _ => ViewStatus::Undecoded,
                };
                Detection::failed(status, e.to_string())
            }
        }
    }
}
