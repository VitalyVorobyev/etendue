//! A target's print as radiance on its plane, for the analytic renders of gates G25.2 and G25.3:
//! the cells, discs and ring sectors of an `etendue_synth::board` layout, looked up exactly.

use std::collections::HashMap;
use std::f64::consts::TAU;

use etendue_synth::board::{BoardLayout, RingSector};

/// Linear radiances: the paper, the ink, and the plane beyond the print.
pub const PAPER: f64 = 0.8;
pub const INK: f64 = 0.03;
pub const BACKGROUND: f64 = 0.45;

/// The print, indexed: the cells' edges cut the board into elementary rectangles, discs and rings
/// are binned.
pub struct Pattern {
    half: [f64; 2],
    xs: Vec<f64>,
    ys: Vec<f64>,
    dark: Vec<Option<bool>>,
    layout: BoardLayout,
    bin: f64,
    bins: HashMap<(i64, i64), (Vec<usize>, Vec<usize>)>,
}

fn edges(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    v
}

fn slot(edges: &[f64], x: f64) -> Option<usize> {
    let k = edges.partition_point(|e| *e <= x);
    (k > 0 && k < edges.len()).then(|| k - 1)
}

fn in_ring(r: &RingSector, p: [f64; 2]) -> bool {
    let (dx, dy) = (p[0] - r.center[0], p[1] - r.center[1]);
    let rho = dx.hypot(dy);
    if rho < r.radii[0] || rho >= r.radii[1] {
        return false;
    }
    let theta = dy.atan2(dx);
    [theta, theta + TAU]
        .iter()
        .any(|t| *t >= r.angles[0] && *t < r.angles[1])
}

impl Pattern {
    pub fn new(layout: BoardLayout) -> Self {
        let xs = edges(layout.cells.iter().flat_map(|c| [c.rect[0], c.rect[2]]));
        let ys = edges(layout.cells.iter().flat_map(|c| [c.rect[1], c.rect[3]]));
        let (nx, ny) = (xs.len().saturating_sub(1), ys.len().saturating_sub(1));
        let mut dark = vec![None; nx * ny];
        for c in &layout.cells {
            let (i0, i1) = (slot(&xs, c.rect[0] + 1e-9), slot(&xs, c.rect[2] - 1e-9));
            let (j0, j1) = (slot(&ys, c.rect[1] + 1e-9), slot(&ys, c.rect[3] - 1e-9));
            for j in j0.unwrap()..=j1.unwrap() {
                for i in i0.unwrap()..=i1.unwrap() {
                    dark[j * nx + i] = Some(c.dark);
                }
            }
        }
        let bin = layout
            .discs
            .iter()
            .map(|d| 2.0 * d.radius)
            .chain(layout.rings.iter().map(|r| 2.0 * r.radii[1]))
            .fold(1e-3, f64::max);
        let mut bins: HashMap<(i64, i64), (Vec<usize>, Vec<usize>)> = HashMap::new();
        let mut add = |c: [f64; 2], r: f64, k: usize, ring: bool| {
            let lo = |x: f64| ((x - r) / bin).floor() as i64;
            let hi = |x: f64| ((x + r) / bin).floor() as i64;
            for bx in lo(c[0])..=hi(c[0]) {
                for by in lo(c[1])..=hi(c[1]) {
                    let e = bins.entry((bx, by)).or_default();
                    if ring { e.1.push(k) } else { e.0.push(k) }
                }
            }
        };
        for (k, d) in layout.discs.iter().enumerate() {
            add(d.center, d.radius, k, false);
        }
        for (k, r) in layout.rings.iter().enumerate() {
            add(r.center, r.radii[1], k, true);
        }
        Self {
            half: [layout.size_m[0] / 2.0, layout.size_m[1] / 2.0],
            xs,
            ys,
            dark,
            layout,
            bin,
            bins,
        }
    }

    /// The radiance at plane point `p` (m).
    pub fn radiance(&self, p: [f64; 2]) -> f64 {
        if p[0].abs() > self.half[0] || p[1].abs() > self.half[1] {
            return BACKGROUND;
        }
        let mut dark = match (slot(&self.xs, p[0]), slot(&self.ys, p[1])) {
            (Some(i), Some(j)) => self.dark[j * (self.xs.len() - 1) + i].unwrap_or(false),
            _ => false,
        };
        let key = (
            (p[0] / self.bin).floor() as i64,
            (p[1] / self.bin).floor() as i64,
        );
        if let Some((discs, rings)) = self.bins.get(&key) {
            for &k in discs {
                let d = &self.layout.discs[k];
                if (p[0] - d.center[0]).hypot(p[1] - d.center[1]) < d.radius {
                    dark = d.dark;
                }
            }
            for &k in rings {
                let r = &self.layout.rings[k];
                if in_ring(r, p) {
                    dark = r.dark;
                }
            }
        }
        if dark { INK } else { PAPER }
    }
}
