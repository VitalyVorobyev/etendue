//! Whole-image stages of the operator: the box-down between levels and the Gaussian.

use super::super::kernel::gaussian_taps;
use crate::images::LinearImage;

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
pub(super) fn gaussian(rgb: &[f64], width: u32, height: u32, sigma: f64) -> Vec<f64> {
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
