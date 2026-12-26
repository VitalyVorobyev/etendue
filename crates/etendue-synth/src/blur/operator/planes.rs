//! Whole-image stages of the operator on `f64` planes: the box-down between levels and the
//! Gaussian.

use super::super::kernel::gaussian_taps;
use crate::images::LinearImage;

/// An image of `channels` interleaved `f64` channels (1 for a grey image, 3 for RGB).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Plane {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub data: Vec<f64>,
}

impl Plane {
    pub fn zeros(width: usize, height: usize, channels: usize) -> Self {
        Self {
            width,
            height,
            channels,
            data: vec![0.0; width * height * channels],
        }
    }

    /// `image` as a plane: one channel if every pixel is grey, else three.
    pub fn of(image: &LinearImage) -> Self {
        let grey = image
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .all(|c| c[0] == c[1] && c[1] == c[2]);
        let channels = if grey { 1 } else { 3 };
        let data = if grey {
            image.rgb.iter().step_by(3).map(|v| f64::from(*v)).collect()
        } else {
            image.rgb.iter().map(|v| f64::from(*v)).collect()
        };
        Self {
            width: image.width as usize,
            height: image.height as usize,
            channels,
            data,
        }
    }

    /// The image of the plane's `[x0, x0 + width) × [y0, y0 + height)` window, as `f32` RGB.
    pub fn crop_image(&self, x0: usize, y0: usize, width: usize, height: usize) -> LinearImage {
        let mut out = LinearImage::black(width as u32, height as u32);
        for y in 0..height {
            for x in 0..width {
                let k = self.channels * ((y + y0) * self.width + x + x0);
                let o = 3 * (y * width + x);
                for c in 0..3 {
                    out.rgb[o + c] = self.data[k + c.min(self.channels - 1)] as f32;
                }
            }
        }
        out
    }

    /// The mean of every `scale × scale` block.
    pub fn box_down(&self, scale: usize) -> Self {
        if scale == 1 {
            return self.clone();
        }
        let (w, h, ch) = (self.width / scale, self.height / scale, self.channels);
        let mut out = Self::zeros(w, h, ch);
        let n = (scale * scale) as f64;
        for y in 0..h {
            for x in 0..w {
                let o = ch * (y * w + x);
                for b in 0..scale {
                    for a in 0..scale {
                        let k = ch * ((y * scale + b) * self.width + x * scale + a);
                        for c in 0..ch {
                            out.data[o + c] += self.data[k + c];
                        }
                    }
                }
                for c in 0..ch {
                    out.data[o + c] /= n;
                }
            }
        }
        out
    }

    /// The separable Gaussian of σ `sigma` (in the plane's samples), edges clamped.
    pub fn gaussian(&self, sigma: f64) -> Self {
        let taps = gaussian_taps(sigma);
        if taps.len() == 1 {
            return self.clone();
        }
        let (w, h, ch) = (self.width, self.height, self.channels);
        let k = (taps.len() / 2) as i64;
        let pass = |src: &[f64], along_rows: bool| -> Vec<f64> {
            let mut dst = vec![0.0; src.len()];
            for y in 0..h {
                for x in 0..w {
                    let o = ch * (y * w + x);
                    for (t, &g) in taps.iter().enumerate() {
                        let i = if along_rows {
                            let xs = (x as i64 + t as i64 - k).clamp(0, w as i64 - 1) as usize;
                            ch * (y * w + xs)
                        } else {
                            let ys = (y as i64 + t as i64 - k).clamp(0, h as i64 - 1) as usize;
                            ch * (ys * w + x)
                        };
                        for c in 0..ch {
                            dst[o + c] += g * src[i + c];
                        }
                    }
                }
            }
            dst
        };
        Self {
            data: pass(&pass(&self.data, true), false),
            ..*self
        }
    }
}

/// The mean of every `scale × scale` block of `image`.
#[cfg(test)]
#[must_use]
pub(crate) fn box_down(image: &LinearImage, scale: u32) -> LinearImage {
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
