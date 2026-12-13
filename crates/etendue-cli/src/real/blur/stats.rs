//! How good a camera's blur fit is: its residuals, its parameters' uncertainty, and whether one
//! detector ratio holds over the camera's σ range.
//!
//! - The standard errors ([`Estimate::sigma`]) are the Gauss–Newton ones of the inliers
//!   (|r| ≤ 3 robust σ): `s² (JᵀJ)⁻¹`, `J` the residuals' derivatives by central differences. They
//!   assume independent features and carry no sandwich correction for the soft-L1 loss; a camera's
//!   few thousand features come from a score of views, and a view's features share its pose's
//!   errors, so they are too small. [`correlation`] is the same matrix normalised.
//! - The view-clustered standard errors ([`Estimate::cluster_sigma`]) are a jackknife over the
//!   views ([`view_jackknife`]): the fit repeated with each view left out, started from the full
//!   fit. They allow for whatever a view's features share; with a score of views they are
//!   themselves uncertain by about a sixth.
//! - The ratio over σ: in each band of the fit's σ the ratio alone is refitted with the rest held
//!   ([`super::fit::Data::local_k`]); a constant ratio gives the same in every band.

use nalgebra::DMatrix;
use serde::{Deserialize, Serialize};

use super::fit::{Data, Params};

/// A value and its standard errors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Estimate {
    pub value: f64,
    /// Its Gauss–Newton standard error on the inliers, `s² (JᵀJ)⁻¹`, if the fit determines it: the
    /// features taken as independent, no correction for the robust loss (module docs). A lower
    /// bound.
    pub sigma: Option<f64>,
    /// Its view-clustered standard error, a jackknife over the views (module docs), if computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cluster_sigma: Option<f64>,
}

/// One band of the fit's σ.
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

/// The bands of the fit's σ the report splits a camera into (px).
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

/// `p`'s parameters in the report's order: `m_p`, focus, ratio, floor, and the tilt's azimuth if
/// it was fitted.
#[must_use]
pub fn to_vec(p: &Params) -> Vec<f64> {
    let mut v = vec![p.m_p, p.focus_m, p.k, p.floor_px];
    v.extend(p.azimuth_rad);
    v
}

fn from_vec(v: &[f64]) -> Params {
    Params {
        m_p: v[0],
        focus_m: v[1],
        k: v[2],
        floor_px: v[3],
        azimuth_rad: v.get(4).copied(),
    }
}

/// The Gauss–Newton uncertainty of a fit (module docs): each parameter's standard error, in
/// [`to_vec`]'s order, and their correlation matrix if `JᵀJ` inverts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Uncertainty {
    pub sigma: Vec<Option<f64>>,
    pub correlation: Option<Vec<Vec<f64>>>,
}

/// The Gauss–Newton uncertainty of `p`'s parameters ([`to_vec`]'s order).
#[must_use]
pub fn standard_errors(data: &Data<'_>, p: &Params, residuals: &[f64]) -> Uncertainty {
    let s = robust_sigma(residuals);
    let inlier: Vec<bool> = residuals
        .iter()
        .map(|r| r.is_finite() && r.abs() <= 3.0 * s)
        .collect();
    let base = to_vec(p);
    let n_p = base.len();
    let none = Uncertainty {
        sigma: vec![None; n_p],
        correlation: None,
    };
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
    let Some(inv) = jtj.try_inverse() else {
        return none;
    };
    let sigma: Vec<Option<f64>> = (0..n_p)
        .map(|i| {
            let v = inv[(i, i)] * s2;
            (v.is_finite() && v >= 0.0).then(|| v.sqrt())
        })
        .collect();
    let correlation = sigma.iter().all(Option::is_some).then(|| {
        (0..n_p)
            .map(|a| {
                (0..n_p)
                    .map(|b| inv[(a, b)] / (inv[(a, a)] * inv[(b, b)]).sqrt())
                    .collect()
            })
            .collect()
    });
    Uncertainty { sigma, correlation }
}

/// The view-clustered standard errors of `p` ([`to_vec`]'s order): the jackknife over the views of
/// `data`'s features, each view left out in turn and the rest refitted from `p` (the azimuth
/// fitted if `p` fits it). `None` for a parameter with fewer than 5 views, or where a refit fails.
#[must_use]
pub fn view_jackknife(data: &Data<'_>, p: &Params) -> Vec<Option<f64>> {
    let n_p = to_vec(p).len();
    let mut views: Vec<usize> = data.features.iter().map(|f| f.view).collect();
    views.sort_unstable();
    views.dedup();
    if views.len() < 5 {
        return vec![None; n_p];
    }
    let mut fits: Vec<Vec<f64>> = Vec::with_capacity(views.len());
    for &v in &views {
        let keep: Vec<usize> = (0..data.features.len())
            .filter(|&i| data.features[i].view != v)
            .collect();
        let without = data.subset(&keep);
        match without.fit_from(&p.outer(), [p.k, p.floor_px]) {
            Some(f) => fits.push(to_vec(&f.params)),
            None => return vec![None; n_p],
        }
    }
    let g = fits.len() as f64;
    (0..n_p)
        .map(|i| {
            let mean = fits.iter().map(|f| f[i]).sum::<f64>() / g;
            let ss: f64 = fits.iter().map(|f| (f[i] - mean).powi(2)).sum();
            Some(((g - 1.0) / g * ss).sqrt())
        })
        .collect()
}

/// The bands of the fit's σ with at least [`MIN_BAND`] features. They are bands of the model's σ,
/// not the measured one: binned by the measured σ, the noise alone would put the low bands' features
/// below the model and the high bands' above it (regression to the mean), a ratio rising with σ
/// that is not there.
///
/// Also whether every band's ratio search converged.
#[must_use]
pub fn bands(data: &Data<'_>, p: &Params, residuals: &[f64]) -> (Vec<SigmaBand>, bool) {
    let Some((model, defocus)) = data.evaluate(&p.outer()) else {
        return (Vec::new(), true);
    };
    let mut converged = true;
    let bands = BANDS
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
                local_ratio: {
                    let (k, ok) = data.local_k(p, &defocus, model.airy_sigma_px, &subset);
                    converged &= ok;
                    k
                },
            })
        })
        .collect();
    (bands, converged)
}
