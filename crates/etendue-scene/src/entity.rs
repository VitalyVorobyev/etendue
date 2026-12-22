//! Placeable scene entities: rigs, cameras, lasers, targets, and parts.
//!
//! Every entity carries a unique `id`, a `parent` frame, and
//! `parent_se3_self` (maps entity-local coordinates into the parent frame).
//! Local-frame conventions match `etendue-core`:
//!
//! - **Camera**: calibration-rs/OpenCV — +Z forward, +X right, +Y down.
//! - **Laser**: the fan lies in the local `x = 0` plane and opens
//!   symmetrically about local +Z.
//! - **Target**: the surface is the local `z = 0` plane with its outward
//!   normal along local +Z.

use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraParams;

use crate::optics::OpticsSpec;
use crate::surface::SurfaceSpec;

use crate::film::PolariserSpec;
use crate::frame::FrameRef;

/// A rigid mount that groups cameras (and optionally lasers). Cameras attach
/// to it with `parent_se3_self = rig_se3_cam`, the direction of calibration-rs
/// `DeviceSpec` `rig_se3_cam`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct RigSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame (e.g. `"world"` or `"<robot>/tool0"` for eye-in-hand).
    pub parent: FrameRef,
    /// Pose of the rig in its parent (maps rig → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// The layout its cameras and lasers were made from, kept so it can be
    /// edited again (`RigLayout::expand`). The cameras and lasers are the
    /// source of truth; this is not checked against them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<crate::rig::RigLayout>,
}

/// A camera. Its projection model is a calibration-rs [`CameraParams`] —
/// the same type calibration-rs calibrates and exports.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CameraSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame (usually a rig).
    pub parent: FrameRef,
    /// Pose of the camera in its parent (maps camera → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// Projection / distortion / sensor / intrinsics. With [`optics`](Self::optics), the
    /// focal lengths, skew and sensor tilt are the equivalent pinhole the optics give.
    pub params: CameraParams,
    /// Image size in pixels, `[width, height]`.
    pub resolution: [u32; 2],
    /// The camera's physical optics, if it has them: then its frame is its body's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optics: Option<OpticsSpec>,
    /// A polarising film in front of the lens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub film: Option<PolariserSpec>,
}

/// A line laser: a flat fan with a Gaussian-beam cross-section (the
/// `etendue-core` `LaserEntity` parameters).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LaserSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame.
    pub parent: FrameRef,
    /// Pose of the laser in its parent (maps laser → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// Fan half-angle in radians, in `(0, π/2)`.
    pub fan_half_angle: f64,
    /// Fan radius, in metres: how far the fan reaches from the laser, the
    /// same along every ray.
    pub fan_length: f64,
    /// Emission wavelength in nanometres.
    pub wavelength_nm: f64,
    /// Beam-waist `1/e²` radius, in metres.
    pub beam_waist_m: f64,
    /// Distance from the laser origin to the waist along each ray, metres:
    /// where a focusable laser is focused. Absent, the waist is at the laser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waist_distance_m: Option<f64>,
    /// Optical power in watts, as the camera responds to it (its spectral
    /// response at the wavelength folded in), spread evenly over the fan's
    /// angle. Only laser images use it; absent, they take etendue-synth's
    /// default (0.5 mW).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
    /// The camera that images this laser's line, in a rig with one laser
    /// per camera: its laser images and laser-plane calibration use this
    /// laser only. Lasers that name cameras must name different ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
}

/// What a planar target is housed in: a plate, or the e-paper reader that displays it.
///
/// It is for the studio: the body drawn around the target and the check that the pattern fits
/// the display. The ground truth, the render and the calibration do not read it. The readers'
/// dimensions live with the studio (`scene/einkDevices.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TargetHousing {
    /// A machined plate (as when the field is absent).
    Plate,
    /// PocketBook InkPad Lite, 9.7" e-paper.
    PocketbookInkpadLite,
    /// PocketBook InkPad 4, 7.8" e-paper.
    PocketbookInkpad4,
    /// PocketBook Era, 7.0" e-paper.
    PocketbookEra,
    /// PocketBook Verse Pro, 6.0" e-paper.
    PocketbookVersePro,
}

/// A target surface.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TargetSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame (`"world"`, a fixture, or `"<robot>/tool0"` for
    /// eye-to-hand).
    pub parent: FrameRef,
    /// Pose of the target in its parent (maps target → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// What the target is.
    pub geometry: TargetGeometry,
    /// How its surface reflects light, and its cover. Absent, renders draw it with fixed ink
    /// and paper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceSpec>,
    /// What the target is housed in (the studio's drawing of it; nothing else reads it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub housing: Option<TargetHousing>,
    /// The pixel display that shows the pattern (an e-paper reader): renders then draw the
    /// pattern as the display's pixels show it. Absent, the pattern is drawn exactly, as printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<TargetDisplay>,
}

/// A one-bit pixel display under a planar target's pattern.
///
/// The display's grid is centred on the target frame's origin with its pixels along the frame's
/// x and y. A pixel is ink when its centre lies in the pattern's ink, paper otherwise: a ring's
/// edge becomes a staircase of the pixel pitch. The ground truth keeps the pattern's own points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct TargetDisplay {
    /// Pixel pitch, metres, `> 0`.
    pub pixel_pitch_m: f64,
    /// Pixels along the target frame's x and y; the pattern's ink must lie within them.
    pub resolution_px: [u32; 2],
}

/// Target geometry, tagged on `type`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TargetGeometry {
    /// A calibration board, described in the calibration-rs dataset
    /// vocabulary (the same `TargetSpec` a synthetic `DatasetSpec` emits).
    /// The board is centred on the local origin in the `z = 0` plane, facing
    /// +Z. The in-plane mapping from board (feature) coordinates to the
    /// target frame is defined once, by `etendue-synth`: the printed board
    /// reads correctly from +Z, its top edge at +Y.
    Board {
        /// Board layout (`kind`-tagged: chessboard, charuco, puzzleboard,
        /// ringgrid).
        board: vision_calibration_dataset::TargetSpec,
    },
    /// A target as calib-targets prints it — chessboard, ChArUco, marker
    /// board, PuzzleBoard, or the PuzzlePole cylinder — with its print
    /// parameters (millimetres). Unlike `board`, every kind is drawn,
    /// ground-truthed and detected; only those calibration-rs takes go into
    /// a calibration dataset.
    Printed {
        /// The print.
        target: crate::printed::PrintedTarget,
    },
    /// A plain rectangle centred on the local origin in the `z = 0` plane
    /// (the `etendue-core` `TargetEntity`).
    Rectangle {
        /// Extent along local X, in metres.
        width: f64,
        /// Extent along local Y, in metres.
        height: f64,
    },
}

impl TargetGeometry {
    /// Overall extent `[x, y]` of the target surface in metres, centred on
    /// the local origin: the printed area of a board, or a rectangle's size.
    /// Viewers use it to draw the target.
    ///
    /// For a board, columns run along local X and rows along local Y. The
    /// extent is the board's pattern area (squares, or ring markers with
    /// their outer radius), without any margin:
    ///
    /// - chessboard: `(cols + 1) × (rows + 1)` squares (the counts are
    ///   interior corners);
    /// - ChArUco: `cols × rows` squares;
    /// - ring grid: marker centres on its lattice plus the outermost ink on
    ///   every side (the outer radius, and half the ring width on a coded
    ///   grid, whose rings are stroked on their radii), as the `ringgrid`
    ///   crate lays it out: on a hex lattice the centres are `pitch·√3` apart
    ///   in a row and `1.5·pitch` between rows; on a rect lattice `pitch`
    ///   apart both ways. The ringgrid crate prints no paper around its
    ///   markers; etendue draws a ring grid on paper half a pitch wider on
    ///   every side, so the extent includes that margin (a covered ring grid's
    ///   paper and cover may be wider still, three cover thicknesses).
    ///
    /// Returns `None` for a `board` puzzleboard, whose size depends on a
    /// named calib-targets layout this crate does not know, and for a
    /// printed PuzzlePole, which is not planar.
    #[must_use]
    pub fn extent_m(&self) -> Option<[f64; 2]> {
        use vision_calibration_dataset::{
            RinggridCodingSpec as Coding, RinggridLatticeSpec as Lattice, TargetSpec as Board,
        };
        match self {
            Self::Rectangle { width, height } => Some([*width, *height]),
            Self::Printed { target } => target.extent_m(),
            Self::Board { board } => match board {
                Board::Chessboard {
                    rows,
                    cols,
                    square_size_m,
                    ..
                } => Some([
                    f64::from(cols + 1) * square_size_m,
                    f64::from(rows + 1) * square_size_m,
                ]),
                Board::Charuco {
                    rows,
                    cols,
                    square_size_m,
                    ..
                } => Some([
                    f64::from(*cols) * square_size_m,
                    f64::from(*rows) * square_size_m,
                ]),
                Board::Ringgrid {
                    pitch_m,
                    rows,
                    long_row_cols,
                    marker_outer_radius_m,
                    marker_ring_width_m,
                    lattice,
                    coding,
                    ..
                } => {
                    let (col_step, row_step) = match lattice {
                        Lattice::Hex => (pitch_m * 3f64.sqrt(), 1.5 * pitch_m),
                        Lattice::Rect => (*pitch_m, *pitch_m),
                        // A lattice this crate does not know yet.
                        _ => return None,
                    };
                    let ink = match coding {
                        Coding::Coded => marker_outer_radius_m + 0.5 * marker_ring_width_m,
                        Coding::Plain { .. } => *marker_outer_radius_m,
                        _ => return None,
                    };
                    // Half a pitch of paper on every side.
                    Some([
                        f64::from(long_row_cols.saturating_sub(1)) * col_step + 2.0 * ink + pitch_m,
                        f64::from(rows.saturating_sub(1)) * row_step + 2.0 * ink + pitch_m,
                    ])
                }
                // A puzzleboard, or a board kind this crate does not know yet.
                _ => None,
            },
        }
    }
}

/// A passive rigid part rendered from a mesh (a fixture, a workpiece).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PartSpec {
    /// Unique id.
    pub id: String,
    /// Parent frame.
    pub parent: FrameRef,
    /// Pose of the part in its parent (maps part → parent).
    #[cfg_attr(
        feature = "schemars",
        schemars(with = "vision_calibration_core::Iso3Schema")
    )]
    pub parent_se3_self: Isometry3<f64>,
    /// Mesh file (glTF binary), path relative to the scene file. Vertices
    /// are in the part frame, metres.
    pub mesh: String,
    /// Diffuse reflectance of its surface, in `[0, 1)`: the part renders as a Lambertian
    /// surface of it. Absent, the renderer's grey mesh material (as before the field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflectance: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use vision_calibration_dataset::TargetSpec as Board;

    fn board(board: Board) -> TargetGeometry {
        TargetGeometry::Board { board }
    }

    #[test]
    fn extents_follow_each_board_kind() {
        let s = 0.025;
        assert_eq!(
            board(Board::chessboard(6, 9, s)).extent_m(),
            Some([10.0 * s, 7.0 * s])
        );
        assert_eq!(
            board(Board::charuco(5, 7, s, 0.018, "DICT_4X4_50")).extent_m(),
            Some([7.0 * s, 5.0 * s])
        );
        // Coded: the rings are stroked 1 mm wide on their radii, 0.5 mm beyond the outer one;
        // then half a pitch (5 mm) of paper on every side.
        let [w, h] = board(Board::ringgrid(0.01, 3, 4, 0.004, 0.002, 0.001))
            .extent_m()
            .unwrap();
        assert!((w - (0.03 * 3f64.sqrt() + 0.019)).abs() < 1e-15);
        assert!((h - (0.03 + 0.019)).abs() < 1e-15);
        let [w, h] = board(Board::ringgrid_rect(0.01, 3, 4, 0.004, 0.002, 0.001))
            .extent_m()
            .unwrap();
        assert!((w - 0.049).abs() < 1e-15);
        assert!((h - 0.039).abs() < 1e-15);
        let plain = Board::ringgrid_plain(
            vision_calibration_dataset::RinggridLatticeSpec::Rect,
            0.01,
            3,
            4,
            0.004,
            0.002,
        );
        let [w, h] = board(plain).extent_m().unwrap();
        assert!((w - 0.048).abs() < 1e-15 && (h - 0.038).abs() < 1e-15);
        assert_eq!(
            board(Board::puzzleboard("puzzle_130x130", 0.01)).extent_m(),
            None
        );
        assert_eq!(
            TargetGeometry::Rectangle {
                width: 0.3,
                height: 0.2
            }
            .extent_m(),
            Some([0.3, 0.2])
        );
    }
}
