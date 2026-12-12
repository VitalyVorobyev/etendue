//! The coarse grids the PSF field interpolates (the pixel map's Jacobian, the pupil weighting's
//! correction).

/// The spacing of the grids the field interpolates (the pixel map's Jacobian, the pupil
/// weighting's correction), px.
pub(crate) const GRID_STEP_PX: u32 = 16;

/// Values on the nodes `(GRID_STEP_PX · i, GRID_STEP_PX · j)`, the last row and column at the
/// image's last pixel.
#[derive(Clone, Debug)]
pub(super) struct Grid<T> {
    xs: Vec<f64>,
    ys: Vec<f64>,
    values: Vec<T>,
}

fn nodes(n: u32) -> Vec<f64> {
    let last = f64::from(n.max(1) - 1);
    let mut v: Vec<f64> = (0..)
        .map(|i| f64::from(i * GRID_STEP_PX))
        .take_while(|x| *x < last)
        .collect();
    v.push(last);
    v
}

/// The cell and weight of `x` among `nodes`.
fn locate(nodes: &[f64], x: f64) -> (usize, f64) {
    if nodes.len() == 1 {
        return (0, 0.0);
    }
    let i = nodes.partition_point(|n| *n <= x).clamp(1, nodes.len() - 1) - 1;
    let t = ((x - nodes[i]) / (nodes[i + 1] - nodes[i])).clamp(0.0, 1.0);
    (i, t)
}

impl<T: Copy> Grid<T> {
    pub(super) fn build(width: u32, height: u32, mut f: impl FnMut(f64, f64) -> T) -> Self {
        let (xs, ys) = (nodes(width), nodes(height));
        let mut values = Vec::with_capacity(xs.len() * ys.len());
        for &y in &ys {
            for &x in &xs {
                values.push(f(x, y));
            }
        }
        Self { xs, ys, values }
    }

    /// The four nodes around `(x, y)` and their bilinear weights.
    pub(super) fn corners(&self, x: f64, y: f64) -> [(T, f64); 4] {
        let (i, s) = locate(&self.xs, x);
        let (j, t) = locate(&self.ys, y);
        let n = self.xs.len();
        let (i1, j1) = ((i + 1).min(n - 1), (j + 1).min(self.ys.len() - 1));
        [
            (self.values[j * n + i], (1.0 - s) * (1.0 - t)),
            (self.values[j * n + i1], s * (1.0 - t)),
            (self.values[j1 * n + i], (1.0 - s) * t),
            (self.values[j1 * n + i1], s * t),
        ]
    }
}

impl<const N: usize> Grid<[f64; N]> {
    pub(super) fn at(&self, x: f64, y: f64) -> [f64; N] {
        let mut out = [0.0; N];
        for (v, w) in self.corners(x, y) {
            for (o, a) in out.iter_mut().zip(v) {
                *o += w * a;
            }
        }
        out
    }
}
