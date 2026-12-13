//! Marker boards: calib-targets' marker board detector, which places the
//! chessboard grid on the board by its three circles; corners are matched to
//! the board by their aligned grid label. Corners the alignment puts outside
//! the board carry no id and match nothing.
//!
//! calibration-rs has no marker board detector, so this one is calib-targets'
//! own, end to end (its corner pass with the Radon preset), at the version
//! calibration-rs's detectors resolve to.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::core::{DetectorConfig, GrayImageView};
use calib_targets::marker::{MarkerBoardDetectError, MarkerBoardDetector, MarkerBoardParams};
use calib_targets::printable::MarkerBoardTargetSpec;
use etendue_synth::gt::BoardPoint;

use super::{Detection, ViewStatus, labelled};

/// A marker board and its detector.
pub(super) struct MarkerBoard {
    detector: MarkerBoardDetector,
    by_grid: HashMap<[i32; 2], usize>,
}

impl MarkerBoard {
    /// The detector for `spec`, matching to `points` (the board's, with grid
    /// labels).
    ///
    /// # Errors
    ///
    /// If calib-targets rejects the board, or a point has no grid label.
    pub(super) fn new(spec: &MarkerBoardTargetSpec, points: &[BoardPoint]) -> Result<Self> {
        let mut params = MarkerBoardParams::for_board(spec.to_board_spec());
        // chess-corners' Radon detector finds the corners (calib-targets' own corner pass with
        // the Radon preset): on etendue's renders its corners are 2–3 times nearer the truth
        // than the default ChESS pass's, which also places a PuzzlePole's grazing corners
        // more than a pixel off (`one_detection_path.md`).
        params.chess = DetectorConfig::radon();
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
        Ok(Self { detector, by_grid })
    }

    /// Detect and label the board in one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Detection {
        match self.detector.detect(image) {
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
