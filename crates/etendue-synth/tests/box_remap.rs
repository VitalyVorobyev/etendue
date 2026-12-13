//! Blur off is byte for byte what it was (P25b): `remap_image_box`, which P25b refactored to share
//! its footprint with the blur's sub-pixel resampling, against its body before P25b (main at
//! `e2e61ce`, copied verbatim below), on random images and irregular LUTs with holes, both
//! pixel-centre conventions, taps 1–4.
#![cfg(feature = "images")]

use etendue_synth::images::{LinearImage, remap_image, remap_image_box};
use etendue_synth::{PixelCentre, RemapLut};

/// `remap_image_box` at `e2e61ce`, verbatim.
fn main_remap_image_box(canonical: &LinearImage, lut: &RemapLut, taps: u32) -> LinearImage {
    if taps <= 1 {
        return remap_image(canonical, lut);
    }
    let off = match lut.pixel_centre {
        PixelCentre::Integer => 0.0,
        PixelCentre::Half => 0.5,
    };
    let (w, h) = (lut.width as usize, lut.height as usize);
    let at = |i: usize, j: usize| -> [f64; 2] {
        let k = 2 * (j * w + i);
        [f64::from(lut.data[k]), f64::from(lut.data[k + 1])]
    };
    let diff = |a: [f64; 2], b: [f64; 2], d: f64| [(b[0] - a[0]) / d, (b[1] - a[1]) / d];
    let n = taps as usize;
    let weights: Vec<f64> = (0..n).map(|t| (t as f64 + 0.5) / n as f64 - 0.5).collect();
    let mut out = LinearImage::black(lut.width, lut.height);
    for j in 0..h {
        for i in 0..w {
            let c = at(i, j);
            if !(c[0].is_finite() && c[1].is_finite()) {
                continue;
            }
            let (i0, i1) = (i.saturating_sub(1), (i + 1).min(w - 1));
            let (j0, j1) = (j.saturating_sub(1), (j + 1).min(h - 1));
            let du = diff(at(i0, j), at(i1, j), (i1 - i0).max(1) as f64);
            let dv = diff(at(i, j0), at(i, j1), (j1 - j0).max(1) as f64);
            let (du, dv) = (
                if du.iter().all(|x| x.is_finite()) {
                    du
                } else {
                    [0.0; 2]
                },
                if dv.iter().all(|x| x.is_finite()) {
                    dv
                } else {
                    [0.0; 2]
                },
            );
            let mut acc = [0.0_f32; 3];
            for &b in &weights {
                for &a in &weights {
                    let x = c[0] + a * du[0] + b * dv[0] - off;
                    let y = c[1] + a * du[1] + b * dv[1] - off;
                    let p = canonical.bilinear(x, y);
                    for (a, v) in acc.iter_mut().zip(p) {
                        *a += v;
                    }
                }
            }
            let norm = (n * n) as f32;
            let k = 3 * (j * w + i);
            for (o, a) in out.rgb[k..k + 3].iter_mut().zip(acc) {
                *o = a / norm;
            }
        }
    }
    out
}

/// A deterministic generator in `[0, 1)`.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

#[test]
fn the_box_remap_is_byte_for_byte_what_it_was() {
    let mut rng = Lcg(0x2545_f491_4f6c_dd1d);
    let (cw, ch) = (61, 47);
    let mut canonical = LinearImage::black(cw, ch);
    for v in &mut canonical.rgb {
        *v = rng.next() as f32;
    }
    for pixel_centre in [PixelCentre::Integer, PixelCentre::Half] {
        for (w, h) in [(23, 17), (1, 9), (9, 1)] {
            // An irregular warp of the canonical image, a few entries missing.
            let mut data = Vec::with_capacity(2 * (w * h) as usize);
            for j in 0..h {
                for i in 0..w {
                    if rng.next() < 0.08 {
                        data.extend([f32::NAN, f32::NAN]);
                        continue;
                    }
                    let (x, y) = (f64::from(i), f64::from(j));
                    let u = 3.0 + 2.1 * x + 0.3 * y + 0.002 * x * y + 0.4 * rng.next();
                    let v = 2.0 - 0.2 * x + 2.3 * y + 0.003 * x * x + 0.4 * rng.next();
                    data.extend([u as f32, v as f32]);
                }
            }
            let lut = RemapLut {
                width: w,
                height: h,
                pixel_centre,
                data,
            };
            for taps in 1..=4 {
                let now = remap_image_box(&canonical, &lut, taps);
                let then = main_remap_image_box(&canonical, &lut, taps);
                let bits =
                    |img: &LinearImage| img.rgb.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
                assert_eq!(
                    bits(&now),
                    bits(&then),
                    "{pixel_centre:?}, {w}×{h}, taps {taps}"
                );
            }
        }
    }
}
