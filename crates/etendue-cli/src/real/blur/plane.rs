//! The plane of best focus the blur measurements put, free of any lens model.
//!
//! Along each feature's ray the defocus grows with `|1/z − 1/z_f|`, `z_f` where the ray meets the
//! plane of best focus; a plane `a x + b y + c z = 1` (camera frame) meets the ray `(x_n, y_n, 1)`
//! at `1/z_f = a x_n + b y_n + c`. The model is
//! `σ² = σ₀² + 1/12 + (κ g |1/z − (a x_n + b y_n + c)|)²`, `g` the calibrated model's local scale
//! over its focal length (distortion), five parameters fitted by soft-L1 in σ. Its plane is what
//! gate G25.5 compares a lens model's plane of best focus with, and a replay's with the real one.
//!
//! This law is a measurement model, not lens physics, and is the one stated exception to
//! `etendue-optics` being the single home of blur math (ADR 0012, Consequences): it has no pupil,
//! no focal length and no tilt, and exists to disagree with the lens model where that is wrong.
//! Every lens quantity the fit reports comes from `etendue-optics`.

use etendue_core::solver::nelder_mead::{Options, minimise};
use nalgebra::{Point3, Vector3};
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraModel;

use super::features::Feature;
use super::model::PIXEL_VARIANCE;

/// A fitted plane of best focus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FreePlane {
    /// Its unit normal in the camera's projection frame, toward +z.
    pub normal: [f64; 3],
    /// Where it crosses the optical axis, from the entrance pupil (m).
    pub axis_distance_m: f64,
    /// Its tilt from the image plane: the normal's angle to the optical axis (degrees).
    pub tilt_deg: f64,
    /// `κ` (px · m) and the floor `σ₀` (px).
    pub kappa_px_m: f64,
    pub floor_px: f64,
    /// RMS of `σ_model − σ_measured` (px) and the variance explained.
    pub rms_px: f64,
    pub explained: f64,
}

/// The angle (degrees) between two planes' normals.
#[must_use]
pub fn angle_deg(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    let (a, b) = (Vector3::from(*a), Vector3::from(*b));
    (a.dot(&b).abs() / (a.norm() * b.norm()))
        .min(1.0)
        .acos()
        .to_degrees()
}

/// The calibrated model's local scale over its focal length at the ray of `p`: the root mean
/// square singular value of the pixel's Jacobian in normalised coordinates, over `√(fx fy)`.
fn scale(model: &CameraModel, p: &Point3<f64>, f: f64) -> f64 {
    let (x, y) = (p.x / p.z, p.y / p.z);
    let h = 1e-6;
    let at = |dx: f64, dy: f64| model.project_point(&Point3::new(x + dx, y + dy, 1.0));
    match (at(h, 0.0), at(-h, 0.0), at(0.0, h), at(0.0, -h)) {
        (Some(a), Some(b), Some(c), Some(d)) => {
            let j = [
                (a.x - b.x) / (2.0 * h),
                (c.x - d.x) / (2.0 * h),
                (a.y - b.y) / (2.0 * h),
                (c.y - d.y) / (2.0 * h),
            ];
            (0.5 * j.iter().map(|v| v * v).sum::<f64>()).sqrt() / f
        }
        _ => 1.0,
    }
}

/// The free plane of `features` (one camera's), with the measured σ `measured`, from a start
/// plane `start` (`[a, b, c]`) and soft-L1 scale `loss_px`.
#[must_use]
pub fn fit_plane(
    features: &[&Feature],
    measured: &[f64],
    model: &CameraModel,
    focal_px: f64,
    start: [f64; 3],
    loss_px: f64,
) -> Option<FreePlane> {
    let rows: Vec<[f64; 4]> = features
        .iter()
        .map(|f| {
            let p = &f.in_camera;
            [p.x / p.z, p.y / p.z, 1.0 / p.z, scale(model, p, focal_px)]
        })
        .collect();
    let predict = |q: &[f64], r: &[f64; 4]| {
        let g = (r[2] - (q[0] * r[0] + q[1] * r[1] + q[2])).abs();
        let d = q[3].exp() * r[3] * g;
        (q[4] * q[4] + PIXEL_VARIANCE + d * d).sqrt()
    };
    let s = loss_px;
    let cost = |q: &[f64]| -> f64 {
        rows.iter()
            .zip(measured)
            .map(|(r, m)| {
                let e = (predict(q, r) - m) / s;
                2.0 * s * s * ((1.0 + e * e).sqrt() - 1.0)
            })
            .sum()
    };
    // κ from the start plane: the median of √(σ² − σ₀² − 1/12) / |Δ(1/z)| with σ₀ = 0.5 px.
    let mut ratios: Vec<f64> = rows
        .iter()
        .zip(measured)
        .filter_map(|(r, m)| {
            let g = (r[2] - (start[0] * r[0] + start[1] * r[1] + start[2])).abs() * r[3];
            let d2 = m * m - 0.25 - PIXEL_VARIANCE;
            (g > 1e-3 && d2 > 0.0).then(|| d2.sqrt() / g)
        })
        .collect();
    if ratios.is_empty() {
        return None;
    }
    ratios.sort_by(f64::total_cmp);
    let kappa = ratios[ratios.len() / 2];
    let x0 = vec![start[0], start[1], start[2], kappa.ln(), 0.5];
    let mut simplex = vec![x0.clone()];
    for (i, step) in [0.3, 0.3, 0.1 * start[2].abs().max(0.5), 0.3, 0.2]
        .iter()
        .enumerate()
    {
        let mut v = x0.clone();
        v[i] += step;
        simplex.push(v);
    }
    let mut best = minimise(
        cost,
        simplex,
        Options {
            cost_tolerance: 1e-9 * measured.len() as f64 * s * s,
            max_iterations: 4000,
        },
    );
    // Restart from the minimum until it stops moving (the simplex can stall on a long valley).
    for _ in 0..3 {
        let x = best.point.clone();
        let mut simplex = vec![x.clone()];
        for i in 0..5 {
            let mut v = x.clone();
            v[i] += if i == 3 {
                0.05
            } else {
                0.02 * x[i].abs().max(0.1)
            };
            simplex.push(v);
        }
        let again = minimise(
            cost,
            simplex,
            Options {
                cost_tolerance: 1e-9 * measured.len() as f64 * s * s,
                max_iterations: 4000,
            },
        );
        if again.cost >= best.cost - 1e-9 * best.cost.abs() {
            break;
        }
        best = again;
    }
    let q = &best.point;
    let n = Vector3::new(q[0], q[1], q[2]);
    let norm = n.norm();
    let normal = if n.z < 0.0 { -n / norm } else { n / norm };
    let residuals: Vec<f64> = rows
        .iter()
        .zip(measured)
        .map(|(r, m)| predict(q, r) - m)
        .collect();
    let (rms_px, explained) = fit_quality(&residuals, measured);
    Some(FreePlane {
        normal: normal.into(),
        axis_distance_m: 1.0 / q[2],
        tilt_deg: normal.z.min(1.0).acos().to_degrees(),
        kappa_px_m: q[3].exp(),
        floor_px: q[4].abs(),
        rms_px,
        explained,
    })
}

/// The RMS of `residuals` and the share of `measured`'s variance they leave out.
#[must_use]
pub fn fit_quality(residuals: &[f64], measured: &[f64]) -> (f64, f64) {
    let pairs: Vec<(f64, f64)> = residuals
        .iter()
        .zip(measured)
        .filter(|(r, _)| r.is_finite())
        .map(|(r, m)| (*r, *m))
        .collect();
    let n = pairs.len().max(1) as f64;
    let rms = (pairs.iter().map(|(r, _)| r * r).sum::<f64>() / n).sqrt();
    let var = |v: &mut dyn Iterator<Item = f64>| {
        let v: Vec<f64> = v.collect();
        let mean = v.iter().sum::<f64>() / n;
        v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n
    };
    let vr = var(&mut pairs.iter().map(|p| p.0));
    let vm = var(&mut pairs.iter().map(|p| p.1));
    (rms, 1.0 - vr / vm)
}
