//! What calibration-rs makes of the bench's images: each image detected at [`DITHERS`] offsets
//! across one DN before the 8-bit rounding, the per-feature medians, which features are unstable
//! or marginal, and the translation and affine part of two images' centre differences.

// Shared by the G25.2 and G25.3 tests, each of which uses a part.
#![allow(dead_code)]

use std::collections::HashMap;

use vision_calibration_detect::{Feature, GrayImageView};
use vision_calibration_pipeline::dataset_runner::detect_target;

use super::bench::{SIZE, Target};
use super::pattern::{INK, PAPER};

/// The dither offsets per image.
pub const DITHERS: u32 = 32;

/// The image in 8 bits, `offset` DN added before rounding.
fn gray(v: &[f64], offset: f64) -> Vec<u8> {
    v.iter()
        .map(|x| (x * 255.0 + offset).round().clamp(0.0, 255.0) as u8)
        .collect()
}

fn detect_offset(target: &Target, image: &[f64], offset: f64) -> Vec<Feature> {
    let g = gray(image, offset);
    detect_target(
        GrayImageView::new(SIZE[0], SIZE[1], &g).unwrap(),
        &target.spec,
        Some(&target.detector),
    )
    .unwrap()
}

/// A feature over the dithers: its board point, the offsets that found it, its centre and PSF
/// covariance (the medians over those offsets), and whether its centres are multimodal.
pub struct MeanFeature {
    pub key: [u64; 3],
    pub found: u32,
    pub image_xy: [f64; 2],
    pub psf_px: Option<[f64; 3]>,
    pub unstable: bool,
}

impl MeanFeature {
    /// In the image's detection set: found at half the offsets or more.
    pub fn counted(&self) -> bool {
        2 * self.found >= DITHERS
    }

    /// Found at 25–75 % of the offsets.
    pub fn marginal(&self) -> bool {
        (DITHERS..=3 * DITHERS).contains(&(4 * self.found))
    }
}

/// The median (NaN of none).
pub fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n == 0 {
        f64::NAN
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// `1.4826 · MAD`: the SD of a normal sample, robustly.
fn robust_sd(v: &[f64]) -> f64 {
    let mut c = v.to_vec();
    let m = median(&mut c);
    let mut d: Vec<f64> = v.iter().map(|x| (x - m).abs()).collect();
    1.4826 * median(&mut d)
}

/// The multimodality test of one coordinate's centres over the dithers: sorted, split at their
/// largest gap into two groups of at least 10 % (and 3) each, the gap wider than 0.002 px and
/// than 4 times the larger group's robust SD (1.4826 MAD).
pub fn multimodal(values: &[f64]) -> bool {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let least = (n / 10).max(3);
    if n < 2 * least {
        return false;
    }
    let Some((i, gap)) = (least..=n - least)
        .map(|i| (i, v[i] - v[i - 1]))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return false;
    };
    let spread = robust_sd(&v[..i]).max(robust_sd(&v[i..]));
    gap > 0.002 && gap > 4.0 * spread
}

/// Every feature found at any of the [`DITHERS`] offsets `(d + ½)/DITHERS − ½` DN, sorted by
/// board point, and the number of offsets that found anything.
pub fn detect_mean(target: &Target, image: &[f64]) -> (Vec<MeanFeature>, u32) {
    type Found = (Vec<[f64; 2]>, Vec<[f64; 3]>);
    let mut per: HashMap<[u64; 3], Found> = HashMap::new();
    let mut any = 0;
    // The offsets on every core, in offset order.
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut results: Vec<Vec<Feature>> = (0..DITHERS).map(|_| Vec::new()).collect();
    std::thread::scope(|s| {
        for (t, chunk) in results
            .chunks_mut(DITHERS.div_ceil(threads as u32) as usize)
            .enumerate()
        {
            let first = t * DITHERS.div_ceil(threads as u32) as usize;
            s.spawn(move || {
                for (i, out) in chunk.iter_mut().enumerate() {
                    let d = (first + i) as f64;
                    *out = detect_offset(target, image, (d + 0.5) / f64::from(DITHERS) - 0.5);
                }
            });
        }
    });
    for features in results {
        if features.is_empty() {
            continue;
        }
        any += 1;
        for f in features {
            let e = per.entry(f.world_xyz.map(f64::to_bits)).or_default();
            e.0.push(f.image_xy);
            if let Some(b) = f.blur {
                e.1.push(b.psf_px);
            }
        }
    }
    let mut out: Vec<MeanFeature> = per
        .into_iter()
        .map(|(key, (xy, psf))| {
            let coord = |c: usize| xy.iter().map(|p| p[c]).collect::<Vec<_>>();
            let (x, y) = (coord(0), coord(1));
            let psf_px = (psf.len() == xy.len()).then(|| {
                [0, 1, 2].map(|c| median(&mut psf.iter().map(|p| p[c]).collect::<Vec<_>>()))
            });
            MeanFeature {
                key,
                found: xy.len() as u32,
                image_xy: [median(&mut x.clone()), median(&mut y.clone())],
                psf_px,
                unstable: multimodal(&x) || multimodal(&y),
            }
        })
        .collect();
    out.sort_by_key(|f| f.key);
    (out, any)
}

/// `image` with a deterministic uniform noise of RMS `rms` of the contrast added (half-width
/// `√3·rms`), from `seed`: the detector's repeatability on a change of that size, which carries
/// no geometry.
pub fn perturbed(image: &[f64], rms: f64, seed: u64) -> Vec<f64> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64 ^ seed.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let half = 3f64.sqrt() * rms * (PAPER - INK);
    image
        .iter()
        .map(|v| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let u = (state >> 11) as f64 / (1_u64 << 53) as f64;
            v + (2.0 * u - 1.0) * half
        })
        .collect()
}

/// A feature's centre and its centre difference (px).
pub type Pair = ([f64; 2], [f64; 2]);

/// The centre differences `b − a` (px) of the features both count, with `a`'s centres; `keep`
/// filters `a`'s features.
pub fn matched(
    a: &[MeanFeature],
    b: &[MeanFeature],
    keep: impl Fn(&MeanFeature) -> bool,
) -> Vec<Pair> {
    let by: HashMap<_, _> = b
        .iter()
        .filter(|f| f.counted())
        .map(|f| (f.key, f))
        .collect();
    a.iter()
        .filter(|f| f.counted() && keep(f))
        .filter_map(|f| {
            let g = by.get(&f.key)?;
            Some((
                f.image_xy,
                [g.image_xy[0] - f.image_xy[0], g.image_xy[1] - f.image_xy[1]],
            ))
        })
        .collect()
}

/// Largest and median of the differences' lengths, and how many exceed `limit`.
pub fn spread(d: &[Pair], limit: f64) -> (f64, f64, usize) {
    let mut l: Vec<f64> = d.iter().map(|(_, d)| d[0].hypot(d[1])).collect();
    if l.is_empty() {
        return (0.0, 0.0, 0);
    }
    let over = l.iter().filter(|v| **v > limit).count();
    let m = median(&mut l);
    (l[l.len() - 1], m, over)
}

/// The differences fitted as a translation and an affine map about the centres' mean,
/// `d ≈ t + A (x − x̄)`: `t` (px), and the residual's RMS and largest length (px).
pub fn affine_fit(d: &[Pair]) -> Option<([f64; 2], f64, f64)> {
    let n = d.len();
    if n < 4 {
        return None;
    }
    let mean = |f: &dyn Fn(&Pair) -> f64| d.iter().map(f).sum::<f64>() / n as f64;
    let (mx, my) = (mean(&|p| p.0[0]), mean(&|p| p.0[1]));
    // Normal equations of the centred design [x − x̄, y − ȳ]; the intercept is the mean.
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for (x, _) in d {
        let (u, v) = (x[0] - mx, x[1] - my);
        sxx += u * u;
        sxy += u * v;
        syy += v * v;
    }
    let det = sxx * syy - sxy * sxy;
    if det.abs() < 1e-12 {
        return None;
    }
    let mut t = [0.0; 2];
    let mut a = [[0.0; 2]; 2];
    for c in 0..2 {
        t[c] = mean(&|p| p.1[c]);
        let (mut bu, mut bv) = (0.0, 0.0);
        for (x, dd) in d {
            bu += (x[0] - mx) * (dd[c] - t[c]);
            bv += (x[1] - my) * (dd[c] - t[c]);
        }
        a[c] = [(syy * bu - sxy * bv) / det, (sxx * bv - sxy * bu) / det];
    }
    let (mut ss, mut worst) = (0.0, 0.0_f64);
    for (x, dd) in d {
        let (u, v) = (x[0] - mx, x[1] - my);
        let r = [0, 1].map(|c| dd[c] - t[c] - a[c][0] * u - a[c][1] * v);
        let l = r[0].hypot(r[1]);
        ss += l * l;
        worst = worst.max(l);
    }
    Some((t, (ss / n as f64).sqrt(), worst))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_clusters_are_multimodal_and_one_is_not() {
        let one: Vec<f64> = (0..32).map(|i| 0.001 * f64::from(i % 5)).collect();
        assert!(!multimodal(&one));
        let two: Vec<f64> = (0..32)
            .map(|i| if i < 12 { 0.0 } else { 0.05 } + 0.0005 * f64::from(i % 3))
            .collect();
        assert!(multimodal(&two));
    }

    #[test]
    fn the_fit_recovers_a_translation_and_an_affine_map() {
        let d: Vec<_> = (0..20)
            .map(|i| {
                let x = [f64::from(i % 5) * 30.0, f64::from(i / 5) * 40.0];
                let (u, v) = (x[0] - 60.0, x[1] - 60.0);
                (x, [0.003 + 1e-4 * u, -0.002 + 2e-5 * u - 5e-5 * v])
            })
            .collect();
        let (t, rms, worst) = affine_fit(&d).unwrap();
        assert!((t[0] - 0.003).abs() < 1e-12 && (t[1] + 0.002).abs() < 1e-12);
        assert!(rms < 1e-12 && worst < 1e-12);
    }
}
