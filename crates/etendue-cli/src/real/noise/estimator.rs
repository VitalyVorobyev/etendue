//! The pixel-noise estimator of one 8-bit frame: a high-pass residual at every flat pixel, binned
//! by the pixel's local level.
//!
//! - **Residual**: Immerkær's operator, `N = [1 −2 1; −2 4 −2; 1 −2 1] / 6`, the product of two
//!   second differences. It removes every local polynomial with no `x²y²`-type term (planes,
//!   quadrics, `x²y`), and its weights' squares sum to 1, so on white noise of variance σ² its
//!   output has variance σ². The numerator `6·r` of an integer image is an integer, so each bin
//!   keeps its exact histogram.
//! - **Flat pixels**: a pixel is used when the gradient (central differences) of the image
//!   smoothed by a 9-tap binomial in x and in y (σ = √2 px) is below `max(max_gradient,
//!   max_relative_gradient · level)` everywhere in its 5×5 neighbourhood, and no pixel of its 3×3
//!   neighbourhood is at the floor code or at the ceiling (clipped noise is not noise). A bin
//!   whose level is within 3 σ of the floor or the ceiling is dropped: its noise is clipped in
//!   pixels whose neighbourhood did not show it. The smoothing keeps the noise's own gradient (about 0.07 σ per px) under the
//!   threshold; the relative term lets a lit area's illumination gradient through, which the
//!   operator removes anyway.
//! - **Level**: the value at the pixel smoothed by a 5-tap binomial (σ = 1 px).
//! - **Variance**: per bin, the residuals' variance after iterative clipping at 4 σ, corrected for
//!   the clipping of a normal distribution.
//! - **Whiteness**: the operator assumes noise independent from pixel to pixel. Each bin also
//!   keeps the horizontal second difference at a lag of two pixels, `x[i−2] − 2x[i] + x[i+2]`
//!   (variance 6σ² on white noise, but weighted to lower frequencies than the operator): the ratio
//!   of the two variances is 1 on white noise and well below 1 on noise smoothed across pixels
//!   (demosaicing, resampling, filtering), where the operator reads low.
//!
//! What it measures is the frame's whole high-frequency noise, temporal and fixed-pattern, plus
//! any content the operator and the mask let through (an upward bias on texture), less what the
//! gradient mask removes with the edges (a slight downward bias: a pixel whose noise raises the
//! smoothed gradient is dropped more often). Quantisation adds its 1/12 DN² only where the noise
//! spreads a pixel over more than one code (σ ≳ 0.5 DN): on a flat area quieter than that, the
//! neighbours round alike and the operator cancels the rounding.

use serde::{Deserialize, Serialize};

/// Upper edges of the level bins (DN): about four bins per doubling; a bin holds
/// `[previous edge, edge)`, the first from 1 DN.
pub const LEVEL_EDGES: [f64; 25] = [
    2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 14.0, 17.0, 20.0, 24.0, 28.0, 34.0, 40.0, 48.0, 57.0,
    68.0, 80.0, 96.0, 114.0, 136.0, 161.0, 192.0, 254.0,
];

/// The numerator `6·r` of the operator on an 8-bit image lies in `±16·255`.
const SPAN: i32 = 16 * 255;

/// The second difference of an 8-bit image lies in `±4·255`.
const SPAN_2: i32 = 4 * 255;

/// Variance of a unit normal truncated to ±4: `1 − 2·4·φ(4)/(2Φ(4) − 1)`.
const TRUNCATED_4: f64 = 0.998_930;

/// Neighbouring residuals overlap: on white noise, `Σ ρ²` over all lags of the 2-D operator is
/// `(1 + 2·(2/3)² + 2·(1/6)²)² ≈ 3.78`, so `n` pixels count as `n / 3.78` for the variance's
/// standard error.
const OVERLAP: f64 = 3.78;

/// Which pixels the estimator uses.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EstimatorSettings {
    /// The largest smoothed gradient a flat pixel's 5×5 neighbourhood may have, DN per pixel...
    pub max_gradient_dn_per_px: f64,
    /// ... or this share of the pixel's level per pixel, if larger.
    pub max_relative_gradient_per_px: f64,
    /// The fewest pixels a bin needs to be reported.
    pub min_pixels: u64,
}

impl Default for EstimatorSettings {
    fn default() -> Self {
        Self {
            max_gradient_dn_per_px: 0.5,
            max_relative_gradient_per_px: 0.01,
            min_pixels: 1000,
        }
    }
}

/// The noise in one level bin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelBin {
    /// The bin's mean level, DN.
    pub level_dn: f64,
    /// Flat pixels in it.
    pub pixels: u64,
    /// The residuals' clipped variance, DN².
    pub variance_dn2: f64,
    /// Its standard error, DN² (the pixels' overlap allowed for; module docs).
    pub variance_se_dn2: f64,
    /// `√variance`, DN.
    pub sigma_dn: f64,
    /// The variance over the horizontal lag-2 second difference's (module docs): 1 on white
    /// noise.
    pub whiteness: f64,
}

/// One bin's histogram of residual numerators and its levels.
#[derive(Clone)]
struct Bin {
    hist: Vec<u64>,
    /// The horizontal second differences at lag 2, index `d + SPAN_2`.
    second: Vec<u64>,
    level_sum: f64,
    count: u64,
}

/// Residuals binned by level, accumulated over frames.
#[derive(Clone)]
pub struct Bins {
    bins: Vec<Bin>,
    /// The highest floor and the lowest ceiling of the frames added.
    floor: u16,
    ceiling: u16,
}

impl Default for Bins {
    fn default() -> Self {
        let bin = Bin {
            hist: vec![0; (2 * SPAN + 1) as usize],
            second: vec![0; (2 * SPAN_2 + 1) as usize],
            level_sum: 0.0,
            count: 0,
        };
        Self {
            bins: vec![bin; LEVEL_EDGES.len()],
            floor: 0,
            ceiling: u16::MAX,
        }
    }
}

/// An 8-bit frame, or a region of one.
pub struct Frame<'a> {
    pub dn: &'a [u16],
    /// The full frame's width.
    pub width: usize,
    /// The region, `[x, y, w, h]`.
    pub roi: [usize; 4],
    /// The code clipped noise piles up at below (the black level, rounded down).
    pub floor: u16,
    /// The code saturated pixels pile up at ([`super::frames::Histogram::ceiling`]).
    pub ceiling: u16,
}

impl Bins {
    /// Add `frame`'s flat pixels.
    pub fn add(&mut self, frame: &Frame<'_>, settings: &EstimatorSettings) {
        let [x0, y0, w, h] = frame.roi;
        if w < 7 || h < 7 {
            return;
        }
        self.floor = self.floor.max(frame.floor);
        self.ceiling = self.ceiling.min(frame.ceiling);
        let at = |x: usize, y: usize| frame.dn[(y0 + y) * frame.width + x0 + x];
        let raw: Vec<f32> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (y, x)))
            .map(|(y, x)| f32::from(at(x, y)))
            .collect();
        let smooth = binomial(&raw, w, h);
        let wide = binomial(&smooth, w, h);
        let t = settings.max_gradient_dn_per_px as f32;
        let rel = settings.max_relative_gradient_per_px as f32;
        let mut steep = vec![true; w * h];
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                let gx = 0.5 * (wide[i + 1] - wide[i - 1]);
                let gy = 0.5 * (wide[i + w] - wide[i - w]);
                steep[i] = gx.hypot(gy) >= t.max(rel * wide[i]);
            }
        }
        let clipped: Vec<bool> = raw
            .iter()
            .map(|&v| v <= f32::from(frame.floor) || v >= f32::from(frame.ceiling))
            .collect();
        let steep = dilate(&steep, w, h, 2);
        let clipped = dilate(&clipped, w, h, 1);
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let i = y * w + x;
                if steep[i] || clipped[i] {
                    continue;
                }
                let level = f64::from(smooth[i]);
                let Some(b) = LEVEL_EDGES.iter().position(|&e| level < e) else {
                    continue;
                };
                if level < 1.0 {
                    continue;
                }
                let p = |dx: isize, dy: isize| {
                    i32::from(at((x as isize + dx) as usize, (y as isize + dy) as usize))
                };
                let k = p(-1, -1) - 2 * p(0, -1) + p(1, -1) - 2 * p(-1, 0) + 4 * p(0, 0)
                    - 2 * p(1, 0)
                    + p(-1, 1)
                    - 2 * p(0, 1)
                    + p(1, 1);
                let bin = &mut self.bins[b];
                bin.hist[(k + SPAN).clamp(0, 2 * SPAN) as usize] += 1;
                let d = p(-2, 0) - 2 * p(0, 0) + p(2, 0);
                bin.second[(d + SPAN_2).clamp(0, 2 * SPAN_2) as usize] += 1;
                bin.level_sum += level;
                bin.count += 1;
            }
        }
    }

    /// Add another accumulator's pixels.
    pub fn merge(&mut self, other: &Self) {
        for (a, b) in self.bins.iter_mut().zip(&other.bins) {
            for (x, y) in a.hist.iter_mut().zip(&b.hist) {
                *x += y;
            }
            for (x, y) in a.second.iter_mut().zip(&b.second) {
                *x += y;
            }
            a.level_sum += b.level_sum;
            a.count += b.count;
        }
        self.floor = self.floor.max(other.floor);
        self.ceiling = self.ceiling.min(other.ceiling);
    }

    /// The bins with at least `settings.min_pixels` pixels, and 3 σ from the floor and the
    /// ceiling.
    #[must_use]
    pub fn finish(&self, settings: &EstimatorSettings) -> Vec<LevelBin> {
        self.bins
            .iter()
            .filter(|b| b.count >= settings.min_pixels.max(2))
            .filter_map(|b| {
                let variance = clipped_variance(&b.hist, SPAN, 6.0)?;
                let second = clipped_variance(&b.second, SPAN_2, 6.0_f64.sqrt())?;
                let level = b.level_sum / b.count as f64;
                let reach = 3.0 * variance.sqrt();
                if level - reach < f64::from(self.floor) || level + reach > f64::from(self.ceiling)
                {
                    return None;
                }
                Some(LevelBin {
                    level_dn: level,
                    pixels: b.count,
                    variance_dn2: variance,
                    variance_se_dn2: variance * (2.0 * OVERLAP / b.count as f64).sqrt(),
                    sigma_dn: variance.sqrt(),
                    whiteness: variance / second,
                })
            })
            .collect()
    }
}

/// The variance (DN²) of the values `k / scale` in `hist` (index `k + span`), clipped at 4 σ about
/// their mean until it settles, and corrected for the clipping.
fn clipped_variance(hist: &[u64], span: i32, scale: f64) -> Option<f64> {
    let moments = |lo: f64, hi: f64| {
        let (mut n, mut s, mut s2) = (0.0, 0.0, 0.0);
        for (i, &c) in hist.iter().enumerate() {
            let r = (i as f64 - f64::from(span)) / scale;
            if c > 0 && r >= lo && r <= hi {
                let c = c as f64;
                n += c;
                s += c * r;
                s2 += c * r * r;
            }
        }
        if n < 2.0 {
            return None;
        }
        let mean = s / n;
        Some((mean, (s2 / n - mean * mean).max(0.0)))
    };
    let (mut mean, mut var) = moments(f64::NEG_INFINITY, f64::INFINITY)?;
    let mut clipped = false;
    for _ in 0..20 {
        let half = 4.0 * var.sqrt();
        let (m, v) = moments(mean - half, mean + half)?;
        clipped = true;
        let settled = (v - var).abs() <= 1e-9 * var.max(1e-12);
        (mean, var) = (m, v);
        if settled {
            break;
        }
    }
    Some(if clipped { var / TRUNCATED_4 } else { var })
}

/// `v` smoothed by the binomial `[1 4 6 4 1]/16` in x, then in y, edges clamped.
fn binomial(v: &[f32], w: usize, h: usize) -> Vec<f32> {
    const K: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    let clamp = |i: isize, n: usize| i.clamp(0, n as isize - 1) as usize;
    let mut tmp = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            tmp[y * w + x] = (0..5)
                .map(|k| K[k] * v[y * w + clamp(x as isize + k as isize - 2, w)])
                .sum();
        }
    }
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            out[y * w + x] = (0..5)
                .map(|k| K[k] * tmp[clamp(y as isize + k as isize - 2, h) * w + x])
                .sum();
        }
    }
    out
}

/// `mask` dilated by a `(2r + 1)²` square (in x, then in y); outside the image counts as set.
fn dilate(mask: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let any = |get: &dyn Fn(isize) -> Option<bool>, c: usize| {
        (c as isize - r as isize..=c as isize + r as isize).any(|j| get(j).unwrap_or(true))
    };
    let mut tmp = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let get = |j: isize| {
                (0..w as isize)
                    .contains(&j)
                    .then(|| mask[y * w + j as usize])
            };
            tmp[y * w + x] = any(&get, x);
        }
    }
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let get = |j: isize| {
                (0..h as isize)
                    .contains(&j)
                    .then(|| tmp[j as usize * w + x])
            };
            out[y * w + x] = any(&get, y);
        }
    }
    out
}
