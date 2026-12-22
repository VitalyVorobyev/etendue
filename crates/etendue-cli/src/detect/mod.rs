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
//! - ring grid (a `board` target): calibration-rs's ring-grid detector the same way, its markers
//!   matched to the points of ringgrid's own print (`crate::prints`) by marker id, a plain
//!   grid's by lattice cell. Their centres are ellipse centres by default, or calibration-rs's
//!   photometric fit ([`RingCentres`]).
//! - marker board, PuzzlePole: calibration-rs has no detector for them, so
//!   calib-targets' own, at the version calibration-rs resolves (the marker
//!   board's grid placed by its three circles and matched by grid label, the
//!   pole's corners by pole id). A ChArUco board printed with a marker border
//!   other than 1 bit, which calibration-rs's target cannot state, likewise goes
//!   to calib-targets' ChArUco detector (`detect/charuco.rs`).
//!
//! Every kind takes the same corner settings ([`Corners`]): calibration-rs's
//! `[detector.chess_corners]` for its detectors, calib-targets' corner pass for the
//! other two. By default a chessboard's and a PuzzleBoard's corners are placed by
//! the saddle-point refiner, the other kinds' by the Radon locator (ChESS finds,
//! Radon places).
//!
//! The analytic ground truth is used **only to check** the labels: every
//! labelled corner must lie within [`MATCH_PX`] of its own point's analytic
//! pixel and nearer to it than to any other. Mismatches are reported, never
//! corrected, so the loop calibrates from exactly what the detector says. A
//! label that names no point of the target (a corner the detector places off
//! the board) cannot be a feature; it is counted as `off_board`.

mod charuco;
mod chessboard;
mod features;
mod front;
pub mod laser;
mod marker;
mod pole;
mod through;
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
pub use front::Corners;
pub use through::{Lens, redetect};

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
    /// calib-targets' ChArUco detector, for a marker border calibration-rs cannot state.
    Charuco(Box<charuco::Charuco>),
}

/// How a ring grid's marker centres are estimated (calibration-rs's
/// `[detector.ringgrid] center_method`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RingCentres {
    /// The centre of the fitted ellipses, calibration-rs's default.
    #[default]
    Ellipse,
    /// calibration-rs's photometric fit of each marker's image.
    Photometric,
}

impl RingCentres {
    /// calibration-rs's name of the method.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ellipse => "ellipse",
            Self::Photometric => "photometric",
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
    /// kind's default, [`Corners::default_for`]) and a ring grid's centres as ellipses.
    ///
    /// # Errors
    ///
    /// As [`Self::with_options`].
    pub fn with_corners(geometry: &TargetGeometry, corners: Option<Corners>) -> Result<Self> {
        Self::with_options(geometry, corners, RingCentres::default())
    }

    /// [`Self::with_corners`], estimating a ring grid's marker centres as `ring_centres` says
    /// (other kinds have none).
    ///
    /// # Errors
    ///
    /// If the target has nothing to detect (a plain rectangle), is not one calib-targets or
    /// ringgrid prints (a `board` PuzzleBoard named by layout), or the detector rejects it or
    /// the corner setting.
    pub fn with_options(
        geometry: &TargetGeometry,
        corners: Option<Corners>,
        ring_centres: RingCentres,
    ) -> Result<Self> {
        Self::build(geometry, corners, |kind| {
            let corners = corners.unwrap_or_else(|| Corners::default_for(kind));
            unified::preset(kind, corners, ring_centres)
        })
    }

    /// The detector for a scene target with calibration-rs's `[detector]` section given whole:
    /// what it leaves out is calibration-rs's default, not etendue's choice for the kind.
    /// [`Self::settings`] gives the section a detector runs with, to start from.
    ///
    /// A target calibration-rs has no detector for (a marker board, a PuzzlePole, a ChArUco
    /// board with another marker border) takes the sections that name one of the [`Corners`].
    ///
    /// # Errors
    ///
    /// As [`Self::with_options`], and if a setting is unknown, or not one the target's detector
    /// takes.
    pub fn with_settings(geometry: &TargetGeometry, section: &serde_json::Value) -> Result<Self> {
        let corners = if unified::manifest_target(geometry).is_some() {
            None
        } else {
            Some(Corners::from_section(section)?)
        };
        Self::build(geometry, corners, |_| section.clone())
    }

    /// The detector for `geometry`: calibration-rs's with the `[detector]` section `section`
    /// gives for the kind, calib-targets' with `corners` (`None`: the kind's default).
    fn build(
        geometry: &TargetGeometry,
        corners: Option<Corners>,
        section: impl Fn(&str) -> serde_json::Value,
    ) -> Result<Self> {
        if matches!(geometry, TargetGeometry::Rectangle { .. }) {
            return Err(anyhow!(
                "the target is a plain rectangle: it has no features to detect"
            ));
        }
        let unsupported = || {
            anyhow!(
                "the target is not one calib-targets or ringgrid prints, so etendue detect has \
                 no detector for it"
            )
        };
        if let Some((kind, target)) = unified::manifest_target(geometry) {
            let layout = match geometry {
                TargetGeometry::Board {
                    board: board @ vision_calibration_dataset::TargetSpec::Ringgrid { .. },
                } => crate::prints::ring_print(board)?
                    .ok_or_else(unsupported)?
                    .layout(0.0),
                _ => etendue_synth::board::layout(geometry)?.ok_or_else(unsupported)?,
            };
            let points = layout.points.clone();
            let detector = unified::Calibration::new(kind, target, layout, &section(kind))?;
            return Ok(Self {
                kind,
                points,
                backend: Backend::Calibration(Box::new(detector)),
            });
        }
        let spec = etendue_synth::board::printable(geometry)?.ok_or_else(unsupported)?;
        let layout = etendue_synth::board::layout(geometry)?.ok_or_else(unsupported)?;
        let points = layout.points.clone();
        let (kind, backend) = {
            let corners = |kind| corners.unwrap_or_else(|| Corners::default_for(kind));
            match &spec {
                TargetSpec::MarkerBoard(s) => (
                    "marker_board",
                    Backend::MarkerBoard(Box::new(marker::MarkerBoard::new(
                        s,
                        &points,
                        corners("marker_board"),
                    )?)),
                ),
                TargetSpec::Charuco(s) => (
                    "charuco",
                    Backend::Charuco(Box::new(charuco::Charuco::new(
                        s,
                        &points,
                        corners("charuco"),
                    )?)),
                ),
                TargetSpec::PuzzlePole(s) => (
                    "puzzlepole",
                    Backend::PuzzlePole(Box::new(pole::PuzzlePole::new(
                        s,
                        &points,
                        corners("puzzlepole"),
                    )?)),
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
                let labels = match self.kind {
                    "chessboard" => "rotation by square colour",
                    "ringgrid" => {
                        "matched by marker id, or by lattice cell where a marker has none"
                    }
                    _ => "matched by id",
                };
                format!(
                    "vision-calibration-detect {} (the dataset runner's detector), [detector] {}, \
                     {labels}",
                    crate::calibrate::CALIBRATION_RS,
                    d.detector_json()
                )
            }
            Backend::MarkerBoard(d) => format!(
                "calib-targets {CALIB_TARGETS} marker board detector, corners {}, matched by grid \
                 label",
                d.corners().name()
            ),
            Backend::PuzzlePole(d) => format!(
                "calib-targets {CALIB_TARGETS} PuzzlePole detector, corners {}, matched by pole id",
                d.corners().name()
            ),
            Backend::Charuco(d) => format!(
                "calib-targets {CALIB_TARGETS} ChArUco detector (a marker border calibration-rs's \
                 target cannot state), corners {}, matched by id",
                d.corners().name()
            ),
        }
    }

    /// calibration-rs's `[detector]` section, for the targets its detector reads (`None` for
    /// calib-targets' detectors): `features.json`'s `detector_settings`. [`Self::with_settings`]
    /// takes it back.
    #[must_use]
    pub fn settings(&self) -> Option<serde_json::Value> {
        match &self.backend {
            Backend::Calibration(d) => Some(d.detector_value()),
            _ => None,
        }
    }

    /// Detect and label a ring grid in the image file `image` through `lens` (a calibrated
    /// camera, in the detectors' pixel convention), as calibration-rs's distortion-aware pass
    /// does. Pixels are in the detectors' convention.
    ///
    /// # Errors
    ///
    /// The target is not a ring grid detected by calibration-rs, or calibration-rs builds no
    /// lens model from `lens`.
    pub fn detect_through(
        &self,
        image: &Path,
        lens: &vision_calibration_core::CameraParams,
    ) -> Result<Detection> {
        match &self.backend {
            Backend::Calibration(d) => d.detect_through(image, lens),
            _ => Err(anyhow!(
                "the distortion-aware pass detects ring grids only (calibration-rs's \
                 `detector.ringgrid.distortion_aware`)"
            )),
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
            Backend::Charuco(d) => d.detect(&image),
        }
    }
}

/// What etendue detects a target with when nothing else is asked ([`Detector::new`]).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefaultSettings {
    /// The target's kind.
    pub kind: String,
    /// The `[detector]` section, which [`Detector::with_settings`] takes back.
    pub settings: serde_json::Value,
    /// The detector takes only how corners are found and placed (one of the [`Corners`]), not
    /// the thresholds: calibration-rs has no detector for the target.
    pub corners_only: bool,
    /// The corner response threshold when the section gives none, under each strategy.
    pub thresholds: DefaultThresholds,
}

/// The corner detectors' own response thresholds.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct DefaultThresholds {
    /// ChESS: an absolute response.
    pub chess: f32,
    /// Radon: a share of the frame's strongest response.
    pub radon: f32,
}

/// The settings [`Detector::new`] gives a scene target.
///
/// # Errors
///
/// As [`Detector::new`].
pub fn default_settings(geometry: &TargetGeometry) -> Result<DefaultSettings> {
    let detector = Detector::new(geometry)?;
    let kind = detector.kind();
    Ok(DefaultSettings {
        kind: kind.to_owned(),
        settings: unified::preset(kind, Corners::default_for(kind), RingCentres::default()),
        corners_only: unified::manifest_target(geometry).is_none(),
        thresholds: front::default_thresholds(),
    })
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

/// The features of `view` (`gt.json`'s), `found` in the detectors' pixel convention shifted by
/// `offset` into the dataset's and checked against the view's analytic pixels (of a target with
/// `points` points).
fn checked(
    view: &etendue_synth::dataset::GtView,
    mut found: Detection,
    offset: f64,
    points: usize,
) -> FeatureView {
    for p in &mut found.points {
        p.pixel = [p.pixel[0] + offset, p.pixel[1] + offset];
    }
    // A point on the far side of a pole projects among the near
    // side's: only points facing the camera can be what it saw.
    let mut truth = vec![None; points];
    for p in &view.points {
        if p.occluded != Some(Occlusion::BackFacing) {
            truth[p.point] = p.pixel;
        }
    }
    let mut check = check(&found.points, &truth);
    check.off_board = found.off_board;
    FeatureView {
        camera: view.camera.clone(),
        image: view.image.clone(),
        status: found.status,
        reason: found.reason,
        points: found.points,
        check,
    }
}

/// The laser-stripe file [`run`] writes next to `features.json`.
pub const LASER_FEATURES: &str = "laser_features.json";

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
pub fn run(dir: &Path, ctl: &Control) -> Result<Features> {
    run_with(dir, None, ctl)
}

/// [`run`], finding corners as `corners` says (`None`: the target kind's default).
///
/// # Errors
///
/// As [`run`].
pub fn run_with(dir: &Path, corners: Option<Corners>, ctl: &Control) -> Result<Features> {
    run_with_options(dir, corners, RingCentres::default(), ctl)
}

/// [`run_with`], estimating a ring grid's marker centres as `ring_centres` says.
///
/// # Errors
///
/// As [`run`].
pub fn run_with_options(
    dir: &Path,
    corners: Option<Corners>,
    ring_centres: RingCentres,
    ctl: &Control,
) -> Result<Features> {
    run_detector(dir, ctl, |target| {
        Detector::with_options(target, corners, ring_centres)
    })
}

/// [`run`] with calibration-rs's `[detector]` section given whole ([`Detector::with_settings`]).
///
/// # Errors
///
/// As [`run`], and if the target's detector does not take the settings.
pub fn run_with_settings(
    dir: &Path,
    section: &serde_json::Value,
    ctl: &Control,
) -> Result<Features> {
    run_detector(dir, ctl, |target| Detector::with_settings(target, section))
}

fn run_detector(
    dir: &Path,
    ctl: &Control,
    detector: impl FnOnce(&TargetGeometry) -> Result<Detector>,
) -> Result<Features> {
    let path = dir.join("gt.json");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let gt: GroundTruth = serde_json::from_str(&text).context("parsing gt.json")?;
    let detector = detector(&dataset_target(dir, &gt)?)?;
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
            let found = detector.detect(&image.data, image.width as usize, image.height as usize);
            views.push(checked(view, found, offset, gt.target.points.len()));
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
        detector_settings: detector.settings(),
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

    fn printed(target: serde_json::Value) -> TargetGeometry {
        TargetGeometry::Printed {
            target: serde_json::from_value(target).unwrap(),
        }
    }

    #[test]
    fn a_detector_takes_back_its_settings_and_refuses_what_it_does_not_read() {
        use serde_json::json;
        let chessboard = printed(json!({
            "kind": "chessboard", "inner_rows": 6, "inner_cols": 9, "square_size_mm": 25.0
        }));
        let ringgrid = TargetGeometry::Board {
            board: vision_calibration_dataset::TargetSpec::ringgrid(
                0.008, 6, 8, 0.0048, 0.0032, 0.001_152,
            ),
        };
        for geometry in [&chessboard, &ringgrid] {
            let preset = Detector::new(geometry).unwrap();
            let default = default_settings(geometry).unwrap();
            assert!(!default.corners_only);
            let section = preset.settings().unwrap();
            assert_eq!(section, default.settings);
            let again = Detector::with_settings(geometry, &section).unwrap();
            assert_eq!(again.describe(), preset.describe());
        }
        let set = json!({ "ringgrid": { "center_method": "photometric", "min_confidence": 0.17 } });
        let detector = Detector::with_settings(&ringgrid, &set).unwrap();
        assert_eq!(detector.settings().unwrap(), set);
        let set =
            json!({ "chess_corners": { "threshold_value": 20.0, "min_corner_strength": 0.0 } });
        let detector = Detector::with_settings(&chessboard, &set).unwrap();
        assert_eq!(detector.settings().unwrap(), set);
        let misspelt = json!({ "chess_corners": { "treshold_value": 20.0 } });
        let err = Detector::with_settings(&chessboard, &misspelt)
            .err()
            .unwrap();
        assert!(format!("{err:#}").contains("treshold_value"), "{err:#}");
    }

    #[test]
    fn a_target_without_a_calibration_rs_detector_takes_the_corner_settings_only() {
        use serde_json::json;
        // A marker border of 2 bits: calibration-rs's ChArUco target cannot state it.
        let board = printed(json!({
            "kind": "charuco", "rows": 7, "cols": 5, "square_size_mm": 20.0,
            "marker_size_rel": 0.7, "dictionary": "DICT_4X4_50", "border_bits": 2
        }));
        let default = default_settings(&board).unwrap();
        assert!(default.corners_only);
        Detector::with_settings(&board, &default.settings).unwrap();
        let radon = json!({ "chess_corners": { "strategy": "radon" } });
        let detector = Detector::with_settings(&board, &radon).unwrap();
        assert!(
            detector.describe().contains("corners radon"),
            "{}",
            detector.describe()
        );
        let threshold = json!({ "chess_corners": { "threshold_value": 20.0 } });
        let err = Detector::with_settings(&board, &threshold).err().unwrap();
        assert!(err.to_string().contains("takes only how corners"), "{err}");
    }
}
