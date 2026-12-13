//! The corner front end: how corners are found and placed, for every target kind.
//!
//! [`Corners`] names the four settings. calibration-rs's detectors (chessboard, ChArUco,
//! PuzzleBoard) take them as their `[detector.chess_corners]` section ([`Corners::chess_corners`]).
//! The marker board and the PuzzlePole, which calibration-rs has no detector for, run the same
//! settings through calib-targets' corner pass ([`CornerPass`]), with the Radon locator rebuilt
//! here on calibration-rs's defaults: calibration-rs's own is internal to its detectors.

use anyhow::{Result, anyhow};
use calib_targets::chessboard::{ChessCorner, detect_corners};
use calib_targets::core::{DetectorConfig, GrayImageView, ImageRefiner, default_chess_config};
use serde_json::{Value, json};
use vision_calibration_detect::RadonLocator;

/// How corners are found and placed (calibration-rs's `[detector.chess_corners]`).
///
/// They were compared on etendue's own renders (`one_detection_path.md`), whose clean,
/// box-filtered corners suit some of them better than a real camera's would: the comparison says
/// which is better on synthetic images, not on real ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    /// ChESS alone (its centre of mass), calibration-rs's default.
    Chess,
    /// chess-corners' Radon detector (Duda & Frese) finds and places every corner: several times
    /// slower than ChESS, and less biased on sharp, finely sampled corners. Its threshold,
    /// relative to the frame's strongest corner, lets marker edges through on a turned board.
    Radon,
    /// ChESS finds the corners and chess-corners' saddle-point image refiner places them; a
    /// corner the fit rejects keeps its ChESS position.
    SaddlePoint,
    /// ChESS finds the corners and a whole-image Radon detection places them: each moves to the
    /// Radon corner within 1 px, and one without is dropped. Radon's positions with ChESS's
    /// absolute response floor, which keeps marker bits and edges out of the grid.
    RadonLocator,
}

impl Corners {
    /// The default for a target of `kind` (a printed target's kind name), measured on the
    /// closed-loop renders and the CPU-rendered tests (`one_detection_path.md`):
    /// - a chessboard and a PuzzleBoard: the saddle point, about 5 times nearer the truth than
    ///   Radon on the renders;
    /// - a ChArUco board, a marker board and a PuzzlePole: the Radon locator, as before. On a
    ///   PuzzlePole the saddle fit leaves grazing corners more than 1.5 px off.
    #[must_use]
    pub fn default_for(kind: &str) -> Self {
        match kind {
            "chessboard" | "puzzle_board" => Self::SaddlePoint,
            _ => Self::RadonLocator,
        }
    }

    /// The name on the command line and in `features.json`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Chess => "chess",
            Self::Radon => "radon",
            Self::SaddlePoint => "saddle_point",
            Self::RadonLocator => "radon_locator",
        }
    }

    /// calibration-rs's `[detector.chess_corners]` section for this setting.
    #[must_use]
    pub(super) fn chess_corners(self) -> Value {
        match self {
            Self::Chess => json!({ "strategy": "chess" }),
            Self::Radon => json!({ "strategy": "radon" }),
            Self::SaddlePoint => json!({ "refiner": { "saddle_point": {} } }),
            Self::RadonLocator => json!({ "refiner": { "radon_locator": {} } }),
        }
    }
}

impl std::str::FromStr for Corners {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "chess" => Ok(Self::Chess),
            "radon" => Ok(Self::Radon),
            "saddle_point" => Ok(Self::SaddlePoint),
            "radon_locator" => Ok(Self::RadonLocator),
            _ => Err(format!(
                "unknown corner detector `{s}` (chess, radon, saddle_point, radon_locator)"
            )),
        }
    }
}

/// calib-targets' corner pass for a [`Corners`] setting (the marker board and the PuzzlePole).
pub(super) enum CornerPass {
    /// One detection finds and places.
    One(DetectorConfig),
    /// `finder` finds; each of its corners moves to the `locator`'s nearest corner within
    /// calibration-rs's [`RadonLocator::DEFAULT_MAX_DISTANCE_PX`], and one with none is dropped.
    Located {
        finder: DetectorConfig,
        locator: DetectorConfig,
    },
}

impl CornerPass {
    /// The pass for `corners`.
    ///
    /// # Errors
    ///
    /// A configuration chess-corners refuses (its detection would report no corners in every
    /// view instead).
    pub(super) fn new(corners: Corners) -> Result<Self> {
        let pass = match corners {
            Corners::Chess => Self::One(default_chess_config()),
            Corners::Radon => Self::One(DetectorConfig::radon()),
            Corners::SaddlePoint => {
                Self::One(default_chess_config().with_refiner(ImageRefiner::saddle_point()))
            }
            Corners::RadonLocator => Self::Located {
                finder: default_chess_config(),
                locator: DetectorConfig::radon()
                    .with_threshold(RadonLocator::DEFAULT_THRESHOLD_VALUE),
            },
        };
        let configs = match &pass {
            Self::One(c) => vec![*c],
            Self::Located { finder, locator } => vec![*finder, *locator],
        };
        for c in configs {
            chess_corners::Detector::new(c).map_err(|e| anyhow!("corner detector config: {e}"))?;
        }
        Ok(pass)
    }

    /// The corners of one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Vec<ChessCorner> {
        match self {
            Self::One(c) => detect_corners(image, c),
            Self::Located { finder, locator } => locate(
                &detect_corners(image, finder),
                &detect_corners(image, locator),
            ),
        }
    }
}

/// `found` at the positions of the `radon` corners within the locator's distance (the nearest),
/// keeping each found corner's axes and strength; those with none are dropped.
fn locate(found: &[ChessCorner], radon: &[ChessCorner]) -> Vec<ChessCorner> {
    found
        .iter()
        .filter_map(|c| {
            let near = radon
                .iter()
                .map(|r| (r, (r.position - c.position).norm()))
                .filter(|(_, d)| *d <= RadonLocator::DEFAULT_MAX_DISTANCE_PX)
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            Some(ChessCorner::new(near.0.position, c.axes, c.strength))
        })
        .collect()
}
