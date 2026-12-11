//! The target of a replay: the manifest's board drawn as etendue draws it, and where
//! calibration-rs's target frame sits in etendue's.
//!
//! calibration-rs places a board's points in its own target frame, the frame its detectors report
//! them in (`vision-calibration-detect`):
//! - chessboard: `(u·s, v·s, 0)` for the corner of grid label `(u, v)`;
//! - ChArUco: `((i + 1)·s, (j + 1)·s, 0)` for the corner of id `j·(cols − 1) + i`;
//! - ring grid: `ringgrid`'s board position, `board_xy_mm · 10⁻³`.
//!
//! Each is the print's frame: x right, y down the print, so its +Z points into the print. etendue's
//! target frame is centred on the print and faces +Z ([`etendue_synth::board`],
//! [`etendue_synth::ringgrid`]): `(x − cx, cy − y, 0)`. The two are a half turn about X and a
//! shift, `etendue = Rx(π) · calibration-rs + t`. `t` is taken from the first point and every point
//! is checked against it ([`MAPPING_TOLERANCE_M`]), so a kind whose numbering differs from the
//! print's is an error, never a silently wrong target. A PuzzleBoard is not drawn by a `board`
//! target (its layout is calib-targets' to name), so it cannot be replayed.

use anyhow::{Context, Result, bail, ensure};
use etendue_scene::TargetGeometry;
use etendue_synth::gt::BoardPoint;
use etendue_synth::ringgrid::RingPrint;
use nalgebra::{Isometry3, Point3, Quaternion, Translation3, UnitQuaternion, Vector3};
use vision_calibration_dataset::TargetSpec;

/// How far (m) any point may be from where the mapping puts it.
pub const MAPPING_TOLERANCE_M: f64 = 1e-9;

/// A board as a replay draws it.
#[derive(Clone, Debug)]
pub struct ReplayTarget {
    /// The scene target's geometry.
    pub geometry: TargetGeometry,
    /// A ring grid's print (what the scene's `prints` hold for it).
    pub print: Option<RingPrint>,
    /// Its feature points in etendue's target frame.
    pub points: Vec<BoardPoint>,
    /// The same points in calibration-rs's target frame, index-aligned.
    pub calibration_xyz: Vec<Point3<f64>>,
    /// calibration-rs's target frame in etendue's: `etendue = etendue_se3_calibration · calib`.
    pub etendue_se3_calibration: Isometry3<f64>,
}

/// A half turn about X: `(x, y, z) → (x, −y, −z)`, exactly.
fn half_turn_x() -> UnitQuaternion<f64> {
    UnitQuaternion::new_unchecked(Quaternion::new(0.0, 1.0, 0.0, 0.0))
}

/// The board `board` (a manifest's target) as a replay draws it.
///
/// # Errors
///
/// A board kind etendue does not draw (a PuzzleBoard), a ring grid `ringgrid` refuses, or a
/// numbering that does not map onto the print (module docs).
pub fn replay_target(board: &TargetSpec) -> Result<ReplayTarget> {
    let geometry = TargetGeometry::Board {
        board: board.clone(),
    };
    let print = crate::prints::ring_print(board)?;
    let (points, calibration_xyz): (Vec<BoardPoint>, Vec<Point3<f64>>) = match (board, &print) {
        (TargetSpec::Ringgrid { .. }, Some(print)) => {
            // The points do not depend on the paper's margin.
            let points = print.layout(0.0).points;
            let calib = print
                .markers
                .iter()
                .map(|m| {
                    let [x, y] = m.xy_mm.map(f64::from);
                    Point3::new(x * 1e-3, y * 1e-3, 0.0)
                })
                .collect();
            (points, calib)
        }
        (TargetSpec::Chessboard { square_size_m, .. }, _) => {
            let points = drawn(&geometry)?;
            let calib = points
                .iter()
                .map(|p| {
                    let [u, v] = p.grid.context("a chessboard corner without a grid label")?;
                    Ok(Point3::new(
                        f64::from(u) * square_size_m,
                        f64::from(v) * square_size_m,
                        0.0,
                    ))
                })
                .collect::<Result<_>>()?;
            (points, calib)
        }
        (
            TargetSpec::Charuco {
                cols,
                square_size_m,
                ..
            },
            _,
        ) => {
            let points = drawn(&geometry)?;
            let per_row = cols
                .checked_sub(1)
                .filter(|&c| c > 0)
                .context("a ChArUco board needs two columns")?;
            let calib = points
                .iter()
                .map(|p| {
                    let id = p.id.context("a ChArUco corner without an id")?;
                    Ok(Point3::new(
                        f64::from(id % per_row + 1) * square_size_m,
                        f64::from(id / per_row + 1) * square_size_m,
                        0.0,
                    ))
                })
                .collect::<Result<_>>()?;
            (points, calib)
        }
        (TargetSpec::Puzzleboard { .. }, _) => bail!(
            "a PuzzleBoard target cannot be replayed: etendue draws a `board` target only as a \
             chessboard, a ChArUco board or a ring grid"
        ),
        _ => bail!("a target kind this version of etendue does not replay"),
    };
    let etendue_se3_calibration = mapping(&points, &calibration_xyz)?;
    Ok(ReplayTarget {
        geometry,
        print,
        points,
        calibration_xyz,
        etendue_se3_calibration,
    })
}

/// The points of a calib-targets board as etendue draws it.
fn drawn(geometry: &TargetGeometry) -> Result<Vec<BoardPoint>> {
    Ok(etendue_synth::board::layout(geometry)?
        .context("the board has no layout")?
        .points)
}

/// `Rx(π)` and the shift that take `calib` onto `points`, every point checked.
fn mapping(points: &[BoardPoint], calib: &[Point3<f64>]) -> Result<Isometry3<f64>> {
    ensure!(
        points.len() == calib.len() && !points.is_empty(),
        "{} drawn points for {} of calibration-rs's",
        points.len(),
        calib.len()
    );
    let rotation = half_turn_x();
    let t: Vector3<f64> = points[0].xyz() - rotation * calib[0];
    let iso = Isometry3::from_parts(Translation3::from(t), rotation);
    for (i, (p, c)) in points.iter().zip(calib).enumerate() {
        let miss = (iso * c - p.xyz()).norm();
        ensure!(
            miss <= MAPPING_TOLERANCE_M,
            "point {i} of the board is {miss} m from where calibration-rs's frame puts it: \
             its numbering does not match the print"
        );
    }
    Ok(iso)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(board: &TargetSpec) -> ReplayTarget {
        let t = replay_target(board).unwrap();
        // The target's +Z faces away from the print's: calibration-rs's +Z is etendue's −Z.
        let z = t.etendue_se3_calibration * Vector3::z();
        assert_eq!(z, -Vector3::z());
        for (p, c) in t.points.iter().zip(&t.calibration_xyz) {
            assert!((t.etendue_se3_calibration * c - p.xyz()).norm() <= MAPPING_TOLERANCE_M);
        }
        t
    }

    #[test]
    fn a_chessboard_maps_from_its_first_corner() {
        let t = check(&TargetSpec::chessboard(6, 9, 0.025));
        // Grid (0, 0) is the print's top-left corner, at −X/+Y.
        assert_eq!(t.calibration_xyz[0], Point3::origin());
        let p = t.points[0].position_m;
        assert!(p[0] < 0.0 && p[1] > 0.0);
        assert_eq!(t.etendue_se3_calibration.translation.vector.x, p[0]);
    }

    #[test]
    fn a_charuco_board_and_ring_grids_map_exactly() {
        check(&TargetSpec::charuco(5, 7, 0.03, 0.022, "DICT_4X4_50"));
        // The six-camera tilted rig's two grids' shapes (coded hex; plain rect with dots).
        check(&TargetSpec::ringgrid(0.004, 9, 7, 0.0024, 0.0016, 0.000575));
        let plain: TargetSpec = serde_json::from_value(serde_json::json!({
            "kind": "ringgrid", "pitch_m": 0.00338, "rows": 9, "long_row_cols": 8,
            "marker_outer_radius_m": 0.001352, "marker_inner_radius_m": 0.000676,
            "lattice": "rect", "coding": {"plain": {"origin_dots": true}}
        }))
        .unwrap();
        let t = check(&plain);
        assert!(t.print.is_some());
    }

    #[test]
    fn a_puzzleboard_is_refused() {
        let e = replay_target(&TargetSpec::puzzleboard("a4", 0.01)).unwrap_err();
        assert!(e.to_string().contains("PuzzleBoard"), "{e}");
    }
}
