//! The blur's inputs from a canonical render (ADR 0004): the image at the remap's sub-pixels, and
//! the depth at the pixels.

use crate::images::{LinearImage, footprint};
use crate::{PixelCentre, RemapLut};

/// The canonical render resampled onto the calibrated camera at `taps × taps` sub-pixels per
/// pixel: a `taps·w × taps·h` image whose sub-pixel `(taps·i + a, taps·j + b)` is the bilinear
/// sample [`crate::images::remap_image_box`] averages as its tap `(a, b)` of pixel `(i, j)`. So
/// [`crate::blur::box_down`] of it is the box remap (to rounding), and
/// [`crate::blur::BlurOperator::apply_supersampled`] blurs it at the sub-pixels. A pixel without
/// a LUT entry is black.
#[must_use]
pub fn remap_subpixels(canonical: &LinearImage, lut: &RemapLut, taps: u32) -> LinearImage {
    let off = match lut.pixel_centre {
        PixelCentre::Integer => 0.0,
        PixelCentre::Half => 0.5,
    };
    let n = taps.max(1) as usize;
    let (w, h) = (lut.width as usize, lut.height as usize);
    let weights: Vec<f64> = (0..n).map(|t| (t as f64 + 0.5) / n as f64 - 0.5).collect();
    let mut out = LinearImage::black(lut.width * n as u32, lut.height * n as u32);
    let stride = w * n;
    for j in 0..h {
        for i in 0..w {
            let Some((c, du, dv)) = footprint(lut, i, j) else {
                continue;
            };
            for (bi, &b) in weights.iter().enumerate() {
                for (ai, &a) in weights.iter().enumerate() {
                    let x = c[0] + a * du[0] + b * dv[0] - off;
                    let y = c[1] + a * du[1] + b * dv[1] - off;
                    let k = 3 * ((j * n + bi) * stride + i * n + ai);
                    out.rgb[k..k + 3].copy_from_slice(&canonical.bilinear(x, y));
                }
            }
        }
    }
    out
}

/// A canonical depth pass (`width × height`, row-major) at the calibrated camera's pixels: the
/// canonical pixel nearest each LUT entry (a depth is not interpolated across an edge). `NaN`
/// where the LUT has no entry or falls outside the pass.
#[must_use]
pub fn remap_depth(depth: &[f32], width: u32, height: u32, lut: &RemapLut) -> Vec<f32> {
    let off = match lut.pixel_centre {
        PixelCentre::Integer => 0.0,
        PixelCentre::Half => 0.5,
    };
    lut.data
        .chunks_exact(2)
        .map(|uv| {
            let (u, v) = (f64::from(uv[0]) - off, f64::from(uv[1]) - off);
            if !(u.is_finite() && v.is_finite()) {
                return f32::NAN;
            }
            let (x, y) = (u.round(), v.round());
            if x < 0.0 || y < 0.0 || x >= f64::from(width) || y >= f64::from(height) {
                return f32::NAN;
            }
            depth[y as usize * width as usize + x as usize]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blur::box_down;
    use crate::images::remap_image_box;
    use crate::{CanonicalCamera, CanonicalSpec, remap_lut};
    use vision_calibration_core::{
        BrownConrady5, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    #[test]
    fn the_subpixels_average_to_the_box_remap() {
        let params = CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::BrownConrady5 {
                params: BrownConrady5 {
                    k1: -0.2,
                    ..BrownConrady5::default()
                },
            },
            SensorParams::Identity,
            FxFyCxCy {
                fx: 60.0,
                fy: 62.0,
                cx: 15.5,
                cy: 11.5,
            },
        );
        let spec = CanonicalSpec {
            supersample: 3.0,
            ..CanonicalSpec::default()
        };
        let cam = CanonicalCamera::cover(&params, [32, 24], &spec, PixelCentre::Integer).unwrap();
        let lut = remap_lut(&params, [32, 24], &cam).unwrap();
        let [cw, ch] = cam.resolution;
        let mut canonical = LinearImage::black(cw, ch);
        for (k, v) in canonical.rgb.iter_mut().enumerate() {
            *v = ((k * 7919) % 101) as f32 / 100.0;
        }
        let boxed = remap_image_box(&canonical, &lut, 3);
        let fine = box_down(&remap_subpixels(&canonical, &lut, 3), 3);
        for (a, b) in boxed.rgb.iter().zip(&fine.rgb) {
            assert!((a - b).abs() < 1e-6, "{a} {b}");
        }
        let depth: Vec<f32> = (0..cw * ch).map(|k| k as f32).collect();
        let d = remap_depth(&depth, cw, ch, &lut);
        let uv = lut.get(10, 7).unwrap();
        assert_eq!(
            d[7 * 32 + 10],
            depth[(uv[1].round() as u32 * cw + uv[0].round() as u32) as usize]
        );
    }
}
