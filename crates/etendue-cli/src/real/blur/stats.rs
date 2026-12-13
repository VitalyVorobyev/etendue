//! How good a camera's blur fit is: its residuals, its parameters' uncertainty, and whether one
//! detector ratio holds over the camera's σ range.
//!
//! - The standard errors are the Gauss–Newton ones of the inliers (|r| ≤ 3 robust σ):
//!   `s² (JᵀJ)⁻¹`, `J` the residuals' derivatives by central differences. They describe the
//!   measurement noise only; the halves (even and odd views fitted apart) show what the model's
//!   errors add.
//! - The ratio over σ: in each band of measured σ the ratio alone is refitted with the rest held
//!   ([`super::fit::Data::local_k`]); a constant ratio gives the same in every band.

use nalgebra::DMatrix;
use serde::{Deserialize, Serialize};

use super::fit::{Data, Params};

/// A value and its standard error.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Estimate {
    pub value: f64,
    /// Its standard error (the measurement noise only), if the fit determines it.
    pub sigma: Option<f64>,
}

/// One band of measured σ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct SigmaBand {
    /// The band of the fit's σ (px), `[low, high)`.
    pub sigma_px: [f64; 2],
    pub features: usize,
    /// Mean and RMS of `σ_model − σ_measured` (px).
    pub mean_residual_px: f64,
    pub rms_px: f64,
    /// The ratio that fits this band alone, the rest of the fit held.
    pub local_ratio: f64,
}

/// The bands of measured σ the report splits a camera into (px).
pub const BANDS: [f64; 8] = [0.0, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 99.0];

/// The fewest features a band needs to be reported.
pub const MIN_BAND: usize = 30;

pub fn median(mut v: Vec<f64>) -> f64 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len().is_multiple_of(2) {
        0.5 * (v[m - 1] + v[m])
    } else {
        v[m]
    }
}

/// `1.4826 · median |r − median r|`.
pub fn robust_sigma(r: &[f64]) -> f64 {
    let m = median(r.to_vec());
    1.4826 * median(r.iter().map(|x| (x - m).abs()).collect())
}

/// The quantile `p` of `v` (nearest rank).
pub fn quantile(v: &[f64], p: f64) -> f64 {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn to_vec(p: &Params) -> Vec<f64> {
    let mut v = vec![p.m_p, p.focus_m, p.k, p.floor_px];
    if p.azimuth_rad != 0.0 {
        v.push(p.azimuth_rad);
    }
    v
}

fn from_vec(v: &[f64]) -> Params {
    Params {
        m_p: v[0],
        focus_m: v[1],
        k: v[2],
        floor_px: v[3],
        azimuth_rad: v.get(4).copied().unwrap_or(0.0),
    }
}

/// The standard errors of `p`'s parameters: `m_p`, focus, ratio, floor, and the tilt's azimuth if
/// it was fitted.
#[must_use]
pub fn standard_errors(data: &Data<'_>, p: &Params, residuals: &[f64]) -> Vec<Option<f64>> {
    let s = robust_sigma(residuals);
    let inlier: Vec<bool> = residuals
        .iter()
        .map(|r| r.is_finite() && r.abs() <= 3.0 * s)
        .collect();
    let base = to_vec(p);
    let n_p = base.len();
    let none = vec![None; n_p];
    let steps: Vec<f64> = (0..n_p)
        .map(|i| match i {
            0 => 1e-4 * base[0],
            1 => 1e-5 * base[1],
            2 => 1e-5 * base[2],
            3 => 1e-4 * base[3].max(1e-2),
            _ => 1e-4,
        })
        .collect();
    let mut columns: Vec<Vec<f64>> = Vec::with_capacity(n_p);
    for (i, h) in steps.iter().enumerate() {
        let at = |sign: f64| {
            let mut v = base.clone();
            v[i] += sign * h;
            data.residuals(&from_vec(&v))
        };
        let (Some(plus), Some(minus)) = (at(1.0), at(-1.0)) else {
            return none;
        };
        columns.push(
            plus.iter()
                .zip(&minus)
                .map(|(a, b)| (a - b) / (2.0 * h))
                .collect(),
        );
    }
    let mut jtj = DMatrix::<f64>::zeros(n_p, n_p);
    let (mut ss, mut n) = (0.0, 0usize);
    for (k, &ok) in inlier.iter().enumerate() {
        if !ok || columns.iter().any(|c| !c[k].is_finite()) {
            continue;
        }
        for a in 0..n_p {
            for b in 0..n_p {
                jtj[(a, b)] += columns[a][k] * columns[b][k];
            }
        }
        ss += residuals[k] * residuals[k];
        n += 1;
    }
    if n <= n_p {
        return none;
    }
    let s2 = ss / (n - n_p) as f64;
    match jtj.try_inverse() {
        Some(inv) => (0..n_p)
            .map(|i| {
                let v = inv[(i, i)] * s2;
                (v.is_finite() && v >= 0.0).then(|| v.sqrt())
            })
            .collect(),
        None => none,
    }
}

/// The bands of the fit's σ with at least [`MIN_BAND`] features. They are bands of the model's σ,
/// not the measured one: binned by the measured σ, the noise alone would put the low bands' features
/// below the model and the high bands' above it (regression to the mean), a ratio rising with σ
/// that is not there.
#[must_use]
pub fn bands(data: &Data<'_>, p: &Params, residuals: &[f64]) -> Vec<SigmaBand> {
    let Some((model, defocus)) = data.evaluate(&p.outer()) else {
        return Vec::new();
    };
    BANDS
        .windows(2)
        .filter_map(|w| {
            let subset: Vec<usize> = (0..data.measured.len())
                .filter(|&i| {
                    let fitted = data.measured[i] + residuals[i];
                    fitted >= w[0] && fitted < w[1]
                })
                .collect();
            if subset.len() < MIN_BAND {
                return None;
            }
            let n = subset.len() as f64;
            let mean = subset.iter().map(|&i| residuals[i]).sum::<f64>() / n;
            let rms = (subset.iter().map(|&i| residuals[i].powi(2)).sum::<f64>() / n).sqrt();
            Some(SigmaBand {
                sigma_px: [w[0], w[1]],
                features: subset.len(),
                mean_residual_px: mean,
                rms_px: rms,
                local_ratio: data.local_k(p, &defocus, model.airy_sigma_px, &subset),
            })
        })
        .collect()
}
