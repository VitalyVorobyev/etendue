//! A bounding-volume hierarchy over a triangle mesh, for "does this segment cross the mesh?"
//!
//! Built once per mesh by median splits along the longest axis of the triangles' centroids
//! (leaves of at most [`LEAF`] triangles); queried with a slab test per box and Möller–Trumbore
//! per triangle, both faces of a triangle blocking. Only `+ − × ÷` and comparisons: the same
//! answer natively and in wasm. The split keys are totally ordered (centroid, then index), so the
//! tree does not depend on the selection algorithm.

use nalgebra::{Point3, Vector3};

/// Most triangles in a leaf.
const LEAF: usize = 4;
/// Every box is grown by this much (metres), so a triangle on a box's face is inside it whatever
/// the rounding of the slab test.
const PAD_M: f64 = 1e-9;

#[derive(Clone, Debug)]
struct Triangle {
    a: Vector3<f64>,
    e1: Vector3<f64>,
    e2: Vector3<f64>,
}

#[derive(Clone, Debug)]
struct Node {
    min: Vector3<f64>,
    max: Vector3<f64>,
    /// A leaf: `first..first + count` of the triangles; an inner node: `count == 0`, children at
    /// `first` and `first + 1`.
    first: u32,
    count: u32,
}

/// A triangle mesh's hierarchy (in the mesh's own frame).
#[derive(Clone, Debug, Default)]
pub(crate) struct Bvh {
    triangles: Vec<Triangle>,
    nodes: Vec<Node>,
}

impl Bvh {
    /// The hierarchy of `triangles`. Degenerate triangles (zero area) are dropped: no segment
    /// crosses them.
    pub(crate) fn new(triangles: &[[Point3<f64>; 3]]) -> Self {
        let mut tris: Vec<Triangle> = triangles
            .iter()
            .map(|[a, b, c]| Triangle {
                a: a.coords,
                e1: b - a,
                e2: c - a,
            })
            .filter(|t| t.e1.cross(&t.e2) != Vector3::zeros())
            .collect();
        if tris.is_empty() {
            return Self::default();
        }
        let centroids: Vec<Vector3<f64>> = tris.iter().map(|t| t.a + (t.e1 + t.e2) / 3.0).collect();
        let mut order: Vec<u32> = (0..tris.len() as u32).collect();
        let mut nodes = vec![Node {
            min: Vector3::zeros(),
            max: Vector3::zeros(),
            first: 0,
            count: 0,
        }];
        // (node, range of `order`)
        let mut stack = vec![(0usize, 0usize, order.len())];
        while let Some((n, lo, hi)) = stack.pop() {
            let (min, max) = bounds(&tris, &order[lo..hi]);
            nodes[n].min = min;
            nodes[n].max = max;
            if hi - lo <= LEAF {
                nodes[n].first = lo as u32;
                nodes[n].count = (hi - lo) as u32;
                continue;
            }
            let (cmin, cmax) = order[lo..hi].iter().fold(
                (
                    Vector3::repeat(f64::INFINITY),
                    Vector3::repeat(f64::NEG_INFINITY),
                ),
                |(lo, hi), &i| {
                    let c = centroids[i as usize];
                    (lo.inf(&c), hi.sup(&c))
                },
            );
            let extent = cmax - cmin;
            let axis = if extent.x >= extent.y && extent.x >= extent.z {
                0
            } else if extent.y >= extent.z {
                1
            } else {
                2
            };
            let mid = lo + (hi - lo) / 2;
            order[lo..hi].select_nth_unstable_by(mid - lo, |&i, &j| {
                centroids[i as usize][axis]
                    .total_cmp(&centroids[j as usize][axis])
                    .then(i.cmp(&j))
            });
            let left = nodes.len();
            nodes.push(nodes[n].clone());
            nodes.push(nodes[n].clone());
            nodes[n].first = left as u32;
            nodes[n].count = 0;
            stack.push((left, lo, mid));
            stack.push((left + 1, mid, hi));
        }
        tris = order.iter().map(|&i| tris[i as usize].clone()).collect();
        Self {
            triangles: tris,
            nodes,
        }
    }

    /// Triangles in the hierarchy.
    pub(crate) fn len(&self) -> usize {
        self.triangles.len()
    }

    /// Whether the segment `origin + t · dir` crosses a triangle for some `t` strictly between
    /// `t0` and `t1`.
    pub(crate) fn crosses(
        &self,
        origin: &Vector3<f64>,
        dir: &Vector3<f64>,
        t0: f64,
        t1: f64,
    ) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let mut stack = vec![0u32];
        while let Some(n) = stack.pop() {
            let node = &self.nodes[n as usize];
            if !slab(node, origin, dir, t0, t1) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(node.first + 1);
                continue;
            }
            let first = node.first as usize;
            let hit = self.triangles[first..first + node.count as usize]
                .iter()
                .any(|t| crossing(t, origin, dir).is_some_and(|t| t > t0 && t < t1));
            if hit {
                return true;
            }
        }
        false
    }
}

fn bounds(tris: &[Triangle], order: &[u32]) -> (Vector3<f64>, Vector3<f64>) {
    let (min, max) = order.iter().fold(
        (
            Vector3::repeat(f64::INFINITY),
            Vector3::repeat(f64::NEG_INFINITY),
        ),
        |(lo, hi), &i| {
            let t = &tris[i as usize];
            let (b, c) = (t.a + t.e1, t.a + t.e2);
            (lo.inf(&t.a).inf(&b).inf(&c), hi.sup(&t.a).sup(&b).sup(&c))
        },
    );
    (min.add_scalar(-PAD_M), max.add_scalar(PAD_M))
}

/// Whether the segment's `(t0, t1)` part meets the node's box.
fn slab(node: &Node, origin: &Vector3<f64>, dir: &Vector3<f64>, t0: f64, t1: f64) -> bool {
    let (mut near, mut far) = (t0, t1);
    for k in 0..3 {
        let (o, d) = (origin[k], dir[k]);
        if d == 0.0 {
            if o < node.min[k] || o > node.max[k] {
                return false;
            }
            continue;
        }
        let (a, b) = ((node.min[k] - o) / d, (node.max[k] - o) / d);
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        near = near.max(a);
        far = far.min(b);
        if near > far {
            return false;
        }
    }
    true
}

/// Möller–Trumbore: the ray parameter at which `origin + t · dir` crosses the triangle, if it
/// does (edges included; a ray in the triangle's plane does not cross it).
fn crossing(t: &Triangle, origin: &Vector3<f64>, dir: &Vector3<f64>) -> Option<f64> {
    let p = dir.cross(&t.e2);
    let det = t.e1.dot(&p);
    if det == 0.0 {
        return None;
    }
    let s = origin - t.a;
    let u = s.dot(&p) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(&t.e1);
    let v = dir.dot(&q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some(t.e2.dot(&q) / det)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64, z: f64) -> Point3<f64> {
        Point3::new(x, y, z)
    }

    /// A unit square in `z = 0` as two triangles, plus `n × n` tiny triangles far away so the
    /// tree has depth.
    fn mesh(n: usize) -> Vec<[Point3<f64>; 3]> {
        let mut t = vec![
            [p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 1.0, 0.0)],
            [p(0.0, 0.0, 0.0), p(1.0, 1.0, 0.0), p(0.0, 1.0, 0.0)],
        ];
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (10.0 + i as f64, 10.0 + j as f64);
                t.push([p(x, y, 5.0), p(x + 0.1, y, 5.0), p(x, y + 0.1, 5.0)]);
            }
        }
        t
    }

    #[test]
    fn a_segment_through_the_square_crosses_it_one_beside_it_does_not() {
        for n in [0, 3, 20] {
            let bvh = Bvh::new(&mesh(n));
            assert_eq!(bvh.len(), 2 + n * n);
            let down = Vector3::new(0.0, 0.0, -2.0);
            assert!(bvh.crosses(&Vector3::new(0.5, 0.25, 1.0), &down, 0.0, 1.0));
            assert!(!bvh.crosses(&Vector3::new(1.5, 0.25, 1.0), &down, 0.0, 1.0));
            // It stops short of the plane.
            assert!(!bvh.crosses(&Vector3::new(0.5, 0.25, 1.0), &down, 0.0, 0.49));
            // From below, too: both faces block.
            assert!(bvh.crosses(&Vector3::new(0.5, 0.25, -1.0), &-down, 0.0, 1.0));
            // Parallel to the plane, in it: not a crossing.
            assert!(!bvh.crosses(&Vector3::new(-1.0, 0.5, 0.0), &Vector3::x(), 0.0, 3.0));
            // The far grid.
            assert!(bvh.crosses(&Vector3::new(10.02, 10.02, 6.0), &down, 0.0, 1.0) == (n > 0));
        }
    }
}
