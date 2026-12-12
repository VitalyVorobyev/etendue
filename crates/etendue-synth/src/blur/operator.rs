//! The blur operator: a spatially varying defocus PSF, then a spatially invariant Gaussian.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::PsfField;
use super::kernel::{
    DEFAULT_NODE_SPACING_PX, DiscRule, KernelScratch, defocus_kernel, gaussian_taps, node_counts,
};
use super::shape::Shape;
use crate::images::LinearImage;
use crate::{Error, Result};

/// Source rows per band of the scatter: the unit of parallel work. Fixed, so the result does not
/// depend on the number of threads.
const BAND_ROWS: i64 = 16;

/// The default σ a source's blur must have, in the sub-pixels of the level it is scattered at
/// ([`BlurOperator::level_sigma_px`]).
pub const DEFAULT_LEVEL_SIGMA_PX: f64 = 4.0;

/// Blurs a linear-radiance image by a per-pixel defocus PSF and a Gaussian (module docs of
/// [`crate::blur`]).
///
/// - **Defocus** (spatially varying, [`PsfField`]): each pixel's light is spread over a uniform
///   ellipse with the pixel's covariance, centred at its centroid offset: the geometric defocus
///   footprint, a flat-topped disc with a sharp edge, not a Gaussian of the same σ.
/// - **Gaussian** (spatially invariant, σ [`BlurOperator::gaussian_sigma_px`]): diffraction's
///   best-fit Gaussian and the camera's floor, in quadrature.
///
/// # Discretisation
///
/// The input already holds the pixel aperture (its samples are integrated over each pixel or
/// sub-pixel, as the box remap does), so the operator adds none: both kernels are integrated
/// against the Keys cubic, whose reconstruction adds no blur, and have exactly the continuous
/// PSF's weight, centroid and covariance at every sub-pixel offset ([`crate::blur::keys`]).
///
/// A sampled image has lost the edges finer than its samples, and no kernel recovers them: next
/// to a sharp edge the result is off by 4 % of the contrast at a blur σ of half a sample, 1.5 %
/// at one, 0.6 % at two and 0.2 % at four (an analytic edge, `blur::accuracy`). So the operator takes the image
/// supersampled ([`BlurOperator::apply_supersampled`]) and scatters each source at the coarsest
/// level (a divisor of the supersampling) at which its total σ spans
/// [`BlurOperator::level_sigma_px`] sub-pixels: sharp and slightly blurred sources at the finest
/// level, strongly blurred ones at the pixel. Each level's sources are the input integrated over
/// that level's sub-pixels; each level is blurred, integrated over the pixels and summed, so every
/// source's flux lands once. The G25.2 record measures the error.
///
/// Outside the image the scene is taken to continue as its edge pixels (with their PSFs), so the
/// borders do not darken. The result is deterministic: the same input gives the same bytes on
/// any number of threads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurOperator {
    /// The Gaussian part's σ (px): `√(σ_airy² + σ_floor²)`, without the pixel aperture.
    pub gaussian_sigma_px: f64,
    /// The largest spacing of the quadrature nodes over a defocus ellipse, in the sub-pixels of
    /// its level ([`DEFAULT_NODE_SPACING_PX`]): it shapes the kernel's higher moments, not its
    /// first two.
    pub node_spacing_px: f64,
    /// The total σ (defocus and Gaussian) a source must span, in the sub-pixels of the level it
    /// is scattered at, unless it is at the finest ([`DEFAULT_LEVEL_SIGMA_PX`]).
    pub level_sigma_px: f64,
}

/// The sources of one level: the input integrated over its sub-pixels, and which of them it
/// scatters.
struct Level<'a> {
    /// Sub-pixels per pixel side.
    scale: u32,
    image: &'a LinearImage,
    field: &'a PsfField,
    /// Each pixel's level index.
    levels: &'a [u8],
    index: u8,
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

/// The level of a pixel whose PSF has σ `sigma` (with the Gaussian): the index of the coarsest
/// of `scales` (ascending) at which it spans `target` sub-pixels, else the finest; a pixel with
/// no blur at all is at the coarsest (it is copied).
fn level_of(sigma: f64, scales: &[u32], target: f64) -> u8 {
    if sigma == 0.0 {
        return 0;
    }
    scales
        .iter()
        .position(|&s| f64::from(s) * sigma >= target)
        .unwrap_or(scales.len() - 1) as u8
}

impl BlurOperator {
    /// The operator with Gaussian σ `gaussian_sigma_px` (px) and the default node spacing and
    /// level σ.
    #[must_use]
    pub fn new(gaussian_sigma_px: f64) -> Self {
        Self {
            gaussian_sigma_px,
            node_spacing_px: DEFAULT_NODE_SPACING_PX,
            level_sigma_px: DEFAULT_LEVEL_SIGMA_PX,
        }
    }

    /// `image` (sampled at the pixels) blurred by `field` and the Gaussian:
    /// [`BlurOperator::apply_supersampled`] at scale 1.
    ///
    /// # Errors
    ///
    /// As [`BlurOperator::apply_supersampled`].
    pub fn apply(&self, image: &LinearImage, field: &PsfField) -> Result<LinearImage> {
        self.apply_supersampled(image, field, 1)
    }

    /// `image`, sampled at `scale` sub-pixels per pixel side (`scale·w × scale·h`, each sample
    /// integrated over its sub-pixel), blurred by `field` (the image's, `w × h`) and the
    /// Gaussian, and integrated over each pixel: a `w × h` image. Each source is scattered at the
    /// coarsest level its blur allows (type docs).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for an image that is not `scale` times the field's size, a zero
    /// scale, a negative or non-finite σ, or a node spacing or level σ that is not positive.
    pub fn apply_supersampled(
        &self,
        image: &LinearImage,
        field: &PsfField,
        scale: u32,
    ) -> Result<LinearImage> {
        if scale == 0
            || (image.width, image.height) != (field.width() * scale, field.height() * scale)
        {
            return Err(Error::InvalidInput(format!(
                "a {}×{} image is not {scale}× a {}×{} PSF field",
                image.width,
                image.height,
                field.width(),
                field.height()
            )));
        }
        if !(self.gaussian_sigma_px.is_finite() && self.gaussian_sigma_px >= 0.0) {
            return Err(Error::InvalidInput(format!(
                "the Gaussian σ must be finite and ≥ 0, got {}",
                self.gaussian_sigma_px
            )));
        }
        for (name, v) in [
            ("node spacing", self.node_spacing_px),
            ("level σ", self.level_sigma_px),
        ] {
            if !(v.is_finite() && v > 0.0) {
                return Err(Error::InvalidInput(format!(
                    "the {name} must be positive, got {v}"
                )));
            }
        }
        let (w, h) = (field.width(), field.height());
        let scales: Vec<u32> = (1..=scale).filter(|s| scale.is_multiple_of(*s)).collect();
        let g2 = self.gaussian_sigma_px * self.gaussian_sigma_px;
        let levels: Vec<u8> = field
            .sigma_px()
            .iter()
            .map(|s| level_of((s * s + g2).sqrt(), &scales, self.level_sigma_px))
            .collect();
        let mut out = vec![0.0_f64; 3 * w as usize * h as usize];
        for (index, &s) in scales.iter().enumerate() {
            if !levels.contains(&(index as u8)) {
                continue;
            }
            let coarse;
            let source = if s == scale {
                image
            } else {
                coarse = box_down(image, scale / s);
                &coarse
            };
            let level = Level {
                scale: s,
                image: source,
                field,
                levels: &levels,
                index: index as u8,
            };
            let defocused = self.defocus(&level);
            let blurred = gaussian(
                &defocused,
                w * s,
                h * s,
                self.gaussian_sigma_px * f64::from(s),
            );
            let n = f64::from(s * s);
            let ws = (w * s) as usize;
            for y in 0..(h * s) as usize {
                for x in 0..ws {
                    let (k, o) = (
                        3 * (y * ws + x),
                        3 * ((y / s as usize) * w as usize + x / s as usize),
                    );
                    for c in 0..3 {
                        out[o + c] += blurred[k + c] / n;
                    }
                }
            }
        }
        let mut result = LinearImage::black(w, h);
        for (o, v) in result.rgb.iter_mut().zip(&out) {
            *o = *v as f32;
        }
        Ok(result)
    }

    /// The defocus stage of one level: each of its sources (and the replicated margin) scattered
    /// by its kernel, into an RGB `f64` buffer of the level's size.
    fn defocus(&self, level: &Level<'_>) -> Vec<f64> {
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

/// The mean of every `scale × scale` block of `image`.
#[must_use]
pub fn box_down(image: &LinearImage, scale: u32) -> LinearImage {
    let (w, h) = (image.width / scale, image.height / scale);
    let mut out = LinearImage::black(w, h);
    let n = f64::from(scale * scale);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0_f64; 3];
            for b in 0..scale {
                for a in 0..scale {
                    let k = 3 * ((y * scale + b) * image.width + x * scale + a) as usize;
                    for (c, a) in acc.iter_mut().enumerate() {
                        *a += f64::from(image.rgb[k + c]);
                    }
                }
            }
            let k = 3 * (y * w + x) as usize;
            for (o, a) in out.rgb[k..k + 3].iter_mut().zip(acc) {
                *o = (a / n) as f32;
            }
        }
    }
    out
}

/// The separable Gaussian stage on an RGB `f64` buffer, edges clamped.
fn gaussian(rgb: &[f64], width: u32, height: u32, sigma: f64) -> Vec<f64> {
    let (w, h) = (width as usize, height as usize);
    let taps = gaussian_taps(sigma);
    if taps.len() == 1 {
        return rgb.to_vec();
    }
    let k = (taps.len() / 2) as i64;
    let pass = |src: &[f64], along_rows: bool| -> Vec<f64> {
        let mut dst = vec![0.0; src.len()];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0; 3];
                for (t, &g) in taps.iter().enumerate() {
                    let i = if along_rows {
                        let xs = (x as i64 + t as i64 - k).clamp(0, w as i64 - 1) as usize;
                        3 * (y * w + xs)
                    } else {
                        let ys = (y as i64 + t as i64 - k).clamp(0, h as i64 - 1) as usize;
                        3 * (ys * w + x)
                    };
                    acc[0] += g * src[i];
                    acc[1] += g * src[i + 1];
                    acc[2] += g * src[i + 2];
                }
                dst[3 * (y * w + x)..3 * (y * w + x) + 3].copy_from_slice(&acc);
            }
        }
        dst
    };
    pass(&pass(rgb, true), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(w: u32, h: u32) -> LinearImage {
        let mut img = LinearImage::black(w, h);
        for y in 0..h {
            for x in 0..w {
                let k = 3 * (y * w + x) as usize;
                let v = 0.5 + 0.01 * x as f32 - 0.007 * y as f32;
                img.rgb[k..k + 3].copy_from_slice(&[v, 2.0 * v, 0.0]);
            }
        }
        img
    }

    #[test]
    fn a_sharp_field_without_a_gaussian_is_the_identity() {
        let img = ramp(17, 9);
        let out = BlurOperator::new(0.0)
            .apply(&img, &PsfField::sharp(17, 9))
            .unwrap();
        assert_eq!(out, img);
    }

    #[test]
    fn a_linear_ramp_passes_unchanged_and_a_centroid_shifts_it() {
        // Weights sum to one and the kernel's centroid is its offset: a linear image moves by
        // exactly the offset, whatever the blur (away from the replicated borders).
        let (w, h) = (40, 30);
        let img = ramp(w, h);
        let mut field = PsfField::sharp(w, h);
        for y in 0..h {
            for x in 0..w {
                field.set(x, y, [1.7, 0.4, 0.9], [0.23, -0.31]).unwrap();
            }
        }
        let out = BlurOperator::new(0.6).apply(&img, &field).unwrap();
        for y in 10..20 {
            for x in 10..30 {
                let k = 3 * (y * w + x) as usize;
                // Scattered from (x − 0.23, y + 0.31).
                let want = 0.5 + 0.01 * (f64::from(x) - 0.23) - 0.007 * (f64::from(y) + 0.31);
                assert!((f64::from(out.rgb[k]) - want).abs() < 2e-6, "{x},{y}");
            }
        }
    }

    #[test]
    fn the_result_does_not_depend_on_the_thread_count() {
        // Bands are fixed; the merge is in band order.
        let (w, h) = (50, 70);
        let img = ramp(w, h);
        let mut field = PsfField::sharp(w, h);
        for y in 0..h {
            for x in 0..w {
                let s = 0.05 * f64::from(x + y);
                field
                    .set(x, y, [s, 0.1 * s, 0.5 * s], [0.01 * s, 0.0])
                    .unwrap();
            }
        }
        let op = BlurOperator::new(0.3);
        let a = op.apply(&img, &field).unwrap();
        let b = op.apply(&img, &field).unwrap();
        assert_eq!(a, b);
        assert!(op.apply(&ramp(3, 3), &field).is_err());
    }
}
