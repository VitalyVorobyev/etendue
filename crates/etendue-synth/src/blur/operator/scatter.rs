//! The defocus stage of the operator: each source scattered by its pixel's kernel, in fixed bands
//! merged in order.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::PsfField;
use super::super::kernel::{DiscRule, KernelScratch, defocus_kernel, node_counts};
use super::super::shape::Shape;
use super::BlurOperator;
use super::planes::Plane;

/// Source sub-pixel rows per band of the scatter, about: the unit of parallel work. A band is a
/// whole number of pixel rows, fixed by the level, so the result does not depend on the number
/// of threads.
const BAND_SUBPIXEL_ROWS: usize = 16;

/// The sources of one level: the input integrated over its sub-pixels, and which pixels it
/// scatters.
pub(super) struct Level<'a> {
    /// Sub-pixels per pixel side.
    pub scale: u32,
    /// The sources, `scale·w × scale·h`.
    pub image: &'a Plane,
    pub field: &'a PsfField,
    /// Each pixel's level index.
    pub levels: &'a [u8],
    pub index: u8,
}

impl Level<'_> {
    /// The pixel `(x, y)`, clamped to the field.
    fn clamp(&self, x: i64, y: i64) -> (i64, i64) {
        let (w, h) = (
            i64::from(self.field.width()),
            i64::from(self.field.height()),
        );
        (x.clamp(0, w - 1), y.clamp(0, h - 1))
    }

    fn active(&self, x: i64, y: i64) -> bool {
        let (px, py) = self.clamp(x, y);
        self.levels[(py * i64::from(self.field.width()) + px) as usize] == self.index
    }

    /// The PSF of pixel `(x, y)` (clamped to the field) in the level's sub-pixels: covariance,
    /// centroid offset, fill offset. Every sub-pixel of a pixel takes its pixel's PSF: across a
    /// depth edge each side keeps its own.
    fn psf(&self, x: i64, y: i64) -> ([f64; 3], [f64; 2], [f64; 2]) {
        let s = f64::from(self.scale);
        let (cov, c, fill) = self.field.clamped(x, y);
        (
            cov.map(|v| v * s * s),
            c.map(|v| v * s),
            fill.map(|v| v * s),
        )
    }
}

/// The farthest a kernel of `cov`, `centroid` and `fill` reaches from its source, in its own
/// units: the shape's extent, the centroid, the two taps of the Keys cubic.
fn kernel_reach(cov: [f64; 3], centroid: [f64; 2], fill: [f64; 2]) -> f64 {
    if cov == [0.0; 3] && centroid == [0.0; 2] {
        return 0.0;
    }
    let shape = Shape::from_moments(cov, [centroid[0] - fill[0], centroid[1] - fill[1]]);
    // The affine correction moves the nodes by the centroid's difference from the shape's and
    // rescales them by at most the fill's few per cent: a pixel of slack covers both.
    shape.extent() + 2.0 * libm::hypot(centroid[0], centroid[1]) + 3.0
}

/// A band's output rows: its first row and the values of `rows` rows of `width × channels`.
struct BandBuffer {
    first: i64,
    rows: i64,
    width: usize,
    channels: usize,
    data: Vec<f64>,
}

impl BandBuffer {
    /// Make room for rows `lo .. hi` (clipped to `0 .. height`).
    fn cover(&mut self, lo: i64, hi: i64, height: i64) {
        let (lo, hi) = (lo.max(0), hi.min(height));
        if lo >= hi {
            return;
        }
        let row = self.width * self.channels;
        if self.rows == 0 {
            self.first = lo;
            self.rows = hi - lo;
            self.data = vec![0.0; self.rows as usize * row];
            return;
        }
        let (first, last) = (self.first.min(lo), (self.first + self.rows).max(hi));
        if first == self.first && last == self.first + self.rows {
            return;
        }
        let mut data = vec![0.0; (last - first) as usize * row];
        let start = (self.first - first) as usize * row;
        data[start..start + self.data.len()].copy_from_slice(&self.data);
        self.first = first;
        self.rows = last - first;
        self.data = data;
    }
}

/// The finished bands, merged into the output in band order as soon as their turn comes: the
/// sums are the same on any number of threads, and only the bands finished out of turn wait.
struct Merge {
    next: usize,
    pending: BTreeMap<usize, BandBuffer>,
    out: Vec<f64>,
}

impl Merge {
    fn add(&mut self, band: usize, buf: BandBuffer) {
        self.pending.insert(band, buf);
        while let Some(buf) = self.pending.remove(&self.next) {
            let start = buf.first as usize * buf.width * buf.channels;
            for (o, v) in self.out[start..start + buf.data.len()]
                .iter_mut()
                .zip(&buf.data)
            {
                *o += v;
            }
            self.next += 1;
        }
    }
}

impl BlurOperator {
    /// The defocus stage of one level: each of its sources (and the replicated margin) scattered
    /// by its pixel's kernel, into a plane of the level's size.
    pub(super) fn defocus(&self, level: &Level<'_>, threads: usize) -> Plane {
        let image = level.image;
        let s = i64::from(level.scale);
        let (w, h) = (
            i64::from(level.field.width()),
            i64::from(level.field.height()),
        );
        let ch = image.channels;
        // The replicated margin: as far as the kernels of the border pixels reach, in pixels.
        let margin = (self.border_reach_where(level.field, |i| level.levels[i] == level.index)
            * f64::from(level.scale))
        .ceil() as i64
            / s
            + 1;
        let band_rows = (BAND_SUBPIXEL_ROWS as i64 + s - 1) / s;
        let (first, last) = (-margin, h + margin);
        let bands = ((last - first) + band_rows - 1) / band_rows;
        let next = AtomicUsize::new(0);
        let merge = Mutex::new(Merge {
            next: 0,
            pending: BTreeMap::new(),
            out: vec![0.0; image.data.len()],
        });
        let height = h * s;
        std::thread::scope(|sc| {
            for _ in 0..threads.clamp(1, bands as usize) {
                sc.spawn(|| {
                    let mut rules: HashMap<(usize, usize), DiscRule> = HashMap::new();
                    let mut scratch = KernelScratch::default();
                    loop {
                        let b = next.fetch_add(1, Ordering::Relaxed);
                        if b as i64 >= bands {
                            break;
                        }
                        let y0 = first + b as i64 * band_rows;
                        let y1 = (y0 + band_rows).min(last);
                        let mut buf = BandBuffer {
                            first: 0,
                            rows: 0,
                            width: image.width,
                            channels: ch,
                            data: Vec::new(),
                        };
                        for py in y0..y1 {
                            for px in -margin..w + margin {
                                if level.active(px, py) {
                                    self.scatter_pixel(
                                        level,
                                        (px, py),
                                        height,
                                        &mut buf,
                                        &mut rules,
                                        &mut scratch,
                                    );
                                }
                            }
                        }
                        merge
                            .lock()
                            .expect("no thread panics holding it")
                            .add(b, buf);
                    }
                });
            }
        });
        Plane {
            data: merge.into_inner().expect("no thread panics holding it").out,
            width: image.width,
            height: image.height,
            channels: ch,
        }
    }

    /// Scatter the sub-pixels of pixel `(px, py)` of `level` (clamped to the image for their
    /// values and their PSF) into `buf`, by the pixel's kernel.
    fn scatter_pixel(
        &self,
        level: &Level<'_>,
        (px, py): (i64, i64),
        height: i64,
        buf: &mut BandBuffer,
        rules: &mut HashMap<(usize, usize), DiscRule>,
        scratch: &mut KernelScratch,
    ) {
        let image = level.image;
        let s = i64::from(level.scale);
        let ch = image.channels;
        let (w, h) = (image.width as i64, image.height as i64);
        let value = |x: i64, y: i64| {
            let k = ch * (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
            &image.data[k..k + ch]
        };
        let any =
            (0..s).any(|b| (0..s).any(|a| value(px * s + a, py * s + b).iter().any(|v| *v != 0.0)));
        if !any {
            return;
        }
        let (cov, centroid, fill) = level.psf(px, py);
        let row = image.width * ch;
        if cov == [0.0; 3] && centroid == [0.0; 2] {
            buf.cover(py * s, py * s + s, height);
            for b in 0..s {
                for a in 0..s {
                    let (x, y) = (px * s + a, py * s + b);
                    if (0..w).contains(&x) && (0..h).contains(&y) {
                        let o = (y - buf.first) as usize * row + ch * x as usize;
                        for (d, v) in buf.data[o..o + ch].iter_mut().zip(value(x, y)) {
                            *d += v;
                        }
                    }
                }
            }
            return;
        }
        // The perspective part of the offset shapes the disc; the fill's is a density ramp.
        let shape = Shape::from_moments(cov, [centroid[0] - fill[0], centroid[1] - fill[1]]);
        let counts = node_counts(shape.extent(), self.node_spacing_px);
        let rule = rules
            .entry(counts)
            .or_insert_with(|| DiscRule::new(counts.0, counts.1));
        let size = defocus_kernel(&shape, cov, centroid, fill, rule, scratch) as i64;
        let half = size / 2;
        buf.cover(py * s - half, py * s + s + half, height);
        let kernel = &scratch.kernel;
        for b in 0..s {
            for a in 0..s {
                let (x, y) = (px * s + a, py * s + b);
                let v = value(x, y);
                if v.iter().all(|v| *v == 0.0) {
                    continue;
                }
                for j in 0..size {
                    let oy = y + j - half;
                    if !(0..h).contains(&oy) {
                        continue;
                    }
                    let base = (oy - buf.first) as usize * row;
                    let krow = &kernel[(j * size) as usize..((j + 1) * size) as usize];
                    let x0 = x - half;
                    let (i0, i1) = ((-x0).max(0), (w - x0).min(size));
                    for i in i0..i1 {
                        let weight = krow[i as usize];
                        if weight != 0.0 {
                            let o = base + ch * (x0 + i) as usize;
                            for (d, v) in buf.data[o..o + ch].iter_mut().zip(v) {
                                *d += weight * v;
                            }
                        }
                    }
                }
            }
        }
    }

    /// The farthest the defocus kernels of the border pixels `keep` keeps (row-major index) reach,
    /// px.
    pub(super) fn border_reach_where(&self, field: &PsfField, keep: impl Fn(usize) -> bool) -> f64 {
        let (w, h) = (field.width(), field.height());
        let border = (0..w)
            .flat_map(|x| [(x, 0), (x, h - 1)])
            .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]));
        let mut reach: f64 = 0.0;
        for (x, y) in border {
            if keep((y * w + x) as usize) {
                let (cov, c, fill) = field.clamped(i64::from(x), i64::from(y));
                reach = reach.max(kernel_reach(cov, c, fill));
            }
        }
        reach
    }
}
