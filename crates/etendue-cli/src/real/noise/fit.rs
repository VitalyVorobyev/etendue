//! The photon-transfer law fitted to the level bins, and the sensor it implies.
//!
//! A linear sensor's noise at a signal `s` DN above black is `var = a + b·s` DN²: `b` is the
//! conversion gain K (DN per electron, shot noise), `a = K²σ_read² + 1/12` (read noise in
//! electrons, and quantisation, which [`super::estimator`] sees only where σ ≳ 0.5 DN). Fixed-
//! pattern noise (PRNU, `∝ s²`) is not fitted: over the levels of these images it cannot be told
//! from shot noise, and it would raise `b`.

use serde::{Deserialize, Serialize};

use super::estimator::LevelBin;

/// Quantisation's variance, DN² (uniform rounding).
pub const QUANTISATION_DN2: f64 = 1.0 / 12.0;

/// `var = a + b·(level − black)`, fitted.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhotonTransfer {
    /// The black level the signal is counted from, DN.
    pub black_level_dn: f64,
    /// Intercept `a`, DN², and its standard error.
    pub a_dn2: f64,
    pub a_se_dn2: f64,
    /// Slope `b`, DN² per DN (DN per electron), and its standard error.
    pub b: f64,
    pub b_se: f64,
    /// The level range of the bins fitted, DN.
    pub levels_dn: [f64; 2],
    pub bins: usize,
    /// χ² of the fit per degree of freedom, with the bins' standard errors.
    pub chi2_per_dof: f64,
}

impl PhotonTransfer {
    /// The noise the fit gives at `level_dn`, DN.
    #[must_use]
    pub fn sigma_at(&self, level_dn: f64) -> f64 {
        (self.a_dn2 + self.b * (level_dn - self.black_level_dn))
            .max(0.0)
            .sqrt()
    }
}

/// The sensor a fit implies, under the law of the module docs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquivalentSensor {
    /// Conversion gain at the frame's readout, DN per electron (`b`).
    pub gain_dn_per_electron: f64,
    /// Read noise, DN: `√(a − 1/12)`, 0 when `a` is under quantisation's 1/12.
    pub read_noise_dn: f64,
    /// Read noise, electrons.
    pub read_noise_electrons: f64,
    /// Electrons at the top code: `(top − black) / K`.
    pub electrons_at_top_code: f64,
}

/// The fit through `bins` with a level at least 1 DN above `black_level_dn`, weighted by their
/// standard errors; `None` with fewer than two such bins.
#[must_use]
pub fn fit(bins: &[LevelBin], black_level_dn: f64) -> Option<PhotonTransfer> {
    let used: Vec<&LevelBin> = bins
        .iter()
        .filter(|b| b.level_dn - black_level_dn >= 1.0 && b.variance_se_dn2 > 0.0)
        .collect();
    if used.len() < 2 {
        return None;
    }
    let (mut sw, mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for b in &used {
        let w = b.variance_se_dn2.powi(-2);
        let x = b.level_dn - black_level_dn;
        sw += w;
        sx += w * x;
        sy += w * b.variance_dn2;
        sxx += w * x * x;
        sxy += w * x * b.variance_dn2;
    }
    let det = sw * sxx - sx * sx;
    if det <= 0.0 {
        return None;
    }
    let b = (sw * sxy - sx * sy) / det;
    let a = (sy - b * sx) / sw;
    let chi2: f64 = used
        .iter()
        .map(|bin| {
            let r = bin.variance_dn2 - a - b * (bin.level_dn - black_level_dn);
            (r / bin.variance_se_dn2).powi(2)
        })
        .sum();
    let dof = (used.len() as f64 - 2.0).max(1.0);
    let levels = used.iter().map(|b| b.level_dn);
    Some(PhotonTransfer {
        black_level_dn,
        a_dn2: a,
        a_se_dn2: (sxx / det).sqrt(),
        b,
        b_se: (sw / det).sqrt(),
        levels_dn: [
            levels.clone().fold(f64::INFINITY, f64::min),
            levels.fold(f64::NEG_INFINITY, f64::max),
        ],
        bins: used.len(),
        chi2_per_dof: chi2 / dof,
    })
}

/// The sensor `fit` implies at a readout whose top code is `top`; `None` for a slope that is not
/// positive.
#[must_use]
pub fn equivalent(fit: &PhotonTransfer, top: f64) -> Option<EquivalentSensor> {
    (fit.b > 0.0).then(|| {
        let read_dn = (fit.a_dn2 - QUANTISATION_DN2).max(0.0).sqrt();
        EquivalentSensor {
            gain_dn_per_electron: fit.b,
            read_noise_dn: read_dn,
            read_noise_electrons: read_dn / fit.b,
            electrons_at_top_code: (top - fit.black_level_dn) / fit.b,
        }
    })
}
