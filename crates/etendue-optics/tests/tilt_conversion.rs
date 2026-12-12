//! Calibrated (model) against physical sensor tilt: exact about one axis, and about both the
//! error a skew-free model leaves, bounded over `|τ| ≤ 15°` on one axis, `≤ 1°` on the other and
//! `m_p ∈ [0.5, 3]`.
//!
//! ```bash
//! cargo test -p etendue-optics --test tilt_conversion -- --nocapture
//! ```

use etendue_optics::{CameraOptics, Lens, model_tilt_from_physical, physical_tilt_from_model};
use nalgebra::{Matrix3, Vector3};

const DEG: f64 = std::f64::consts::PI / 180.0;

/// The exact map from the projection frame's normalised coordinates `q = (x/z, y/z, 1)` to pixels:
/// the chief ray leaves E′ along `−(q_x/m_p, q_y/m_p, 1)` and meets the sensor.
fn homography(cam: &CameraOptics) -> Matrix3<f64> {
    let m = cam.pupil_magnification();
    let scale = Matrix3::from_diagonal(&Vector3::new(1.0 / m, 1.0 / m, 1.0));
    let s = cam.sensor_plane();
    let exit = Vector3::new(0.0, 0.0, cam.cardinal_points().exit_pupil);
    let big_m = (exit * s.normal.transpose() - Matrix3::identity() * s.normal.dot(&exit)) * scale;
    let ns = s.normal.transpose() * scale;
    let [cx, cy] = cam.principal_point();
    let p = cam.pixel_pitch_m();
    Matrix3::from_rows(&[
        ns * cx - s.x_axis.transpose() * big_m / p,
        ns * cy - s.y_axis.transpose() * big_m / p,
        ns,
    ])
}

/// The skew of the camera whose map to pixels is `h`, relative to its focal length, from
/// `Ω = h hᵀ = U Uᵀ` (`h = U Q`, U upper triangular): the same for `h R`, any rotation R, so no
/// rotation of the projection frame removes it.
fn relative_skew(h: &Matrix3<f64>) -> f64 {
    let o = h * h.transpose();
    let fy = (o[(1, 1)] - o[(1, 2)] * o[(1, 2)] / o[(2, 2)]).sqrt();
    (o[(0, 1)] - o[(0, 2)] * o[(1, 2)] / o[(2, 2)]) / fy / fy
}

fn camera(mp: f64, tilt: [f64; 2]) -> CameraOptics {
    let lens = Lens::new(0.016, 4.0)
        .with_principal_gap_m(0.004)
        .with_pupil_magnification(mp);
    CameraOptics::new(lens, 3.45e-6, 0.3, tilt, [720.0, 540.0]).unwrap()
}

#[test]
fn the_homography_is_the_cameras_projection() {
    // The test's homography against the camera's own geometry: a direction's chief ray, traced.
    let cam = camera(2.3, [0.2, -0.05]);
    let h = homography(&cam);
    let exit = nalgebra::Point3::new(0.0, 0.0, cam.cardinal_points().exit_pupil);
    for q in [Vector3::new(0.1, -0.2, 1.0), Vector3::new(-0.3, 0.05, 1.0)] {
        let m = cam.pupil_magnification();
        let dir = -Vector3::new(q.x / m, q.y / m, 1.0);
        let n = cam.sensor_plane().normal;
        let hit = exit + dir * (-n.dot(&exit.coords) / n.dot(&dir));
        let pixel = cam.sensor_pixel(&hit);
        let p = h * q;
        assert!((pixel.coords - p.xy() / p.z).norm() < 1e-9);
    }
}

#[test]
fn about_one_axis_the_conversion_is_exact() {
    for mp in [0.5, 1.0, 1.7, 2.3, 3.0] {
        for t in [-15.0, -4.0, 0.5, 10.0, 15.0] {
            let tau: f64 = t * DEG;
            let expected = libm::atan(libm::tan(tau) / mp);
            for (physical, axis) in [([tau, 0.0], 0), ([0.0, tau], 1)] {
                let model = model_tilt_from_physical(physical, mp).unwrap();
                assert!((model[axis] - expected).abs() < 1e-15, "{model:?}");
                assert_eq!(model[1 - axis], 0.0);
                let back = physical_tilt_from_model(model, mp).unwrap();
                assert!((back[axis] - tau).abs() < 1e-15);
                // The camera with this tilt has no skew: it is calibration-rs's model exactly.
                let cam = camera(mp, physical);
                let own = model_tilt_from_physical(physical, cam.pupil_magnification()).unwrap();
                assert_eq!(cam.model_tilt(), own);
                assert!((own[axis] - model[axis]).abs() < 1e-15);
                assert!(relative_skew(&homography(&cam)).abs() < 1e-15);
            }
        }
    }
}

#[test]
fn about_both_axes_the_error_is_bounded() {
    let (mut skew, mut per_axis, mut round_trip) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut worst = (0.0, [0.0, 0.0]);
    for i in 0..=10 {
        let mp = 0.5 + 2.5 * f64::from(i) / 10.0;
        for main in [-15.0, -10.0, -5.0, 5.0, 10.0, 15.0] {
            for second in [-1.0, -0.5, 0.25, 1.0] {
                for physical in [[main * DEG, second * DEG], [second * DEG, main * DEG]] {
                    let model = model_tilt_from_physical(physical, mp).unwrap();
                    let back = physical_tilt_from_model(model, mp).unwrap();
                    round_trip = round_trip
                        .max((back[0] - physical[0]).abs())
                        .max((back[1] - physical[1]).abs());
                    // The rule `tan τ = m_p tan τ′` applied per axis.
                    let rule = model.map(|t| libm::atan(mp * libm::tan(t)));
                    per_axis = per_axis
                        .max((rule[0] - physical[0]).abs())
                        .max((rule[1] - physical[1]).abs());
                    let s = relative_skew(&homography(&camera(mp, physical))).abs();
                    if s > skew {
                        skew = s;
                        worst = (mp, physical.map(|t| t / DEG));
                    }
                }
            }
        }
    }
    println!(
        "round trip ≤ {round_trip:.1e} rad; skew ≤ {skew:.2e} of f (at m_p {:.2}, tilt {:?}°), \
         {:.2} px at 540 px; per-axis rule ≤ {:.3}°",
        worst.0,
        worst.1,
        skew * 540.0,
        per_axis / DEG
    );
    assert!(round_trip < 1e-15);
    assert!(skew <= 1.35e-2, "skew {skew}");
    assert!(per_axis <= 0.09 * DEG, "per-axis rule {}°", per_axis / DEG);
    // m_p = 2.3, the bound the docs quote beside the worst case.
    let mut skew_23 = 0.0_f64;
    for main in [-15.0, 15.0] {
        for second in [-1.0, 1.0] {
            for physical in [[main * DEG, second * DEG], [second * DEG, main * DEG]] {
                skew_23 = skew_23.max(relative_skew(&homography(&camera(2.3, physical))).abs());
            }
        }
    }
    println!("at m_p 2.3: skew ≤ {skew_23:.2e} of f");
}

#[test]
fn bad_inputs_are_refused() {
    assert!(physical_tilt_from_model([0.1, 0.0], 0.0).is_err());
    assert!(physical_tilt_from_model([0.1, 0.0], f64::INFINITY).is_err());
    assert!(model_tilt_from_physical([f64::NAN, 0.0], 1.0).is_err());
    assert!(model_tilt_from_physical([0.0, std::f64::consts::FRAC_PI_2], 1.0).is_err());
    // CameraOptics takes no tilt beyond 45° about an axis.
    let lens = Lens::new(0.016, 4.0);
    assert!(CameraOptics::new(lens, 3.45e-6, 0.3, [0.0, 0.8], [0.0, 0.0]).is_err());
    assert!(CameraOptics::new(lens, 3.45e-6, 0.3, [0.78, 0.0], [0.0, 0.0]).is_ok());
    assert!(CameraOptics::new(lens, 3.45e-6, 0.3, [0.0, 0.0], [f64::NAN, 0.0]).is_err());
}
