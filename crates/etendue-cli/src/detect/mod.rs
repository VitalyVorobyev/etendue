//! `etendue detect` — detect the target in a rendered dataset (P5-1b, P7-5).
//!
//! Reads a dataset directory (`gt.json` from `etendue gt`, images from
//! `etendue render`), detects the target in every image with calibration-rs's
//! detector, and writes `features.json`: per view, the detected pixel of each
//! target point. `tools/closed-loop` and `etendue calibrate --features`
//! calibrate from it.
//!
//! The target is `gt.json`'s `target.geometry`; a dataset written before it
//! was recorded takes its board from `dataset.json`. Each kind is detected by:
//!
//! - chessboard, ChArUco, PuzzleBoard: `vision-calibration-detect`, through the
//!   dataset runner's own entry point (`detect/unified.rs`), so a synthetic dataset is
//!   detected by the code and version `etendue real calibrate` detects a real
//!   one with. A chessboard's rotation is decided by square colour
//!   (`detect/chessboard.rs`); ChArUco and PuzzleBoard corners are matched by id.
//! - marker board, PuzzlePole: calibration-rs has no detector for them, so
//!   calib-targets' own, at the version calibration-rs resolves (the marker
//!   board's grid placed by its three circles and matched by grid label, the
//!   pole's corners by pole id).
//!
//! The analytic ground truth is used **only to check** the labels: every
//! labelled corner must lie within [`MATCH_PX`] of its own point's analytic
//! pixel and nearer to it than to any other. Mismatches are reported, never
//! corrected, so the loop calibrates from exactly what the detector says. A
//! label that names no point of the target (a corner the detector places off
//! the board) cannot be a feature; it is counted as `off_board`.

mod chessboard;
mod features;
pub mod laser;
mod marker;
mod pole;
mod unified;

use std::collections::HashMap;
use std::hash::Hash;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use calib_targets::core::GrayImageView;
use calib_targets::printable::TargetSpec;
use etendue_scene::TargetGeometry;
use etendue_synth::dataset::GroundTruth;
use etendue_synth::gt::{BoardPoint, Occlusion};
use etendue_synth::images::read_png_luma8;

use crate::progress::{Control, Stage};

pub use features::{
    CameraSummary, Check, FEATURES_VERSION, Feature, FeatureCapture, FeatureView, Features,
    MATCH_PX, ViewStatus, check, nearest, summary_table,
};

/// What the labeller made of one image.
#[derive(Clone, Debug, PartialEq)]
pub struct Detection {
    /// Outcome.
    pub status: ViewStatus,
    /// Why there are no features, in the detector's words.
    pub reason: Option<String>,
    /// Board points found, by point index.
    pub points: Vec<Feature>,
    /// Labelled corners whose label names no point of the target.
    pub off_board: usize,
}

impl Detection {
    fn ok(mut points: Vec<Feature>, off_board: usize) -> Self {
        points.sort_by_key(|f| f.point);
        Self {
            status: ViewStatus::Ok,
            reason: None,
            points,
            off_board,
        }
    }

    fn failed(status: ViewStatus, reason: impl Into<String>) -> Self {
        Self {
            status,
            reason: Some(reason.into()),
            points: vec![],
            off_board: 0,
        }
    }
}

/// Point index by id, for the targets that number their points.
fn by_id(points: &[BoardPoint]) -> Result<HashMap<u32, usize>> {
    points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            p.id.map(|id| (id, i))
                .ok_or_else(|| anyhow!("board point {i} has no id"))
        })
        .collect()
}

/// Labelled corners (`label`, image position) as features: a label `index`
/// knows names its point; any other (`None` included) is off the board.
fn labelled<K: Eq + Hash>(
    index: &HashMap<K, usize>,
    // Plain arrays: the detectors' points are their own nalgebra's (the detector stack's, which
    // may differ from the solvers'; ADR 0001 amendment).
    corners: impl IntoIterator<Item = (Option<K>, [f64; 2])>,
) -> Detection {
    let mut points = Vec::new();
    let mut off_board = 0;
    for (label, pixel) in corners {
        match label.and_then(|k| index.get(&k)) {
            Some(&point) => points.push(Feature { point, pixel }),
            None => off_board += 1,
        }
    }
    Detection::ok(points, off_board)
}

/// The detector behind a target kind.
enum Backend {
    /// calibration-rs's (chessboard, ChArUco, PuzzleBoard).
    Calibration(Box<unified::Calibration>),
    /// calib-targets' marker board detector.
    MarkerBoard(Box<marker::MarkerBoard>),
    /// calib-targets' PuzzlePole detector.
    PuzzlePole(Box<pole::PuzzlePole>),
}

/// The corner detector calibration-rs's chessboard and ChArUco detectors run
/// (its `[detector.chess_corners] strategy`).
///
/// Both were measured on etendue's own renders (`one_detection_path.md`), whose clean,
/// box-filtered corners suit some detectors better than a real camera's would: the comparison
/// says which is better on synthetic images, not on real ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corners {
    /// ChESS, calibration-rs's default.
    Chess,
    /// chess-corners' Radon detector (Duda & Frese): several times slower, less biased on sharp,
    /// finely sampled corners.
    Radon,
}

impl Corners {
    /// The default for a target of `kind` (a printed target's kind name): Radon on a
    /// chessboard, whose renders it locates about twice as accurately as ChESS
    /// (`one_detection_path.md`); calibration-rs's own default (`None`) on the others. A
    /// ChArUco board keeps ChESS: with Radon, calibration-rs's ChArUco detector loses boards
    /// that ChESS finds (a 35° roll, an illumination gradient).
    #[must_use]
    pub fn default_for(kind: &str) -> Option<Self> {
        (kind == "chessboard").then_some(Self::Radon)
    }

    /// The name on the command line, in `features.json` and in calibration-rs's
    /// `[detector.chess_corners] strategy`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Chess => "chess",
            Self::Radon => "radon",
        }
    }
}

impl std::str::FromStr for Corners {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "chess" => Ok(Self::Chess),
            "radon" => Ok(Self::Radon),
            _ => Err(format!("unknown corner detector `{s}` (chess, radon)")),
        }
    }
}

/// A target's detector, its labels matched to the target's points
/// (`etendue_synth::board::layout` order, as in `gt.json`).
pub struct Detector {
    kind: &'static str,
    points: Vec<BoardPoint>,
    backend: Backend,
}

impl Detector {
    /// The detector for a scene target, with its kind's corners ([`Corners::default_for`]).
    ///
    /// # Errors
    ///
    /// As [`Self::with_corners`].
    pub fn new(geometry: &TargetGeometry) -> Result<Self> {
        Self::with_corners(geometry, None)
    }

    /// The detector for a scene target, finding corners as `corners` says (`None`: the
    /// kind's default, [`Corners::default_for`]). Only calibration-rs's chessboard and ChArUco
    /// detectors take a corner setting.
    ///
    /// # Errors
    ///
    /// If the target has nothing to detect (a plain rectangle), is not one
    /// calib-targets prints (a `board` PuzzleBoard named by layout, a ring
    /// grid), is one calibration-rs's detector cannot read as printed (a
    /// PuzzleBoard away from the master's origin), the detector rejects it, or
    /// `corners` is given for a kind that takes none.
    pub fn with_corners(geometry: &TargetGeometry, corners: Option<Corners>) -> Result<Self> {
        if matches!(geometry, TargetGeometry::Rectangle { .. }) {
            return Err(anyhow!(
                "the target is a plain rectangle: it has no features to detect"
            ));
        }
        let unsupported = || {
            anyhow!(
                "the target is not one calib-targets prints, so etendue detect has no \
                 detector for it"
            )
        };
        let spec = etendue_synth::board::printable(geometry)?.ok_or_else(unsupported)?;
        let layout = etendue_synth::board::layout(geometry)?.ok_or_else(unsupported)?;
        let points = layout.points.clone();
        let (kind, backend) = if let Some((kind, target)) = unified::manifest_target(geometry)? {
            let corners = corners.or_else(|| Corners::default_for(kind));
            if corners.is_some() && kind == "puzzle_board" {
                return Err(anyhow!(
                    "--corners applies to chessboard and ChArUco targets; calibration-rs's \
                     PuzzleBoard detector runs its own corner pass"
                ));
            }
            let detector = unified::Calibration::new(kind, target, layout, corners)?;
            (kind, Backend::Calibration(Box::new(detector)))
        } else {
            if corners.is_some() {
                return Err(anyhow!(
                    "--corners applies to chessboard and ChArUco targets, which calibration-rs \
                     detects; this target's detector runs calib-targets' own corner pass"
                ));
            }
            match &spec {
                TargetSpec::MarkerBoard(s) => (
                    "marker_board",
                    Backend::MarkerBoard(Box::new(marker::MarkerBoard::new(s, &points)?)),
                ),
                TargetSpec::PuzzlePole(s) => (
                    "puzzlepole",
                    Backend::PuzzlePole(Box::new(pole::PuzzlePole::new(s, &points)?)),
                ),
                other => {
                    return Err(anyhow!(
                        "etendue detect has no detector for a {} target",
                        other.kind_name()
                    ));
                }
            }
        };
        Ok(Self {
            kind,
            points,
            backend,
        })
    }

    /// The target's kind, as a printed target names it.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// The target's points, which [`Feature::point`] indexes.
    #[must_use]
    pub fn points(&self) -> &[BoardPoint] {
        &self.points
    }

    /// The detector and how its labels are matched, for `features.json`.
    #[must_use]
    pub fn describe(&self) -> String {
        match &self.backend {
            Backend::Calibration(d) => {
                let labels = if self.kind == "chessboard" {
                    "rotation by square colour"
                } else {
                    "matched by id"
                };
                format!(
                    "vision-calibration-detect {} (the dataset runner's detector), [detector] {}, \
                     {labels}",
                    crate::calibrate::CALIBRATION_RS,
                    d.detector_json()
                )
            }
            Backend::MarkerBoard(_) => format!(
                "calib-targets {CALIB_TARGETS} marker board detector, matched by grid label"
            ),
            Backend::PuzzlePole(_) => {
                format!("calib-targets {CALIB_TARGETS} PuzzlePole detector, matched by pole id")
            }
        }
    }

    /// Detect and label the target in one 8-bit image. Pixels are in the
    /// detectors' convention (pixel `i` at coordinate `i`).
    #[must_use]
    pub fn detect(&self, gray: &[u8], width: usize, height: usize) -> Detection {
        let image = GrayImageView {
            width,
            height,
            data: gray,
        };
        match &self.backend {
            Backend::Calibration(d) => d.detect(gray, width, height),
            Backend::MarkerBoard(d) => d.detect(&image),
            Backend::PuzzlePole(d) => d.detect(&image),
        }
    }
}

/// The calib-targets release the marker board and PuzzlePole detectors are: calibration-rs's
/// (`xtask check-layering` keeps one calib-targets in the lock).
const CALIB_TARGETS: &str = "0.18.0";

/// The target of the dataset in `dir`: `gt.json`'s, or for a dataset written
/// before `gt.json` recorded it, `dataset.json`'s board.
fn dataset_target(dir: &Path, gt: &GroundTruth) -> Result<TargetGeometry> {
    if let Some(geometry) = &gt.target.geometry {
        return Ok(geometry.clone());
    }
    let path = dir.join("dataset.json");
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "gt.json names no target geometry; reading {} for it",
            path.display()
        )
    })?;
    let dataset: vision_calibration_dataset::DatasetSpec =
        serde_json::from_str(&text).context("parsing dataset.json")?;
    Ok(TargetGeometry::Board {
        board: dataset.target,
    })
}

/// Detect every image of the dataset in `dir` (`gt.json` from `etendue gt`,
/// images from `etendue render`) and write `<dir>/features.json`; with laser
/// images, also extract the stripes into `<dir>/laser_features.json`
/// ([`laser`]). Reports a [`Stage::Detect`] step per image.
///
/// # Errors
///
/// If a dataset file does not read or parse, the target has no detector (see
/// [`Detector::new`]) or is not `gt.json`'s, an image does not read, or the
/// run is cancelled ([`crate::progress::Cancelled`]).
/// The laser-stripe file [`run`] writes next to `features.json`.
pub const LASER_FEATURES: &str = "laser_features.json";

pub fn run(dir: &Path, ctl: &Control) -> Result<Features> {
    run_with(dir, None, ctl)
}

/// [`run`], finding corners as `corners` says (`None`: the target kind's default).
///
/// # Errors
///
/// As [`run`].
pub fn run_with(dir: &Path, corners: Option<Corners>, ctl: &Control) -> Result<Features> {
    let path = dir.join("gt.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let gt: GroundTruth = serde_json::from_str(&text).context("parsing gt.json")?;
    let detector = Detector::with_corners(&dataset_target(dir, &gt)?, corners)?;
    // Features index gt.json's points, which closed_loop.py reads: they must
    // be the layout's, in its order.
    if detector.points() != gt.target.points.as_slice() {
        return Err(anyhow!(
            "the dataset's target ({} points) is not gt.json's ({} points): \
             regenerate the dataset with `etendue gt`",
            detector.points().len(),
            gt.target.points.len()
        ));
    }
    // Detections are in chess-corners' convention (pixel `i` at `i`); shift
    // them into the dataset's.
    let offset = gt.pixel_centre.offset();

    let total: usize = gt.captures.iter().map(|c| c.views.len()).sum();
    let mut done = 0;
    let mut captures = Vec::with_capacity(gt.captures.len());
    for capture in &gt.captures {
        let mut views = Vec::with_capacity(capture.views.len());
        for view in &capture.views {
            ctl.check()?;
            ctl.step(Stage::Detect, done, total);
            done += 1;
            let path = dir.join(&view.image);
            if !path.is_file() {
                views.push(FeatureView {
                    camera: view.camera.clone(),
                    image: view.image.clone(),
                    status: ViewStatus::NoImage,
                    reason: None,
                    points: vec![],
                    check: Check::default(),
                });
                continue;
            }
            // Raw grayscale (`render --sensor`) or sRGB (`render`'s default).
            let image = read_png_luma8(&path)?;
            let mut found =
                detector.detect(&image.data, image.width as usize, image.height as usize);
            for p in &mut found.points {
                p.pixel = [p.pixel[0] + offset, p.pixel[1] + offset];
            }
            // A point on the far side of a pole projects among the near
            // side's: only points facing the camera can be what it saw.
            let mut truth = vec![None; gt.target.points.len()];
            for p in &view.points {
                if p.occluded != Some(Occlusion::BackFacing) {
                    truth[p.point] = p.pixel;
                }
            }
            let mut check = check(&found.points, &truth);
            check.off_board = found.off_board;
            views.push(FeatureView {
                camera: view.camera.clone(),
                image: view.image.clone(),
                status: found.status,
                reason: found.reason,
                points: found.points,
                check,
            });
        }
        captures.push(FeatureCapture {
            id: capture.id.clone(),
            views,
        });
    }
    let features = Features {
        version: FEATURES_VERSION,
        kind: detector.kind().into(),
        detector: detector.describe(),
        captures,
    };
    ctl.step(Stage::Detect, total, total);
    let path = dir.join("features.json");
    std::fs::write(&path, serde_json::to_string_pretty(&features)? + "\n")
        .with_context(|| format!("writing {}", path.display()))?;
    // The laser stripes, when the dataset has laser images (P7-7).
    let path = dir.join(LASER_FEATURES);
    match laser::extract_dataset(dir, &gt)? {
        Some(stripes) => {
            for line in laser::summary_table(&stripes) {
                ctl.log(line);
            }
            std::fs::write(&path, serde_json::to_string_pretty(&stripes)? + "\n")
                .with_context(|| format!("writing {}", path.display()))?;
        }
        // A stale file would pair with the wrong ground truth.
        None if path.is_file() => std::fs::remove_file(&path)?,
        None => {}
    }
    Ok(features)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_off_the_board_are_counted_not_kept() {
        let index: HashMap<u32, usize> = [(7, 0), (9, 1)].into();
        let p = |x| [x, 0.0_f64];
        let d = labelled(
            &index,
            [
                (Some(9), p(1.0)),
                (Some(3), p(2.0)),
                (None, p(3.0)),
                (Some(7), p(4.0)),
            ],
        );
        assert_eq!(d.status, ViewStatus::Ok);
        assert_eq!(d.off_board, 2);
        let found: Vec<(usize, f64)> = d.points.iter().map(|f| (f.point, f.pixel[0])).collect();
        assert_eq!(found, [(0, 4.0), (1, 1.0)]);
    }

    #[test]
    fn a_rectangle_has_nothing_to_detect() {
        let err = Detector::new(&TargetGeometry::Rectangle {
            width: 0.2,
            height: 0.1,
        })
        .err()
        .unwrap();
        assert!(err.to_string().contains("rectangle"), "{err}");
    }
}
