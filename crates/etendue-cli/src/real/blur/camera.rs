//! One camera's blur fit and what the report and the cell take from it ([`super`]'s docs).

use anyhow::{Context, Result, ensure};
use etendue_synth::twin::TwinCamera;

use super::features::{Feature, RunFeatures};
use super::fit::{Data, Params};
use super::model::{self, StatedOptics};
use super::plane::{angle_deg, fit_plane, fit_quality};
use super::report::{CameraBlurFit, FocusPlaneFit, RenderBlur, UndeterminedCamera};
use super::stats::{self, Estimate, median, quantile, robust_sigma};
use super::{BlurOptions, MIN_EXPLAINED};

/// The fewest features a camera's fit takes.
pub const MIN_FEATURES: usize = 30;

/// Every camera's fit of `found`, and the cameras it cannot fit (too few features, or no optics
/// that fit them), each with why.
pub fn fit_cameras(
    found: &RunFeatures,
    fixed: StatedOptics,
    ratio: f64,
    options: &BlurOptions,
) -> (Vec<CameraBlurFit>, Vec<UndeterminedCamera>) {
    let (mut fits, mut undetermined) = (Vec::new(), Vec::new());
    for (i, c) in found.cameras.iter().enumerate() {
        let features: Vec<&Feature> = found.features.iter().filter(|f| f.camera == i).collect();
        let n = features.len();
        match fit_camera(
            c,
            features,
            fixed,
            options.loss_px,
            ratio,
            options.fixed_tilt,
        ) {
            Ok(fit) => fits.push(fit),
            Err(e) => undetermined.push(UndeterminedCamera {
                camera: c.id.clone(),
                features: n,
                reason: format!("{e:#}"),
            }),
        }
    }
    (fits, undetermined)
}

fn estimate(value: f64, sigma: Option<f64>, cluster: Option<f64>) -> Estimate {
    Estimate {
        value,
        sigma,
        cluster_sigma: cluster,
    }
}

/// One camera's fit ([`super`]'s docs).
///
/// # Errors
///
/// Fewer than [`MIN_FEATURES`] features, or no optics that fit them.
pub fn fit_camera(
    camera: &TwinCamera,
    features: Vec<&Feature>,
    fixed: StatedOptics,
    loss_px: f64,
    ratio: f64,
    fixed_tilt: bool,
) -> Result<CameraBlurFit> {
    ensure!(
        features.len() >= MIN_FEATURES,
        "{} features with a blur: too few to fit (at least {MIN_FEATURES})",
        features.len()
    );
    let measured: Vec<f64> = features.iter().map(|f| f.sigma_px()).collect();
    let data = Data {
        camera,
        features,
        measured,
        fixed,
        loss_px,
    };
    let start = data.fit().context("no optics fit the blur")?;
    let p0 = start.params;
    let calibrated_tilt = data
        .residuals(&p0)
        .map(|r| fit_quality(&r, &data.measured))
        .context("the fitted optics do not evaluate")?;
    let chosen = match (fixed_tilt, data.fit_azimuth(&p0)) {
        (false, Some(f)) if f.cost < start.cost => f,
        _ => start,
    };
    let p = chosen.params;
    let residuals = data
        .residuals(&p)
        .context("the fitted optics do not evaluate")?;
    let se = stats::standard_errors(&data, &p, &residuals);
    let cluster = stats::view_jackknife(&data, &p);
    let (model, _) = data
        .evaluate(&p.outer())
        .context("the fitted optics do not evaluate")?;
    let (rms_px, explained) = fit_quality(&residuals, &data.measured);
    // Determined: every parameter's standard error, the larger of the two, under half its value
    // (the floor's under half a pixel: a floor near zero is determined too; the azimuth's is not
    // judged). The clustered error needs five views: with fewer, nothing says the views agree, and
    // the defocus is not determined.
    let values = stats::to_vec(&Params {
        floor_px: p.floor_px.max(1.0),
        ..p
    });
    let identified =
        explained >= MIN_EXPLAINED
            && se.sigma.iter().zip(&cluster).zip(values).enumerate().all(
                |(i, ((s, c), v))| match s {
                    Some(s) => i == 4 || c.is_some_and(|c| s.max(c) < 0.5 * v.abs()),
                    None => false,
                },
            );
    let (floor_only, _, floor_converged) = data.floor_only(model.airy_sigma_px);
    let floor_residuals: Vec<f64> = data
        .measured
        .iter()
        .map(|m| model::sigma(0.0, 1.0, model.airy_sigma_px.powi(2) + floor_only.powi(2)) - m)
        .collect();
    let (floor_rms, floor_explained) = fit_quality(&floor_residuals, &data.measured);
    let halves = [0usize, 1]
        .iter()
        .filter_map(|&h| {
            let keep: Vec<usize> = (0..data.features.len())
                .filter(|&i| data.features[i].view % 2 == h)
                .collect();
            let q = data
                .subset(&keep)
                .fit_from(&p.outer(), [p.k, p.floor_px])?
                .params;
            Some([
                q.m_p,
                q.focus_m,
                q.k,
                q.floor_px,
                q.azimuth_rad.unwrap_or(0.0).to_degrees(),
            ])
        })
        .collect();
    let focus_plane = focus_plane(&model.optics);
    // The free plane starts from the plane at the calibrated tilt, not the fitted one.
    let start_plane = data
        .evaluate(&p0.outer())
        .map_or(focus_plane, |(m, _)| self::focus_plane(&m.optics));
    let free_plane = {
        let k = &camera.params.intrinsics;
        let n = start_plane.normal;
        let c = start_plane.axis_distance_m * n[2];
        let model = camera.params.build().ok();
        model.and_then(|model| {
            fit_plane(
                &data.features,
                &data.measured,
                &model,
                (k.fx * k.fy).sqrt(),
                [n[0] / c, n[1] / c, n[2] / c],
                loss_px,
            )
        })
    };
    let plane_angle_deg = free_plane
        .as_ref()
        .map(|f| angle_deg(&f.normal, &focus_plane.normal));
    let (bands, bands_converged) = stats::bands(&data, &p, &residuals);
    let at = |i: usize| {
        (
            se.sigma.get(i).copied().flatten(),
            cluster.get(i).copied().flatten(),
        )
    };
    let [(s0, c0), (s1, c1), (s2, c2), (s3, c3), (s4, c4)] = [0, 1, 2, 3, 4].map(at);
    Ok(CameraBlurFit {
        camera: camera.id.clone(),
        features: data.features.len(),
        sigma_px: [
            quantile(&data.measured, 0.05),
            median(data.measured.clone()),
            quantile(&data.measured, 0.95),
        ],
        pupil_magnification: estimate(p.m_p, s0, c0),
        focus_m: estimate(p.focus_m, s1, c1),
        detector_ratio: estimate(p.k, s2, c2),
        floor_sigma_px: estimate(p.floor_px, s3, c3),
        tilt_azimuth_deg: p.azimuth_rad.map(|a| {
            estimate(
                a.to_degrees(),
                s4.map(f64::to_degrees),
                c4.map(f64::to_degrees),
            )
        }),
        correlation: se.correlation,
        converged: chosen.converged && start.converged && floor_converged && bands_converged,
        airy_sigma_px: model.airy_sigma_px,
        rms_px,
        robust_px: robust_sigma(&residuals),
        explained,
        floor_only: [floor_only, floor_rms, floor_explained],
        calibrated_tilt: [calibrated_tilt.0, calibrated_tilt.1],
        bands,
        halves,
        focus_plane,
        free_plane,
        plane_angle_deg,
        defocus_identified: identified,
        render: if identified {
            render(&p, model.airy_sigma_px, fixed.f_number, ratio)
        } else {
            RenderBlur {
                f_number: fixed.f_number,
                floor_sigma_px: floor_only,
                detector_ratio: ratio,
            }
        },
    })
}

/// The plane of best focus of `optics`, in its projection frame.
pub(super) fn focus_plane(optics: &etendue_core::optics::CameraOptics) -> FocusPlaneFit {
    let pobf = optics.plane_of_best_focus();
    let to_projection = optics.mech_se3_projection().inverse();
    let point = to_projection * pobf.point;
    let normal = to_projection.rotation * pobf.normal;
    let normal = if normal.z < 0.0 { -normal } else { normal };
    FocusPlaneFit {
        normal: normal.into(),
        axis_distance_m: normal.dot(&point.coords) / normal.z,
        tilt_deg: normal.z.min(1.0).acos().to_degrees(),
    }
}

/// What the cell renders for fit `p` (diffraction `airy` px at `f_number`): the f-number at which
/// the replay's ratio `ratio` gives the fitted `k · aperture`, and the floor that keeps the
/// Gaussian part (diffraction scales with the f-number).
fn render(p: &Params, airy: f64, f_number: f64, ratio: f64) -> RenderBlur {
    let n = f_number * ratio / p.k;
    let airy_render = airy * n / f_number;
    let gauss = airy * airy + p.floor_px * p.floor_px;
    RenderBlur {
        f_number: n,
        floor_sigma_px: (gauss - airy_render * airy_render).max(0.0).sqrt(),
        detector_ratio: ratio,
    }
}
