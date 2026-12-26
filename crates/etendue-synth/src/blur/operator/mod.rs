//! The blur operator: a spatially varying defocus PSF, then a spatially invariant Gaussian.

mod planes;
mod scatter;

use planes::Plane;
#[cfg(test)]
pub(crate) use planes::box_down;
use scatter::Level;

use super::PsfField;
use super::kernel::{DEFAULT_NODE_SPACING_PX, gaussian_taps};
use crate::images::LinearImage;
use crate::{Error, Result};

/// The default σ a source's blur must have, in the sub-pixels of the level it is scattered at
/// ([`BlurOperator::with_level_sigma_px`]).
pub const DEFAULT_LEVEL_SIGMA_PX: f64 = 4.0;

/// Blurs a linear-radiance image by a per-pixel defocus PSF and a Gaussian (module docs of
/// [`crate::blur`]).
///
/// - **Defocus** (spatially varying, [`PsfField`]): each pixel's light is spread over its
///   footprint's shape (the projective image of a uniform disc, brightened along the pupil's fill;
///   [`crate::blur`]) with the pixel's covariance and centroid offset: a flat-topped disc with a
///   sharp edge, not a Gaussian of the same σ.
/// - **Gaussian** (spatially invariant, σ [`BlurOperator::gaussian_sigma_px`]): diffraction's
///   best-fit Gaussian and the camera's floor, in quadrature.
///
/// # Discretisation
///
/// The input already holds the pixel aperture (its samples are integrated over each pixel or
/// sub-pixel, as the box remap does), so the operator adds none: both kernels are integrated
/// against the Keys cubic, whose reconstruction adds no blur, and have exactly the continuous
/// PSF's weight, centroid and covariance at every sub-pixel offset (`blur::kernel`).
///
/// A sampled image has lost the edges finer than its samples, and no kernel recovers them: next
/// to a sharp edge the result is off by 4 % of the contrast at a blur σ of half a sample, 1.5 %
/// at one, 0.6 % at two and 0.2 % at four (an analytic edge, `blur::accuracy`). So the operator
/// takes the image supersampled ([`BlurOperator::apply_supersampled`]) and scatters each pixel's
/// sources at the coarsest level (a divisor of the supersampling) at which its total σ spans
/// [`BlurOperator::with_level_sigma_px`] sub-pixels: sharp and slightly blurred pixels at the
/// finest level, strongly blurred ones at the pixel. Each level's sources are the input
/// integrated over that level's sub-pixels, and every sub-pixel of a pixel spreads by the pixel's
/// PSF (so a depth edge between two pixels keeps each side's PSF); each level is blurred,
/// integrated over the pixels and summed, so every source's flux lands once. The G25.2 record
/// measures the error.
///
/// # The edges
///
/// What lies beyond the image is unknown to the operator, and light from there reaches the
/// image's border. [`BlurOperator::apply_with_margin`] takes the image and its field with a
/// margin around the frame and returns the frame: give it a margin as wide as the blur reaches
/// ([`BlurOperator::reach_px`]) and the frame is exact to its border. Without one
/// ([`BlurOperator::apply_supersampled`]) the scene is taken to continue as the edge pixels (with
/// their PSFs), so the borders do not darken, but an edge within the blur's reach of the border is
/// drawn as if it ran on unchanged.
///
/// A grey image (every pixel's three channels equal) is blurred once and its result copied to the
/// three channels. The result is deterministic: the same input gives the same bytes on any number
/// of threads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurOperator {
    gaussian_sigma_px: f64,
    node_spacing_px: f64,
    level_sigma_px: f64,
    threads: Option<usize>,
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
    /// The operator with Gaussian σ `gaussian_sigma_px` (px: `√(σ_airy² + σ_floor²)`, without the
    /// pixel aperture) and the default node spacing and level σ.
    #[must_use]
    pub fn new(gaussian_sigma_px: f64) -> Self {
        Self {
            gaussian_sigma_px,
            node_spacing_px: DEFAULT_NODE_SPACING_PX,
            level_sigma_px: DEFAULT_LEVEL_SIGMA_PX,
            threads: None,
        }
    }

    /// The largest spacing of the quadrature nodes over a defocus footprint, in the sub-pixels of
    /// its level (default 1): it shapes the kernel's higher moments, not its first two.
    #[must_use]
    pub fn with_node_spacing_px(mut self, node_spacing_px: f64) -> Self {
        self.node_spacing_px = node_spacing_px;
        self
    }

    /// The total σ (defocus and Gaussian) a pixel's blur must span, in the sub-pixels of the level
    /// its sources are scattered at, unless it is at the finest ([`DEFAULT_LEVEL_SIGMA_PX`]). An
    /// infinite σ scatters every source at the finest level.
    #[must_use]
    pub fn with_level_sigma_px(mut self, level_sigma_px: f64) -> Self {
        self.level_sigma_px = level_sigma_px;
        self
    }

    /// Run on `threads` threads (by default all the machine has); the result does not depend on
    /// it.
    #[must_use]
    pub fn with_threads(mut self, threads: usize) -> Self {
        self.threads = Some(threads.max(1));
        self
    }

    /// The Gaussian part's σ, px.
    #[must_use]
    pub fn gaussian_sigma_px(&self) -> f64 {
        self.gaussian_sigma_px
    }

    /// How far the light of `field`'s border pixels travels, px: their defocus kernels' reach and
    /// the Gaussian's. A margin this wide around a frame ([`BlurOperator::apply_with_margin`])
    /// holds every source whose light reaches it, if the field changes little across the
    /// margin; the light from beyond a field's border reaches its pixels no farther.
    #[must_use]
    pub fn reach_px(&self, field: &PsfField) -> f64 {
        let gaussian = (gaussian_taps(self.gaussian_sigma_px).len() / 2) as f64;
        self.border_reach_where(field, |_| true) + gaussian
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
    /// coarsest level its blur allows; the scene continues beyond the image as its edge (type
    /// docs).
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
        self.apply_with_margin(image, field, scale, 0)
    }

    /// [`BlurOperator::apply_supersampled`] of an image and a field that hold a frame and `margin`
    /// pixels around it, cropped to the frame: `field` is `(w + 2·margin) × (h + 2·margin)`, the
    /// result `w × h`. The margin's sources spread into the frame as the frame's own do (type
    /// docs, the edges).
    ///
    /// # Errors
    ///
    /// As [`BlurOperator::apply_supersampled`], and for a margin that leaves no frame.
    pub fn apply_with_margin(
        &self,
        image: &LinearImage,
        field: &PsfField,
        scale: u32,
        margin: u32,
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
        if 2 * margin >= field.width().min(field.height()) {
            return Err(Error::InvalidInput(format!(
                "a margin of {margin} px leaves no frame in a {}×{} field",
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
            if v.is_nan() || v <= 0.0 || (name == "node spacing" && v.is_infinite()) {
                return Err(Error::InvalidInput(format!(
                    "the {name} must be positive, got {v}"
                )));
            }
        }
        let threads = self
            .threads
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
        let (w, h) = (field.width() as usize, field.height() as usize);
        let scales: Vec<u32> = (1..=scale).filter(|s| scale.is_multiple_of(*s)).collect();
        let g2 = self.gaussian_sigma_px * self.gaussian_sigma_px;
        let levels: Vec<u8> = field
            .sigma_px()
            .iter()
            .map(|s| level_of((s * s + g2).sqrt(), &scales, self.level_sigma_px))
            .collect();
        let input = Plane::of(image);
        let mut out = Plane::zeros(w, h, input.channels);
        for (index, &s) in scales.iter().enumerate() {
            if !levels.contains(&(index as u8)) {
                continue;
            }
            let source = input.box_down((scale / s) as usize);
            let level = Level {
                scale: s,
                image: &source,
                field,
                levels: &levels,
                index: index as u8,
            };
            let blurred = self
                .defocus(&level, threads)
                .gaussian(self.gaussian_sigma_px * f64::from(s));
            let (s, ch) = (s as usize, input.channels);
            let n = (s * s) as f64;
            let ws = w * s;
            for y in 0..h * s {
                for x in 0..ws {
                    let (k, o) = (ch * (y * ws + x), ch * ((y / s) * w + x / s));
                    for c in 0..ch {
                        out.data[o + c] += blurred.data[k + c] / n;
                    }
                }
            }
        }
        let m = margin as usize;
        Ok(out.crop_image(m, m, w - 2 * m, h - 2 * m))
    }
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

    fn uniform_field(w: u32, h: u32, cov: [f64; 3], c: [f64; 2]) -> PsfField {
        let mut field = PsfField::sharp(w, h);
        for y in 0..h {
            for x in 0..w {
                field.set(x, y, cov, c).unwrap();
            }
        }
        field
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
        let field = uniform_field(w, h, [1.7, 0.4, 0.9], [0.23, -0.31]);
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
        // Bands are fixed; they are merged in band order.
        let (w, h) = (50, 70);
        let mut field = PsfField::sharp(w, h);
        for y in 0..h {
            for x in 0..w {
                let s = 0.05 * f64::from(x + y);
                field
                    .set(x, y, [s, 0.1 * s, 0.5 * s], [0.01 * s, 0.02 * s])
                    .unwrap();
            }
        }
        for scale in [1, 2] {
            let img = ramp(w * scale, h * scale);
            let one = BlurOperator::new(0.3)
                .with_threads(1)
                .apply_supersampled(&img, &field, scale)
                .unwrap();
            for threads in [2, 3, 8, 13] {
                let many = BlurOperator::new(0.3)
                    .with_threads(threads)
                    .apply_supersampled(&img, &field, scale)
                    .unwrap();
                assert_eq!(one, many, "{threads} threads at {scale}×");
            }
        }
        assert!(BlurOperator::new(0.3).apply(&ramp(3, 3), &field).is_err());
    }

    #[test]
    fn a_grey_image_is_blurred_as_each_channel_of_a_colour_one() {
        let (w, h) = (30, 20);
        let colour = ramp(w, h);
        let mut grey = colour.clone();
        for c in grey.rgb.as_chunks_mut::<3>().0 {
            c[1] = c[0];
            c[2] = c[0];
        }
        let field = uniform_field(w, h, [2.1, 0.3, 1.4], [0.1, -0.2]);
        let op = BlurOperator::new(0.4);
        let (a, b) = (
            op.apply(&grey, &field).unwrap(),
            op.apply(&colour, &field).unwrap(),
        );
        for (p, q) in a
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .zip(b.rgb.as_chunks::<3>().0)
        {
            assert_eq!([p[0], p[1], p[2]], [q[0], q[0], q[0]]);
        }
    }

    #[test]
    fn a_point_keeps_its_light_however_far_the_projection_pushes_its_edge() {
        // A footprint whose centroid offset makes a strongly projective disc (|γ| ≈ 0.6): its
        // edge reaches about 2.5 times its semi-axis from the chief ray on one side, and every
        // bit of its light lands.
        let (w, h) = (96, 96);
        let field = uniform_field(w, h, [9.0, 0.0, 9.0], [0.0, 0.85]);
        for (scale, gaussian) in [(1, 0.0), (1, 0.5), (2, 0.0)] {
            let mut img = LinearImage::black(w * scale, h * scale);
            let k = 3 * ((48 * scale) * w * scale + 48 * scale) as usize;
            img.rgb[k..k + 3].copy_from_slice(&[1.0; 3]);
            let out = BlurOperator::new(gaussian)
                .apply_supersampled(&img, &field, scale)
                .unwrap();
            let total: f64 = out.rgb.iter().step_by(3).map(|v| f64::from(*v)).sum();
            let n = f64::from(scale * scale);
            assert!(
                (total - 1.0 / n).abs() < 1e-6 / n,
                "{scale}×, σ_g {gaussian}: {total} of {}",
                1.0 / n
            );
        }
    }

    #[test]
    fn a_uniform_scene_stays_uniform_to_the_border() {
        // With a margin, and without one (the edge replicated), a uniform image under a uniform
        // blur stays uniform in every pixel, the border's too.
        let (w, h, m) = (40, 30, 12);
        let field = uniform_field(w + 2 * m, h + 2 * m, [5.0, 0.8, 3.5], [0.2, -0.3]);
        for scale in [1, 2] {
            let mut img = LinearImage::black((w + 2 * m) * scale, (h + 2 * m) * scale);
            img.rgb.fill(0.7);
            for (margin, image) in [(m, &img), (0, &img)] {
                let out = BlurOperator::new(0.4)
                    .apply_with_margin(image, &field, scale, margin)
                    .unwrap();
                for v in &out.rgb {
                    assert!((v - 0.7).abs() < 1e-6, "{scale}×, margin {margin}: {v}");
                }
            }
        }
    }

    #[test]
    fn the_margin_brings_in_the_light_from_beyond_the_frame() {
        // A bright band just outside the frame, blurred into it: with the margin the frame's
        // first rows are what the whole image's are; with the edge replicated instead they miss it.
        let (w, h, m) = (32, 24, 10);
        let field = uniform_field(w + 2 * m, h + 2 * m, [4.0, 0.0, 4.0], [0.0, 0.1]);
        let mut img = LinearImage::black(w + 2 * m, h + 2 * m);
        for y in m - 3..m {
            for x in 0..w + 2 * m {
                let k = 3 * (y * (w + 2 * m) + x) as usize;
                img.rgb[k..k + 3].copy_from_slice(&[1.0; 3]);
            }
        }
        let op = BlurOperator::new(0.3);
        let whole = op.apply(&img, &field).unwrap();
        let framed = op.apply_with_margin(&img, &field, 1, m).unwrap();
        for y in 0..h {
            for x in 0..w {
                let a = whole.rgb[3 * ((y + m) * (w + 2 * m) + x + m) as usize];
                let b = framed.rgb[3 * (y * w + x) as usize];
                assert_eq!(a, b, "{x},{y}");
            }
        }
        assert!(framed.rgb[3 * (w / 2) as usize] > 0.05);
    }

    #[test]
    fn each_side_of_a_depth_edge_keeps_its_own_psf() {
        // The left half sharp, the right half blurred (σ 2 px): the left half's light stays in
        // its pixels at every supersampling, none of it spread by the right half's PSF.
        let (w, h) = (24, 8);
        let mut field = PsfField::sharp(w, h);
        for y in 0..h {
            for x in w / 2..w {
                field.set(x, y, [4.0, 0.0, 4.0], [0.0, 0.0]).unwrap();
            }
        }
        for scale in [1, 2, 4] {
            let mut img = LinearImage::black(w * scale, h * scale);
            for y in 0..h * scale {
                for x in 0..(w / 2) * scale {
                    let k = 3 * (y * w * scale + x) as usize;
                    img.rgb[k..k + 3].copy_from_slice(&[1.0; 3]);
                }
            }
            let out = BlurOperator::new(0.0)
                .apply_supersampled(&img, &field, scale)
                .unwrap();
            for y in 0..h {
                for x in 0..w {
                    let v = out.rgb[3 * (y * w + x) as usize];
                    let want = if x < w / 2 { 1.0 } else { 0.0 };
                    assert!((v - want).abs() < 1e-6, "{scale}×: ({x}, {y}) {v}");
                }
            }
        }
    }
}
