//! The defocus stage of the operator: each source scattered by its kernel, in fixed bands.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::PsfField;
use super::super::kernel::{DiscRule, KernelScratch, defocus_kernel, node_counts};
use super::super::shape::Shape;
use super::BlurOperator;
use crate::images::LinearImage;

/// Source rows per band of the scatter: the unit of parallel work. Fixed, so the result does not
/// depend on the number of threads.
const BAND_ROWS: i64 = 16;

/// The sources of one level: the input integrated over its sub-pixels, and which of them it
/// scatters.
pub(super) struct Level<'a> {
    /// Sub-pixels per pixel side.
    pub(super) scale: u32,
    pub(super) image: &'a LinearImage,
    pub(super) field: &'a PsfField,
    /// Each pixel's level index.
    pub(super) levels: &'a [u8],
    pub(super) index: u8,
}

impl Level<'_> {
    /// The pixel of sub-pixel `(x, y)`, clamped to the image.
    fn pixel(&self, x: i64, y: i64) -> (i64, i64) {
        let s = i64::from(self.scale);
        let (w, h) = (
            i64::from(self.field.width()),
            i64::from(self.field.height()),
        );
        (
            x.div_euclid(s).clamp(0, w - 1),
            y.div_euclid(s).clamp(0, h - 1),
        )
    }

    fn active(&self, x: i64, y: i64) -> bool {
        let (px, py) = self.pixel(x, y);
        self.levels[(py * i64::from(self.field.width()) + px) as usize] == self.index
    }

    /// The PSF of sub-pixel `(x, y)`, in sub-pixels: the field's (covariance, centroid offset,
    /// fill offset), bilinear at its centre.
    fn psf(&self, x: i64, y: i64) -> ([f64; 3], [f64; 2], [f64; 2]) {
        let s = f64::from(self.scale);
        if self.scale == 1 {
            return self.field.clamped(x, y);
        }
        let (w, h) = (
            f64::from(self.field.width() - 1),
            f64::from(self.field.height() - 1),
        );
        let fx = ((x as f64 + 0.5) / s - 0.5).clamp(0.0, w);
        let fy = ((y as f64 + 0.5) / s - 0.5).clamp(0.0, h);
        let (i, j) = (fx.floor() as i64, fy.floor() as i64);
        let (u, t) = (fx - fx.floor(), fy - fy.floor());
        let mut cov = [0.0; 3];
        let mut c = [0.0; 2];
        let mut fill = [0.0; 2];
        for (di, dj, wt) in [
            (0, 0, (1.0 - u) * (1.0 - t)),
            (1, 0, u * (1.0 - t)),
            (0, 1, (1.0 - u) * t),
            (1, 1, u * t),
        ] {
            if wt != 0.0 {
                let (pc, pm, pf) = self.field.clamped(i + di, j + dj);
                for k in 0..3 {
                    cov[k] += wt * pc[k];
                }
                for k in 0..2 {
                    c[k] += wt * pm[k];
                    fill[k] += wt * pf[k];
                }
            }
        }
        (
            cov.map(|v| v * s * s),
            c.map(|v| v * s),
            fill.map(|v| v * s),
        )
    }
}

impl BlurOperator {
    /// The defocus stage of one level: each of its sources (and the replicated margin) scattered
    /// by its kernel, into an RGB `f64` buffer of the level's size.
    pub(super) fn defocus(&self, level: &Level<'_>) -> Vec<f64> {
        let image = level.image;
        let (w, h) = (i64::from(image.width), i64::from(image.height));
        let s = f64::from(level.scale);
        let reach = (level
            .field
            .max_reach_where(|i| level.levels[i] == level.index)
            * s)
            .ceil() as i64
            + 2 * i64::from(level.scale)
            + 2;
        let margin = reach;
        let (first, last) = (-margin, h + margin);
        let bands = ((last - first) + BAND_ROWS - 1) / BAND_ROWS;
        let next = AtomicUsize::new(0);
        let done: Mutex<Vec<Band>> = Mutex::new(vec![None; bands as usize]);
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|sc| {
            for _ in 0..threads.min(bands as usize) {
                sc.spawn(|| {
                    let mut rules: HashMap<(usize, usize), DiscRule> = HashMap::new();
                    let mut kernel = KernelScratch::default();
                    loop {
                        let b = next.fetch_add(1, Ordering::Relaxed) as i64;
                        if b >= bands {
                            break;
                        }
                        let y0 = first + b * BAND_ROWS;
                        let y1 = (y0 + BAND_ROWS).min(last);
                        // The band's output rows: its sources' rows widened by the reach, clipped.
                        let (o0, o1) = ((y0 - reach).max(0), (y1 + reach).min(h));
                        let mut buf = vec![0.0; (3 * (o1 - o0).max(0) * w) as usize];
                        for y in y0..y1 {
                            for x in -margin..w + margin {
                                if level.active(x, y) {
                                    self.scatter(
                                        level,
                                        x,
                                        y,
                                        (o0, o1),
                                        &mut buf,
                                        &mut rules,
                                        &mut kernel,
                                    );
                                }
                            }
                        }
                        done.lock().expect("no thread panics holding it")[b as usize] =
                            Some((o0, buf));
                    }
                });
            }
        });
        let mut out = vec![0.0; (3 * w * h) as usize];
        for (o0, buf) in done
            .into_inner()
            .expect("no thread panics holding it")
            .into_iter()
            .flatten()
        {
            let start = (3 * o0 * w) as usize;
            for (o, v) in out[start..start + buf.len()].iter_mut().zip(&buf) {
                *o += v;
            }
        }
        out
    }

    /// Scatter source `(x, y)` of `level` (clamped to the image for its value) into `buf`, which
    /// holds output rows `rows.0 .. rows.1`.
    #[allow(clippy::too_many_arguments)]
    fn scatter(
        &self,
        level: &Level<'_>,
        x: i64,
        y: i64,
        rows: (i64, i64),
        buf: &mut [f64],
        rules: &mut HashMap<(usize, usize), DiscRule>,
        scratch: &mut KernelScratch,
    ) {
        let image = level.image;
        let (w, h) = (i64::from(image.width), i64::from(image.height));
        let (cx, cy) = (x.clamp(0, w - 1), y.clamp(0, h - 1));
        let k = 3 * (cy * w + cx) as usize;
        let v = [
            f64::from(image.rgb[k]),
            f64::from(image.rgb[k + 1]),
            f64::from(image.rgb[k + 2]),
        ];
        if v == [0.0; 3] {
            return;
        }
        let (cov, centroid, fill) = level.psf(x, y);
        let deposit = |buf: &mut [f64], ox: i64, oy: i64, weight: f64| {
            if (0..w).contains(&ox) && (rows.0..rows.1).contains(&oy) {
                let i = 3 * ((oy - rows.0) * w + ox) as usize;
                buf[i] += weight * v[0];
                buf[i + 1] += weight * v[1];
                buf[i + 2] += weight * v[2];
            }
        };
        if cov == [0.0; 3] && centroid == [0.0; 2] {
            deposit(buf, x, y, 1.0);
            return;
        }
        // The perspective part of the offset shapes the disc; the fill's is a density ramp.
        let shape = Shape::from_moments(cov, [centroid[0] - fill[0], centroid[1] - fill[1]]);
        let counts = node_counts(shape.reach(), self.node_spacing_px);
        let rule = rules
            .entry(counts)
            .or_insert_with(|| DiscRule::new(counts.0, counts.1));
        let size = defocus_kernel(&shape, cov, centroid, fill, rule, scratch) as i64;
        let kernel = &scratch.kernel;
        let half = size / 2;
        for j in 0..size {
            for i in 0..size {
                let weight = kernel[(j * size + i) as usize];
                if weight != 0.0 {
                    deposit(buf, x + i - half, y + j - half, weight);
                }
            }
        }
    }
}

/// A finished band of rows: its first row and its RGB values, or none yet.
type Band = Option<(i64, Vec<f64>)>;
