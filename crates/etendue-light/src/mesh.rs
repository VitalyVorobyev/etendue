//! A mesh as the light model takes it: per connected piece, its area and its bounding box.

use std::collections::HashMap;

use nalgebra::Point3;

/// One connected piece of a mesh, in the mesh's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshPiece {
    /// Its surface area, m².
    pub area_m2: f64,
    /// Its least corner.
    pub min: [f64; 3],
    /// Its greatest corner.
    pub max: [f64; 3],
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The connected pieces of `triangles`, vertices within a micrometre joined (a mesh splits them
/// for flat normals), in a fixed order.
#[must_use]
pub fn mesh_pieces(triangles: &[[Point3<f64>; 3]]) -> Vec<MeshPiece> {
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let corners: Vec<[usize; 3]> = triangles
        .iter()
        .map(|t| {
            t.map(|p| {
                let key = [p.x, p.y, p.z].map(|v| (v * 1e6).round() as i64);
                let next = ids.len();
                *ids.entry(key).or_insert(next)
            })
        })
        .collect();
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    for t in &corners {
        let a = root(&mut parent, t[0]);
        for &v in &t[1..] {
            let b = root(&mut parent, v);
            parent[b] = a;
        }
    }
    let mut pieces: HashMap<usize, MeshPiece> = HashMap::new();
    for (t, points) in corners.iter().zip(triangles) {
        let [a, b, c] = points;
        let piece = pieces.entry(root(&mut parent, t[0])).or_insert(MeshPiece {
            area_m2: 0.0,
            min: [f64::MAX; 3],
            max: [f64::MIN; 3],
        });
        piece.area_m2 += 0.5 * (b - a).cross(&(c - a)).norm();
        for p in points {
            for k in 0..3 {
                piece.min[k] = piece.min[k].min(p[k]);
                piece.max[k] = piece.max[k].max(p[k]);
            }
        }
    }
    let mut out: Vec<MeshPiece> = pieces.into_values().collect();
    out.sort_by(|a, b| {
        let order = |p: &MeshPiece| [p.min[0], p.min[1], p.min[2], p.max[0], p.max[1], p.max[2]];
        order(a)
            .iter()
            .zip(&order(b))
            .map(|(x, y)| x.total_cmp(y))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangles_that_share_a_position_are_one_piece() {
        let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
        let pieces = mesh_pieces(&[
            [p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)],
            [p(5.0, 0.0), p(6.0, 0.0), p(5.0, 1.0)],
            [p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0)],
        ]);
        assert_eq!(pieces.len(), 2);
        assert!((pieces[0].area_m2 - 1.0).abs() < 1e-12);
        assert!((pieces[1].area_m2 - 0.5).abs() < 1e-12);
    }
}
