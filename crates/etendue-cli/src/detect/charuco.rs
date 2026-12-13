//! A ChArUco board printed with a marker border other than 1 bit: calib-targets' ChArUco
//! detector, which identifies every corner by the markers around it; corners are matched to the
//! board by their ChArUco id.
//!
//! calibration-rs's ChArUco target has no `border_bits` and decodes 1-bit borders only, so such
//! a board would fail in every view there. This is the detector calibration-rs runs, at the
//! version it resolves, set up as it sets it up (the corner pass of [`CornerPass`], which the
//! detector's own corner re-detection also uses), with the print's border width. Every other
//! ChArUco board goes through calibration-rs (`unified.rs`).

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::charuco::{CharucoDetectError, CharucoDetector, CharucoParams};
use calib_targets::core::GrayImageView;
use calib_targets::printable::CharucoTargetSpec;
use etendue_synth::gt::BoardPoint;

use super::front::{CornerPass, Corners};
use super::{Detection, ViewStatus, by_id, labelled};

/// A ChArUco board and its detector.
pub(super) struct Charuco {
    detector: CharucoDetector,
    corners: Corners,
    pass: CornerPass,
    by_id: HashMap<u32, usize>,
}

impl Charuco {
    /// The detector for `spec`, matching to `points` (the board's, with ids).
    ///
    /// # Errors
    ///
    /// If calib-targets rejects the board or the corner setting, or a point has no id.
    pub(super) fn new(
        spec: &CharucoTargetSpec,
        points: &[BoardPoint],
        corners: Corners,
    ) -> Result<Self> {
        let pass = CornerPass::new(corners)?;
        let mut params = CharucoParams::for_board(spec.to_board_spec());
        params.chess = pass.finder();
        let detector = CharucoDetector::new(params).map_err(|e| anyhow!("ChArUco board: {e}"))?;
        Ok(Self {
            detector,
            corners,
            pass,
            by_id: by_id(points)?,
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
                    CharucoDetectError::ChessboardNotDetected => ViewStatus::NoBoard,
                    _ => ViewStatus::Undecoded,
                };
                Detection::failed(status, e.to_string())
            }
        }
    }
}
