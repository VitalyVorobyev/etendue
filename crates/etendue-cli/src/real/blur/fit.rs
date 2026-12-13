//! The fit of one camera's blur: pupil magnification, focus, detector ratio and floor.
//!
//! The f-number is fixed: only the product of the detector ratio and the aperture enters the
//! defocus term, so one of them must be stated. With the stated f-number the fit finds the ratio
//! `k`; the ratio is not a property of the detector alone (gate G25.3: it varies with σ and the
//! target, and a real lens's PSF is not an ideal disc), so it is fitted per camera and its
//! constancy over the camera's σ range is reported ([`super::stats`]).
//!
//! The search is the in-tree Nelder–Mead, deterministic: an outer simplex over `(m_p, focus)` from
//! a grid of starts (and then with the tilt's azimuth, [`Data::fit_azimuth`]), each of its points
//! building the camera's blur optics once and solving the inner `(k, floor)` on the cached defocus
//! variances. The loss is soft-L1 in σ with scale
//! `loss_px`, so a few misread blurs do not steer the fit.

use etendue_core::solver::nelder_mead::{Options, minimise};
use etendue_synth::twin::TwinCamera;

use super::features::Feature;
use super::model::{CameraBlurModel, StatedOptics, sigma};

/// One camera's fitted blur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub m_p: f64,
    /// The focus distance from the image-plane datum (m).
    pub focus_m: f64,
    /// The azimuth the physical tilt is turned by beyond the calibrated tilt's (rad), if fitted.
    pub azimuth_rad: Option<f64>,
    /// The detector's σ per model σ on the defocus term, at the fixed f-number.
    pub k: f64,
    /// The floor σ (px).
    pub floor_px: f64,
}

impl Params {
    /// The outer parameters ([`Data::evaluate`]).
    #[must_use]
    pub fn outer(&self) -> Vec<f64> {
        let mut v = vec![self.m_p, self.focus_m];
        v.extend(self.azimuth_rad);
        v
    }
}

/// A fit's parameters, its robust cost, and whether every simplex in it met its cost tolerance
/// (rather than stopping at its iteration cap).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    pub params: Params,
    pub cost: f64,
    pub converged: bool,
}

/// A camera's features and what its fit is scored on.
pub struct Data<'a> {
    pub camera: &'a TwinCamera,
    pub features: Vec<&'a Feature>,
    pub measured: Vec<f64>,
    pub fixed: StatedOptics,
    /// The soft-L1 scale (px).
    pub loss_px: f64,
}

/// The penalty of a feature the defocus model refuses, in units of the loss scale squared.
const REFUSED: f64 = 10.0;

fn soft_l1(r: f64, s: f64) -> f64 {
    2.0 * s * s * ((1.0 + (r / s) * (r / s)).sqrt() - 1.0)
}

impl<'a> Data<'a> {
    /// The features `keep` (indices) alone, fitted alike.
    #[must_use]
    pub fn subset(&self, keep: &[usize]) -> Data<'a> {
        Data {
            camera: self.camera,
            features: keep.iter().map(|&i| self.features[i]).collect(),
            measured: keep.iter().map(|&i| self.measured[i]).collect(),
            fixed: self.fixed,
            loss_px: self.loss_px,
        }
    }

    /// The robust cost of `(k, floor)` on defocus variances `defocus` with diffraction `airy`.
    pub(super) fn cost(&self, defocus: &[f64], airy: f64, k: f64, floor: f64) -> f64 {
        let gauss = airy * airy + floor * floor;
        defocus
            .iter()
            .zip(&self.measured)
            .map(|(d, m)| {
                if d.is_finite() {
                    soft_l1(sigma(*d, k, gauss) - m, self.loss_px)
                } else {
                    REFUSED * self.loss_px * self.loss_px
                }
            })
            .sum()
    }

    /// The best `(k, floor)` on `defocus`, from `start`, its cost and whether it converged.
    fn inner(&self, defocus: &[f64], airy: f64, start: [f64; 2]) -> ([f64; 2], f64, bool) {
        let cost = |p: &[f64]| {
            if p[0] <= 0.0 || p[1] < 0.0 {
                return f64::INFINITY;
            }
            self.cost(defocus, airy, p[0], p[1])
        };
        let [k, s] = start;
        let m = minimise(
            cost,
            vec![vec![k, s], vec![k * 1.2, s], vec![k, s + 0.2]],
            Options {
                cost_tolerance: 1e-9 * self.scale(),
                max_iterations: 400,
            },
        );
        ([m.point[0], m.point[1]], m.cost, m.converged)
    }

    fn scale(&self) -> f64 {
        self.measured.len() as f64 * self.loss_px * self.loss_px
    }

    /// The camera's model at `outer` (`m_p`, focus, and the tilt's azimuth if it has three values),
    /// its defocus variances.
    pub fn evaluate(&self, outer: &[f64]) -> Option<(CameraBlurModel, Vec<f64>)> {
        let (m_p, focus_m) = (outer[0], outer[1]);
        if !(0.2..=8.0).contains(&m_p) || focus_m <= 0.0 {
            return None;
        }
        let azimuth = outer.get(2).copied().unwrap_or(0.0);
        let model = CameraBlurModel::new(self.camera, &self.fixed, m_p, focus_m, azimuth).ok()?;
        let defocus = model.defocus_variance(&self.features, false);
        Some((model, defocus))
    }

    /// The fit at the calibrated tilt from the grid of starts: `m_p` 1, 2, 3 and focus at the
    /// features' depth quartiles (plus the image distance, for a datum distance).
    #[must_use]
    pub fn fit(&self) -> Option<Fitted> {
        let mut z: Vec<f64> = self.features.iter().map(|f| f.in_camera.z).collect();
        z.sort_by(f64::total_cmp);
        let q = |p: f64| z[((z.len() - 1) as f64 * p).round() as usize];
        let k = &self.camera.params.intrinsics;
        let v0 = (k.fx * k.fy).sqrt() * self.fixed.pixel_pitch_m;
        let mut best: Option<Fitted> = None;
        for m_p in [1.0, 2.0, 3.0] {
            for depth in [q(0.25), q(0.5), q(0.75)] {
                if let Some(found) = self.fit_from(&[m_p, depth + v0], [1.0, 0.5])
                    && best.is_none_or(|b| found.cost < b.cost)
                {
                    best = Some(found);
                }
            }
        }
        best
    }

    /// The fit with the tilt's azimuth free too, from the fit `p` at the calibrated tilt.
    #[must_use]
    pub fn fit_azimuth(&self, p: &Params) -> Option<Fitted> {
        self.fit_from(&[p.m_p, p.focus_m, 0.0], [p.k, p.floor_px])
    }

    /// The fit from `outer` (`m_p`, focus[, azimuth]) and an inner start `(k, floor)`.
    #[must_use]
    pub fn fit_from(&self, outer: &[f64], inner: [f64; 2]) -> Option<Fitted> {
        let mut last = inner;
        let cost = |p: &[f64]| -> f64 {
            let Some((model, defocus)) = self.evaluate(p) else {
                return f64::INFINITY;
            };
            let (found, c, _) = self.inner(&defocus, model.airy_sigma_px, last);
            last = found;
            c
        };
        // Steps: 0.4 in m_p, 8 % of the focus, 5° of azimuth.
        let steps = [0.4, 0.08 * outer[1], 5_f64.to_radians()];
        let mut simplex = vec![outer.to_vec()];
        for i in 0..outer.len() {
            let mut v = outer.to_vec();
            v[i] += steps[i];
            simplex.push(v);
        }
        let mut m = minimise(
            cost,
            simplex,
            Options {
                cost_tolerance: 1e-7 * self.scale(),
                max_iterations: 300 * outer.len() as u32,
            },
        );
        // One restart from the minimum, in case the simplex collapsed early.
        let mut simplex = vec![m.point.clone()];
        for i in 0..outer.len() {
            let mut v = m.point.clone();
            v[i] += 0.25 * steps[i];
            simplex.push(v);
        }
        let mut last = inner;
        let again = minimise(
            |p: &[f64]| {
                let Some((model, defocus)) = self.evaluate(p) else {
                    return f64::INFINITY;
                };
                let (found, c, _) = self.inner(&defocus, model.airy_sigma_px, last);
                last = found;
                c
            },
            simplex,
            Options {
                cost_tolerance: 1e-7 * self.scale(),
                max_iterations: 300 * outer.len() as u32,
            },
        );
        // The restart is what the result rests on: it must have met its tolerance.
        let converged = again.converged;
        if again.cost < m.cost {
            m = again;
        }
        if !m.cost.is_finite() {
            return None;
        }
        let (model, defocus) = self.evaluate(&m.point)?;
        let ([k, floor_px], cost, inner_converged) =
            self.inner(&defocus, model.airy_sigma_px, inner);
        Some(Fitted {
            params: Params {
                m_p: m.point[0],
                focus_m: m.point[1],
                azimuth_rad: m.point.get(2).copied(),
                k,
                floor_px,
            },
            cost,
            converged: converged && inner_converged,
        })
    }

    /// The residuals `σ_model − σ_measured` (px) of `p`, NaN where the model refuses a feature.
    #[must_use]
    pub fn residuals(&self, p: &Params) -> Option<Vec<f64>> {
        let (model, defocus) = self.evaluate(&p.outer())?;
        let gauss = model.airy_sigma_px.powi(2) + p.floor_px * p.floor_px;
        Some(
            defocus
                .iter()
                .zip(&self.measured)
                .map(|(d, m)| sigma(*d, p.k, gauss) - m)
                .collect(),
        )
    }

    /// The floor-only model (no defocus): its σ (px), robust cost and whether it converged.
    #[must_use]
    pub fn floor_only(&self, airy: f64) -> (f64, f64, bool) {
        let defocus = vec![0.0; self.measured.len()];
        let m = minimise(
            |p: &[f64]| {
                if p[0] < 0.0 {
                    f64::INFINITY
                } else {
                    self.cost(&defocus, airy, 1.0, p[0])
                }
            },
            vec![vec![0.5], vec![1.0]],
            Options {
                cost_tolerance: 1e-9 * self.scale(),
                max_iterations: 300,
            },
        );
        (m.point[0], m.cost, m.converged)
    }

    /// The ratio alone that fits the features `subset` (indices) best, the rest of `p` held, and
    /// whether its search converged.
    #[must_use]
    pub fn local_k(&self, p: &Params, defocus: &[f64], airy: f64, subset: &[usize]) -> (f64, bool) {
        let gauss = airy * airy + p.floor_px * p.floor_px;
        let m = minimise(
            |q: &[f64]| {
                if q[0] <= 0.0 {
                    return f64::INFINITY;
                }
                subset
                    .iter()
                    .filter(|&&i| defocus[i].is_finite())
                    .map(|&i| {
                        soft_l1(
                            sigma(defocus[i], q[0], gauss) - self.measured[i],
                            self.loss_px,
                        )
                    })
                    .sum()
            },
            vec![vec![p.k], vec![p.k * 1.1]],
            Options {
                cost_tolerance: 1e-12,
                max_iterations: 300,
            },
        );
        (m.point[0], m.converged)
    }
}
