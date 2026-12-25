//! The corner front end: how corners are found and placed, for every target kind.
//!
//! [`Corners`] names the four settings. calibration-rs's detectors (chessboard, ChArUco,
//! PuzzleBoard) take them as their `[detector.chess_corners]` section ([`Corners::chess_corners`]).
//! The marker board and the PuzzlePole, which calibration-rs has no detector for, run the same
//! settings through calib-targets' corner pass ([`CornerPass`]), and so does a ChArUco board
//! printed with a marker border calibration-rs's target cannot state. calibration-rs's corner
//! pass is internal to its detectors, so the pass is rebuilt here on its rules and defaults: the
//! saddle point keeps a rejected corner at its ChESS position, and the Radon locator is
//! calibration-rs's, rule for rule ([`locate`]); a test checks the two passes agree.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use calib_targets::chessboard::{ChessCorner, detect_corners};
use calib_targets::core::{
    DetectorConfig, GrayImageView, ImageRefiner, OnRefinerReject, default_chess_config,
};
use chess_corners::{DetectionStrategy, SaddlePointConfig};
use serde_json::{Value, json};
use vision_calibration_detect::{RadonLocator, SaddlePointRefiner};

#[cfg(test)]
mod tests;

/// How corners are found and placed (calibration-rs's `[detector.chess_corners]`).
///
/// They were compared on etendue's own renders (`one_detection_path.md`), whose clean,
/// box-filtered corners suit some of them better than a real camera's would: the comparison says
/// which is better on synthetic images, not on real ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    /// ChESS alone (its centre of mass): calibration-rs's default for a ChArUco board, and for a
    /// chessboard and a PuzzleBoard before 1.4.0 made the saddle point theirs. Stated to
    /// calibration-rs as `center_of_mass`, so it means the same for every kind.
    Chess,
    /// chess-corners' Radon detector (Duda & Frese) finds and places every corner: several times
    /// slower than ChESS, and less biased on sharp, finely sampled corners. Its threshold,
    /// relative to the frame's strongest corner, lets marker edges through on a turned board.
    Radon,
    /// ChESS finds the corners and chess-corners' saddle-point image refiner places them; a
    /// corner the fit rejects keeps its ChESS position.
    SaddlePoint,
    /// ChESS finds the corners and a whole-image Radon detection places them: each moves to the
    /// nearest Radon corner within 1 px, a Radon corner placing one corner only, and one left
    /// without is dropped. Radon's positions with ChESS's absolute response floor, which keeps
    /// marker bits and edges out of the grid.
    RadonLocator,
}

impl Corners {
    /// The default for a target of `kind` (a printed target's kind name), measured on the
    /// closed-loop renders and the CPU-rendered tests (`one_detection_path.md`):
    /// - a chessboard and a PuzzleBoard: the saddle point, about 5 times nearer the truth than
    ///   Radon on the renders;
    /// - a ChArUco board, a marker board and a PuzzlePole: the Radon locator, as before. The
    ///   saddle point is nearer on the renders of the first two, but not on a real ChArUco rig;
    ///   on a PuzzlePole it leaves grazing corners more than 1.5 px off.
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
            Self::Chess => json!({ "strategy": "chess", "refiner": { "center_of_mass": {} } }),
            Self::Radon => json!({ "strategy": "radon" }),
            Self::SaddlePoint => json!({ "refiner": { "saddle_point": {} } }),
            Self::RadonLocator => json!({ "refiner": { "radon_locator": {} } }),
        }
    }

    /// The setting a `[detector]` section names, for the detectors that take only these four.
    ///
    /// # Errors
    ///
    /// The section sets anything else.
    pub(super) fn from_section(section: &Value) -> Result<Self> {
        [
            Self::Chess,
            Self::Radon,
            Self::SaddlePoint,
            Self::RadonLocator,
        ]
        .into_iter()
        .find(|c| *section == json!({ "chess_corners": c.chess_corners() }))
        .ok_or_else(|| {
            anyhow!(
                "this target's detector takes only how corners are found and placed (ChESS, \
                     Radon, saddle point or Radon locator, each at its defaults), not {section}"
            )
        })
    }
}

/// The thresholds calibration-rs's corner pass starts from: calib-targets' for ChESS,
/// chess-corners' for Radon.
pub(super) fn default_thresholds() -> super::DefaultThresholds {
    super::DefaultThresholds {
        chess: default_chess_config().threshold,
        radon: DetectorConfig::radon().threshold,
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

/// calib-targets' corner pass for a [`Corners`] setting (the marker board, the PuzzlePole and a
/// ChArUco board calibration-rs cannot describe), as calibration-rs lowers it.
pub(super) enum CornerPass {
    /// One detection finds and places.
    One(DetectorConfig),
    /// `finder` finds, and the `locator`'s corners place them ([`locate`]).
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
            Corners::Radon => Self::One(radon()),
            Corners::SaddlePoint => Self::One(saddle_point()),
            Corners::RadonLocator => {
                let finder = default_chess_config();
                let mut locator = radon().with_threshold(RadonLocator::DEFAULT_THRESHOLD_VALUE);
                locator.uncertainty = finder.uncertainty;
                Self::Located { finder, locator }
            }
        };
        for c in std::iter::once(pass.finder()).chain(pass.locator()) {
            chess_corners::Detector::new(c).map_err(|e| anyhow!("corner detector config: {e}"))?;
        }
        Ok(pass)
    }

    /// The configuration that finds the corners, which a detector also re-detects corners with
    /// (calibration-rs's ChArUco detector sets its `params.chess` to it).
    pub(super) fn finder(&self) -> DetectorConfig {
        match self {
            Self::One(c) | Self::Located { finder: c, .. } => *c,
        }
    }

    fn locator(&self) -> Option<DetectorConfig> {
        match self {
            Self::One(_) => None,
            Self::Located { locator, .. } => Some(*locator),
        }
    }

    /// The corners of one image.
    pub(super) fn detect(&self, image: &GrayImageView<'_>) -> Vec<ChessCorner> {
        match self {
            Self::One(c) => detect_corners(image, c),
            Self::Located { finder, locator } => {
                locate(
                    &detect_corners(image, finder),
                    &detect_corners(image, locator),
                    RadonLocator::DEFAULT_MAX_DISTANCE_PX,
                )
                .located
            }
        }
    }
}

/// chess-corners' Radon preset, placed by the fit to its response peak as calibration-rs places
/// it: without the saddle-point refiner the preset has since chess-corners 2.2.
fn radon() -> DetectorConfig {
    DetectorConfig::radon().without_refiner()
}

/// ChESS with calibration-rs's saddle-point refiner at its defaults; a corner the fit rejects
/// keeps its ChESS position (`OnRefinerReject::KeepCenterOfMass`, stated as calibration-rs
/// states it, so an upstream default cannot change it).
fn saddle_point() -> DetectorConfig {
    let mut saddle = SaddlePointConfig::default();
    saddle.radius = i32::try_from(SaddlePointRefiner::DEFAULT_RADIUS).unwrap_or(i32::MAX);
    saddle.max_offset = SaddlePointRefiner::DEFAULT_MAX_OFFSET;
    saddle.det_margin = SaddlePointRefiner::DEFAULT_DET_MARGIN;
    saddle.min_abs_det = SaddlePointRefiner::DEFAULT_MIN_ABS_DET;
    let mut config = default_chess_config().with_refiner(ImageRefiner::SaddlePoint(saddle));
    if let DetectionStrategy::Chess(chess) = &mut config.strategy {
        chess.on_refiner_reject = OnRefinerReject::KeepCenterOfMass;
    }
    config
}

/// [`locate`]'s result, each list in the found corners' order.
#[derive(Debug, Default, PartialEq)]
struct Located {
    /// The corners a Radon corner placed.
    located: Vec<ChessCorner>,
    /// The others, as they were found (dropped).
    unlocated: Vec<ChessCorner>,
}

/// calibration-rs's Radon locator: each corner of `found` at the position (and covariance) of
/// the nearest corner of `radon` within `max_distance` pixels, keeping its own axes and
/// strength; among equally near Radon corners the first in `radon`'s order. A Radon corner places
/// one corner only: of the corners that chose it, the nearest keeps it (the first on a tie) and
/// the others stay unlocated, so no two located corners share a position.
fn locate(found: &[ChessCorner], radon: &[ChessCorner], max_distance: f32) -> Located {
    // Buckets of `max_distance` pixels: a corner's candidates lie in its own bucket and the eight
    // around it, each bucket listing its corners in `radon`'s order.
    let bucket = |x: f32, y: f32| {
        (
            (x / max_distance).floor() as i64,
            (y / max_distance).floor() as i64,
        )
    };
    let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, r) in radon.iter().enumerate() {
        buckets
            .entry(bucket(r.position.x, r.position.y))
            .or_default()
            .push(i);
    }
    let nearest: Vec<Option<(f32, usize)>> = found
        .iter()
        .map(|c| {
            let (bx, by) = bucket(c.position.x, c.position.y);
            let mut best: Option<(f32, usize)> = None;
            for key in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (bx + dx, by + dy))) {
                for &i in buckets.get(&key).map_or(&[][..], Vec::as_slice) {
                    let d = (radon[i].position - c.position).norm();
                    let better = best.is_none_or(|(bd, bi)| d < bd || (d == bd && i < bi));
                    if d <= max_distance && better {
                        best = Some((d, i));
                    }
                }
            }
            best
        })
        .collect();
    // The corner each Radon corner places: the nearest that chose it; `found` is scanned in
    // order, so a later corner wins only when strictly nearer.
    let mut owner: HashMap<usize, (f32, usize)> = HashMap::new();
    for (k, choice) in nearest.iter().enumerate() {
        if let Some((d, i)) = *choice {
            owner
                .entry(i)
                .and_modify(|o| {
                    if d < o.0 {
                        *o = (d, k);
                    }
                })
                .or_insert((d, k));
        }
    }
    let mut out = Located::default();
    for (k, (c, choice)) in found.iter().zip(&nearest).enumerate() {
        match *choice {
            Some((_, i)) if owner[&i].1 == k => {
                let mut placed = *c;
                placed.position = radon[i].position;
                placed.position_covariance = radon[i].position_covariance;
                out.located.push(placed);
            }
            _ => out.unlocated.push(*c),
        }
    }
    out
}
