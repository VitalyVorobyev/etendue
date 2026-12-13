//! calibration-rs's detector: the targets `vision-calibration-detect` has a detector for
//! (chessboard, ChArUco, PuzzleBoard), detected exactly as a dataset run detects them.
//!
//! The scene's target becomes a manifest target (`vision_calibration_dataset::TargetSpec`) and
//! goes, with an optional `[detector]` section, through
//! [`detect_target_detail`]: the dataset runner's own lowering to `DetectorConfig` and its
//! detection, so `etendue detect` on a synthetic dataset and `etendue real calibrate` on a real
//! one run the same code at the same version. Its points cross into etendue as plain arrays (ADR
//! 0001 amendment of 2026-10-19).
//!
//! The detail's per-feature labels then name the target's points: a ChArUco or PuzzleBoard corner
//! by its id, a chessboard corner by its grid label turned onto the print by the square colours
//! ([`super::chessboard`]). Features the detector placed outside the board count as off the
//! board.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use etendue_scene::{PrintedTarget, TargetGeometry};
use etendue_synth::board::BoardLayout;
use serde_json::json;
use vision_calibration_dataset::{DetectorSpec, TargetSpec};
use vision_calibration_detect::{
    CornerDetail, DetectionDetail, DetectionOutcome, GrayImageView, PointRejection, TargetDetail,
};
use vision_calibration_pipeline::dataset_runner::detect_target_detail;

use super::{Corners, Detection, ViewStatus, by_id, chessboard, labelled};

/// How a feature's label names a point of the target.
enum Labels {
    /// A chessboard's per-view grid labels, turned onto the print.
    Chessboard(chessboard::Chessboard),
    /// A ChArUco or PuzzleBoard corner id → point index.
    ById(HashMap<u32, usize>),
}

/// calibration-rs's detector for one target.
pub(super) struct Calibration {
    target: TargetSpec,
    detector: Option<DetectorSpec>,
    labels: Labels,
}

/// The manifest target calibration-rs's detector reads for a scene target, with the kind's name;
/// `None` for a kind it has no detector for (a marker board, a PuzzlePole).
///
/// # Errors
///
/// A printed target calibration-rs's detector cannot read as printed: a PuzzleBoard cut from the
/// master pattern away from its origin (the detector's PuzzleBoard is the master's top-left
/// corner).
pub(super) fn manifest_target(
    geometry: &TargetGeometry,
) -> Result<Option<(&'static str, TargetSpec)>> {
    let printed = match geometry {
        TargetGeometry::Board { board } => {
            return Ok(match board {
                TargetSpec::Chessboard { .. } => Some(("chessboard", board.clone())),
                TargetSpec::Charuco { .. } => Some(("charuco", board.clone())),
                _ => None,
            });
        }
        TargetGeometry::Printed { target } => target,
        _ => return Ok(None),
    };
    Ok(match printed {
        PrintedTarget::Chessboard {
            inner_rows,
            inner_cols,
            square_size_mm,
            ..
        } => Some((
            "chessboard",
            TargetSpec::chessboard(*inner_rows, *inner_cols, square_size_mm / 1000.0),
        )),
        PrintedTarget::Charuco {
            rows,
            cols,
            square_size_mm,
            marker_size_rel,
            dictionary,
            ..
        } => {
            let square = square_size_mm / 1000.0;
            Some((
                "charuco",
                TargetSpec::charuco(*rows, *cols, square, marker_size_rel * square, dictionary),
            ))
        }
        PrintedTarget::PuzzleBoard {
            rows,
            cols,
            square_size_mm,
            origin_row,
            origin_col,
            ..
        } => {
            if (*origin_row, *origin_col) != (0, 0) {
                return Err(anyhow!(
                    "the PuzzleBoard is cut from the master pattern at row {origin_row}, column \
                     {origin_col}; calibration-rs's PuzzleBoard detector reads a board at the \
                     master's origin only"
                ));
            }
            Some((
                "puzzle_board",
                TargetSpec::puzzleboard(format!("puzzle_{rows}x{cols}"), square_size_mm / 1000.0),
            ))
        }
        _ => None,
    })
}

impl Calibration {
    /// The detector for `target` (a [`manifest_target`] of kind `kind`), matching to the points
    /// of `layout`, finding corners as `corners` says (`None`: the detector's default).
    ///
    /// # Errors
    ///
    /// If calibration-rs refuses the target or the corner setting, or the layout's points carry
    /// no grid labels (a chessboard) or ids (the others).
    pub(super) fn new(
        kind: &str,
        target: TargetSpec,
        layout: BoardLayout,
        corners: Option<Corners>,
    ) -> Result<Self> {
        let detector = corners
            .map(|c| {
                serde_json::from_value::<DetectorSpec>(
                    json!({ "chess_corners": { "strategy": c.name() } }),
                )
            })
            .transpose()?;
        let labels = if kind == "chessboard" {
            Labels::Chessboard(chessboard::Chessboard::new(layout)?)
        } else {
            Labels::ById(by_id(&layout.points)?)
        };
        // The dataset runner checks the target and the detector settings before it detects: a
        // blank image surfaces what it refuses here, not as a failed view in every image.
        let blank = [0_u8; 64];
        let image = GrayImageView::new(8, 8, &blank)?;
        detect_target_detail(image, &target, detector.as_ref())
            .map_err(|e| anyhow!("calibration-rs's detector: {e}"))?;
        Ok(Self {
            target,
            detector,
            labels,
        })
    }

    /// The `[detector]` section the target is detected with, as JSON (`{}` for the defaults).
    pub(super) fn detector_json(&self) -> String {
        self.detector
            .as_ref()
            .and_then(|d| serde_json::to_string(d).ok())
            .unwrap_or_else(|| "{}".into())
    }

    /// Detect and label the target in one 8-bit image.
    pub(super) fn detect(&self, gray: &[u8], width: usize, height: usize) -> Detection {
        let detail = u32::try_from(width)
            .ok()
            .zip(u32::try_from(height).ok())
            .ok_or_else(|| anyhow!("a {width} × {height} image"))
            .and_then(|(w, h)| Ok(GrayImageView::new(w, h, gray)?))
            .and_then(|image| {
                detect_target_detail(image, &self.target, self.detector.as_ref())
                    .map_err(Into::into)
            });
        match detail {
            Ok(detail) => self.label(gray, width, height, &detail),
            Err(e) => Detection::failed(ViewStatus::Undecoded, e.to_string()),
        }
    }

    fn label(&self, gray: &[u8], width: usize, height: usize, d: &DetectionDetail) -> Detection {
        match &d.outcome {
            DetectionOutcome::Detected => {}
            DetectionOutcome::NotFound { reason } => {
                return Detection::failed(ViewStatus::NoBoard, reason.clone());
            }
            DetectionOutcome::Ambiguous {
                repeated_pixels,
                repeated_points,
            } => {
                return Detection::failed(
                    ViewStatus::Ambiguous,
                    format!(
                        "the detection repeats {repeated_pixels} pixel(s) and {repeated_points} \
                         target point(s)"
                    ),
                );
            }
            DetectionOutcome::Filtered => {
                return Detection::failed(
                    ViewStatus::Partial,
                    "every feature the detector found lies outside the board",
                );
            }
            other => {
                return Detection::failed(ViewStatus::Undecoded, format!("{other:?}"));
            }
        }
        let corners: &[CornerDetail] = match &d.target {
            TargetDetail::Chessboard(t) => &t.corners,
            TargetDetail::Charuco(t) => &t.corners,
            TargetDetail::Puzzleboard(t) => &t.corners,
            other => {
                return Detection::failed(
                    ViewStatus::Undecoded,
                    format!("an unexpected detail: {other:?}"),
                );
            }
        };
        let pixels = d.features.iter().map(|f| f.image_xy);
        let outside = d
            .rejected
            .iter()
            .filter(|r| matches!(r.reason, PointRejection::OutsideBoard))
            .count();
        let mut found = match &self.labels {
            Labels::Chessboard(board) => board.label(
                gray,
                width,
                height,
                corners.iter().map(|c| c.grid).zip(pixels),
            ),
            Labels::ById(index) => labelled(index, corners.iter().map(|c| c.id).zip(pixels)),
        };
        if found.status == ViewStatus::Ok {
            found.off_board += outside;
        }
        found
    }
}
