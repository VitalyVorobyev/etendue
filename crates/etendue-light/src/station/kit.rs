//! What stands in an enclosure, from the scene's meshes: a connected piece whose top lies at or
//! below the cameras and whose footprint is round or square is a disc (its top) and an absorber
//! (its sides); any other piece, and the robots, are absorbers of their area. A piece wholly
//! outside the enclosure (a machine's base under the cell's floor) meets none of its light.

use std::f64::consts::PI;

use etendue_scene::SceneSpec;
use nalgebra::{Isometry3, Point3, Vector3};

use super::Meshes;
use crate::cell::{Absorber, Cell, Disc, Enclosure};
use crate::mesh::MeshPiece;

/// The reflectance of a part that states none: the renderer's grey.
const PART_REFLECTANCE: f64 = 0.5;

/// How far above the cameras a piece's top may lie and still be a disc under the target, metres.
const DISC_TOP_M: f64 = 0.05;

/// The corners of `piece`'s bounding box at `pose`, as the bounding box of their images.
fn bounds(piece: &MeshPiece, pose: &Isometry3<f64>) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for c in 0..8 {
        let pick = |axis: usize| {
            if c >> axis & 1 == 0 {
                piece.min[axis]
            } else {
                piece.max[axis]
            }
        };
        let p = pose * Point3::new(pick(0), pick(1), pick(2));
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (lo, hi)
}

/// Whether `piece` at `pose` reaches into `enclosure`'s box (its origin is its floor's centre).
fn reaches_into(enclosure: &Enclosure, piece: &MeshPiece, pose: &Isometry3<f64>) -> bool {
    let (lo, hi) = bounds(piece, &(enclosure.world_se3_box.inverse() * pose));
    let [w, d, h] = enclosure.cavity.size_m;
    lo[0] < 0.5 * w
        && hi[0] > -0.5 * w
        && lo[1] < 0.5 * d
        && hi[1] > -0.5 * d
        && lo[2] < h
        && hi[2] > 0.0
}

fn add_part(
    cell: &mut Cell,
    reflectance: f64,
    pose: &Isometry3<f64>,
    pieces: &[MeshPiece],
    cameras_z: f64,
) {
    let upright = (pose.rotation * Vector3::z()).z > 0.999;
    for piece in pieces {
        if cell
            .enclosure
            .as_ref()
            .is_some_and(|e| !reaches_into(e, piece, pose))
        {
            continue;
        }
        let (lo, hi) = bounds(piece, pose);
        let (wx, wy) = (hi[0] - lo[0], hi[1] - lo[1]);
        let round = wx.max(wy) <= 1.5 * wx.min(wy).max(1e-9);
        let mut area_m2 = piece.area_m2;
        if round && upright && hi[2] - cameras_z <= DISC_TOP_M {
            let radius_m = 0.25 * (wx + wy);
            cell.discs.push(Disc {
                centre: Point3::new(0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), hi[2]),
                radius_m,
                reflectance,
            });
            area_m2 = (area_m2 - 2.0 * PI * radius_m * radius_m).max(0.0);
        }
        if area_m2 > 0.0 {
            cell.absorbers.push(Absorber {
                area_m2,
                reflectance,
            });
        }
    }
}

/// Put `scene`'s parts and robots in `cell`; `pose` gives each part's pose, `cameras_z` the
/// cameras' height. Returns what was left out.
pub(super) fn add(
    cell: &mut Cell,
    scene: &SceneSpec,
    meshes: &Meshes,
    pose: &dyn Fn(&str) -> Option<Isometry3<f64>>,
    cameras_z: f64,
) -> Vec<String> {
    let mut notes = Vec::new();
    for part in &scene.parts {
        match (meshes.parts.get(&part.id), pose(&part.id)) {
            (Some(pieces), Some(at)) => {
                let rho = part.reflectance.unwrap_or(PART_REFLECTANCE);
                add_part(cell, rho, &at, pieces, cameras_z);
            }
            _ => notes.push(format!(
                "part `{}` is left out: its mesh is missing",
                part.id
            )),
        }
    }
    for robot in &scene.robots {
        match (robot.reflectance, meshes.robots.get(&robot.id)) {
            (Some(reflectance), Some(&area_m2)) if area_m2 > 0.0 => cell.absorbers.push(Absorber {
                area_m2,
                reflectance,
            }),
            (None, _) => notes.push(format!(
                "robot `{}` is left out of the walls' light: it has no reflectance",
                robot.id
            )),
            _ => notes.push(format!(
                "robot `{}` is left out of the walls' light: its meshes are missing",
                robot.id
            )),
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use etendue_core::radiometry::radiosity::BoxCavity;

    use super::*;

    #[test]
    fn a_base_under_the_floor_is_not_in_the_cell() {
        let mut cell = Cell {
            enclosure: Some(Enclosure {
                world_se3_box: Isometry3::translation(0.0, 0.0, -0.3),
                cavity: BoxCavity::new([1.0; 3], [Some(0.9); 6]),
            }),
            ..Cell::default()
        };
        let slab = |z: f64| MeshPiece {
            area_m2: 0.1,
            min: [-0.1, -0.1, z],
            max: [0.1, 0.1, z + 0.1],
        };
        let at = Isometry3::identity();
        add_part(&mut cell, 0.5, &at, &[slab(-0.45), slab(-0.2)], 0.0);
        assert_eq!(cell.discs.len(), 1);
        assert!((cell.discs[0].centre.z + 0.1).abs() < 1e-12);
    }
}
