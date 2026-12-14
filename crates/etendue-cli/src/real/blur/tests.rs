//! The fit recovers the optics it is given: features blurred by a known lens.

use etendue_synth::twin::TwinCamera;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, ScheimpflugParams, SensorParams,
};

use super::features::Feature;
use super::fit::{Data, Params};
use super::model::{CameraBlurModel, StatedOptics, sigma};
use super::plane::{angle_deg, fit_plane};
use super::stats;

/// A tilted 720 × 540 camera like the six-camera rig's: f ≈ 16 mm behind 6.9 µm pixels.
fn camera() -> TwinCamera {
    TwinCamera {
        id: "cam".to_owned(),
        params: CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Scheimpflug {
                params: ScheimpflugParams {
                    tilt_x: (-5f64).to_radians(),
                    tilt_y: 2f64.to_radians(),
                },
            },
            FxFyCxCy {
                fx: 2320.0,
                fy: 2321.0,
                cx: 362.0,
                cy: 268.0,
            },
        ),
        resolution: [720, 540],
        cam_se3_rig: Isometry3::identity(),
        laser_plane: None,
    }
}

const FIXED: StatedOptics = StatedOptics {
    f_number: 4.0,
    pixel_pitch_m: 6.9e-6,
    wavelength_m: 405e-9,
};

/// Board points over views tilted in turn about x and y, 0.10–0.20 m away, whose σ is what the
/// optics `truth` give, with a deterministic ±2 % spread.
fn features(camera: &TwinCamera, truth: &Params) -> Vec<Feature> {
    let model = camera.params.build().unwrap();
    let mut out = Vec::new();
    for view in 0..12usize {
        let a = (view as f64 * 0.9).sin() * 0.45;
        let b = (view as f64 * 1.7).cos() * 0.45;
        let depth = 0.13 + 0.05 * (view as f64 * 0.6).sin();
        let pose = Isometry3::from_parts(
            Translation3::new(0.0, 0.0, depth),
            UnitQuaternion::from_euler_angles(a, b, 0.0),
        );
        let normal = pose.rotation * -Vector3::z();
        for i in 0..15 {
            for j in 0..12 {
                let local = Point3::new(-0.035 + i as f64 * 0.005, -0.028 + j as f64 * 0.005, 0.0);
                let p = pose * local;
                let Some(px) = model.project_point(&p) else {
                    continue;
                };
                if !(5.0..715.0).contains(&px.x) || !(5.0..535.0).contains(&px.y) {
                    continue;
                }
                out.push(Feature {
                    camera: 0,
                    view,
                    point: i * 12 + j,
                    in_camera: p,
                    normal,
                    pixel: [px.x, px.y],
                    psf_px2: [0.0; 3],
                    residual_px2: None,
                });
            }
        }
    }
    let lens = CameraBlurModel::new(
        camera,
        &FIXED,
        truth.m_p,
        truth.focus_m,
        truth.azimuth_rad.unwrap_or(0.0),
    )
    .unwrap();
    let refs: Vec<&Feature> = out.iter().collect();
    let defocus = lens.defocus_variance(&refs, false);
    let gauss = lens.airy_sigma_px.powi(2) + truth.floor_px.powi(2);
    let mut kept = Vec::new();
    for (n, (mut f, d)) in out.into_iter().zip(defocus).enumerate() {
        if !d.is_finite() {
            continue;
        }
        let s = sigma(d, truth.k, gauss) * (1.0 + 0.02 * (n as f64 * 2.3).sin());
        f.psf_px2 = [s * s, 0.0, s * s];
        kept.push(f);
    }
    kept
}

fn data<'a>(camera: &'a TwinCamera, features: &'a [Feature]) -> Data<'a> {
    Data {
        camera,
        measured: features.iter().map(Feature::sigma_px).collect(),
        features: features.iter().collect(),
        fixed: FIXED,
        loss_px: 0.2,
    }
}

#[test]
fn the_fit_recovers_the_optics_that_blurred_the_features() {
    let camera = camera();
    let truth = Params {
        m_p: 2.4,
        focus_m: 0.142,
        azimuth_rad: Some(6f64.to_radians()),
        k: 1.4,
        floor_px: 0.65,
    };
    let features = features(&camera, &truth);
    assert!(features.len() > 500, "{} features", features.len());
    let data = data(&camera, &features);
    let at_calibrated = data.fit().unwrap();
    assert!(at_calibrated.converged);
    let fitted = data.fit_azimuth(&at_calibrated.params).unwrap();
    assert!(fitted.converged);
    let p = fitted.params;
    assert!((p.m_p - truth.m_p).abs() < 0.1, "m_p {}", p.m_p);
    assert!(
        (p.focus_m - truth.focus_m).abs() < 1e-3,
        "focus {}",
        p.focus_m
    );
    let azimuth = p.azimuth_rad.unwrap();
    assert!(
        (azimuth - truth.azimuth_rad.unwrap()).abs() < 1f64.to_radians(),
        "azimuth {}°",
        azimuth.to_degrees()
    );
    assert!((p.k - truth.k).abs() < 0.03, "ratio {}", p.k);
    assert!(
        (p.floor_px - truth.floor_px).abs() < 0.03,
        "floor {}",
        p.floor_px
    );

    // Its residuals are the spread put in (±2 %), and it has standard errors.
    let residuals = data.residuals(&p).unwrap();
    let relative = (residuals
        .iter()
        .zip(&data.measured)
        .map(|(r, m)| (r / m).powi(2))
        .sum::<f64>()
        / residuals.len() as f64)
        .sqrt();
    assert!(relative < 0.02, "relative RMS {relative}");
    let se = stats::standard_errors(&data, &p, &residuals);
    assert_eq!(se.sigma.len(), 5);
    assert!(se.sigma.iter().all(Option::is_some), "{se:?}");
    let correlation = se.correlation.unwrap();
    for (a, row) in correlation.iter().enumerate() {
        assert!((row[a] - 1.0).abs() < 1e-12);
        assert!(row.iter().all(|r| r.abs() <= 1.0 + 1e-12));
    }

    // One ratio over every band of the fit's σ (loosely below 1 px, where the floor dominates and
    // a band alone hardly sees the ratio).
    let (bands, converged) = stats::bands(&data, &p, &residuals);
    assert!(converged);
    for band in bands {
        let tolerance = if band.sigma_px[1] <= 1.0 { 0.1 } else { 0.05 };
        assert!(
            (band.local_ratio - truth.k).abs() < tolerance,
            "{:?}: ratio {}",
            band.sigma_px,
            band.local_ratio
        );
    }

    // The plane free of the lens model lies on the lens's plane of best focus.
    let (lens, _) = data.evaluate(&p.outer()).unwrap();
    let focus = super::camera::focus_plane(&lens.optics);
    let n = focus.normal;
    let c = focus.axis_distance_m * n[2];
    let k = &camera.params.intrinsics;
    let free = fit_plane(
        &data.features,
        &data.measured,
        &camera.params.build().unwrap(),
        (k.fx * k.fy).sqrt(),
        [n[0] / c * 0.98, n[1] / c * 1.05, n[2] / c * 1.02],
        0.2,
    )
    .unwrap();
    let apart = angle_deg(&free.normal, &n);
    assert!(apart < 2.0, "free plane {apart}° from the lens's");
}

#[test]
fn a_camera_in_focus_over_the_run_is_its_floor_alone() {
    // A run whose blur is the floor alone (no defocus shows): the fit must say so rather than
    // invent optics.
    let camera = camera();
    let features = features(
        &camera,
        &Params {
            m_p: 2.0,
            focus_m: 0.15,
            azimuth_rad: None,
            k: 0.0,
            floor_px: 0.5,
        },
    );
    let fit =
        super::fit_camera(&camera, features.iter().collect(), FIXED, 0.2, 1.14, false).unwrap();
    assert!(!fit.defocus_identified, "explained {}", fit.explained);
    assert!(
        (fit.floor_only[0] - 0.5).abs() < 0.03,
        "{:?}",
        fit.floor_only
    );
    assert!((fit.render.floor_sigma_px - fit.floor_only[0]).abs() < 1e-12);
    assert_eq!(fit.render.f_number, FIXED.f_number);
}

#[test]
fn a_camera_with_too_few_features_is_undetermined_not_fatal() {
    let camera = camera();
    let features = features(
        &camera,
        &Params {
            m_p: 2.4,
            focus_m: 0.142,
            azimuth_rad: None,
            k: 1.4,
            floor_px: 0.65,
        },
    );
    let few: Vec<&Feature> = features
        .iter()
        .take(super::camera::MIN_FEATURES - 1)
        .collect();
    let e = super::fit_camera(&camera, few, FIXED, 0.2, 1.14, false).unwrap_err();
    assert!(e.to_string().contains("too few"), "{e}");
}
