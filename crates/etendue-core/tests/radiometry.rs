//! Gate G22b (P22b): a head's stripe radiometry against hand calculations, its scaling with power,
//! exposure and f-number, and the settings its summary recommends.
//!
//! ```bash
//! cargo test -p etendue-core --test radiometry -- --nocapture
//! ```
//!
//! The hand calculations use only closed forms: the derived pinhole's `fx`, `fy` and the entrance
//! pupil's position for the geometry, and the blur the camera model gives (its CoC and Airy disc,
//! gated by G9.4 and G10.1), so they check the radiometric chain, not the projection.

use etendue_core::calibration::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};
use etendue_core::head::{Beam, Exposure, Head, Window, summarise_stripes};
use etendue_core::optics::camera::{Focusing, Lens, PhysicalCamera};
use etendue_core::radiometry::{LIGHT_SPEED_M_S, PLANCK_J_S, SensorNoise};
use nalgebra::{Isometry3, Matrix3, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use std::f64::consts::PI;

const PITCH: f64 = 5.86e-6;
const GATE: f64 = 1e-9;

fn as_built() -> CameraParams {
    CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 1.0,
            fy: 1.0,
            cx: 968.0,
            cy: 608.0,
        },
    )
}

/// A 25 mm camera at `f_number` focused at 0.35 m (pupil `e` off H, gap `g`), and a laser at
/// `origin` aimed at `aim`, its line along camera x.
struct Case {
    g: f64,
    e: f64,
    f_number: f64,
    origin: Point3<f64>,
    aim: Point3<f64>,
    beam: Beam,
}

impl Case {
    fn camera(&self) -> PhysicalCamera {
        let lens = Lens {
            focal_length_m: 0.025,
            f_number: self.f_number,
            principal_gap_m: self.g,
            entrance_pupil_m: self.e,
            focusing: Focusing::Unit,
        };
        PhysicalCamera::new(lens, PITCH, 0.35, [0.0, 0.0], &as_built()).unwrap()
    }

    fn central(&self) -> Vector3<f64> {
        (self.aim - self.origin).normalize()
    }

    fn head(&self) -> Head {
        let central = self.central();
        let line = Vector3::x();
        let normal = line.cross(&central);
        let rotation =
            Rotation3::from_matrix_unchecked(Matrix3::from_columns(&[normal, line, central]));
        let pose = Isometry3::from_parts(
            Translation3::from(self.origin.coords),
            UnitQuaternion::from_rotation_matrix(&rotation),
        );
        Head::new(self.camera(), [1936, 1216], self.beam, &pose)
    }
}

fn beam(wavelength: f64, waist: f64, waist_distance: f64) -> Beam {
    Beam {
        half_angle: 0.26,
        length: 1.0,
        wavelength,
        waist: Some(waist),
        waist_distance,
    }
}

/// The hand calculation at `(a, b)`: the chain of `head::radiometry`'s docs, from closed forms.
/// Returns `[irradiance, pixel power, signal, noise, snr]`.
fn by_hand(case: &Case, a: f64, b: f64, x: &Exposure) -> [f64; 5] {
    let cam = case.camera();
    let k = cam.pinhole().intrinsics;
    let central = case.central();
    let normal = Vector3::x().cross(&central);
    let p = case.origin + a * Vector3::x() + b * central;
    let pupil = Point3::new(0.0, 0.0, cam.cardinal_points().entrance_pupil);
    let z = p.z - pupil.z; // depth in the projection frame (untilted: P is M shifted to E)
    let r_pupil = (p - pupil).norm();
    // The line laser.
    let density = x.power_w / (2.0 * b * case.beam.half_angle.tan());
    let w0 = case.beam.waist.unwrap();
    let z_r = PI * w0 * w0 / case.beam.wavelength;
    let w = w0
        * (1.0 + ((p - case.origin).norm() - case.beam.waist_distance).powi(2) / (z_r * z_r))
            .sqrt();
    let irradiance = density * (2.0 / PI).sqrt() / w;
    // The camera: u = fx·X/Z + cx, v = fy·Y/Z + cy.
    let lateral = z / k.fx; // along x, at fixed depth
    let dv_dn = k.fy * (normal.y * z - (p.y - pupil.y) * normal.z) / (z * z);
    let beam_px = 2.0 * w * dv_dn.abs();
    let blur_px = cam
        .coc_px(&p)
        .unwrap()
        .hypot(cam.airy_diameter_m(case.beam.wavelength) / PITCH);
    let omega_px = 0.5 * beam_px.hypot(blur_px);
    let fraction = libm::erf(1.0 / (2f64.sqrt() * omega_px));
    let cos_axis = z / r_pupil;
    let cos_surface = (-central).dot(&(pupil - p)) / r_pupil;
    let d = 0.025 / case.f_number;
    let solid = PI * d * d / 4.0 * cos_axis / (r_pupil * r_pupil);
    let power = x.reflectance / PI * density * cos_surface * solid * lateral * fraction;
    let s = &x.sensor;
    let electrons =
        s.qe * power * x.exposure_s * case.beam.wavelength / (PLANCK_J_S * LIGHT_SPEED_M_S);
    let noise = (electrons + s.dark_current_e_per_s * x.exposure_s + s.read_noise_e.powi(2)).sqrt();
    [irradiance, power, electrons, noise, electrons / noise]
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

fn imx174(qe: f64) -> SensorNoise {
    SensorNoise {
        qe,
        full_well_e: 32_000.0,
        read_noise_e: 6.0,
        dark_current_e_per_s: 0.0,
    }
}

/// Case 1: a thin lens, a 30 mW red laser parallel to the camera axis 30 mm off it, 20 µs, a point
/// 10 mm along the line at 0.35 m. Case 2: a thick lens (gap 4 mm, pupil 3 mm off H), the laser
/// 100 mm off axis aimed at the axis 0.35 m out, the point on the axis, 1 mW for 1 ms with dark current.
/// Case 3: case 1's geometry, a 200 mW green laser on a white surface: it saturates.
fn cases() -> Vec<(&'static str, Case, [f64; 2], Exposure)> {
    let parallel = |g: f64, e: f64, beam: Beam| Case {
        g,
        e,
        f_number: 4.0,
        origin: Point3::new(0.0, -0.03, 0.0),
        aim: Point3::new(0.0, -0.03, 1.0),
        beam,
    };
    let aimed = Case {
        g: 0.004,
        e: 0.003,
        f_number: 5.6,
        origin: Point3::new(0.0, -0.1, 0.05),
        aim: Point3::new(0.0, 0.0, 0.35),
        beam: beam(660e-9, 5e-5, 0.3),
    };
    let on_axis = (aimed.aim - aimed.origin).norm();
    vec![
        (
            "thin lens, parallel laser",
            parallel(0.0, 0.0, beam(660e-9, 5e-5, 0.35)),
            [0.01, 0.35],
            Exposure {
                power_w: 0.03,
                exposure_s: 2e-5,
                reflectance: 0.5,
                sensor: imx174(0.6),
            },
        ),
        (
            "thick lens, aimed laser, dark current",
            aimed,
            [0.0, on_axis],
            Exposure {
                power_w: 0.001,
                exposure_s: 1e-3,
                reflectance: 0.3,
                sensor: SensorNoise {
                    dark_current_e_per_s: 120.0,
                    ..imx174(0.55)
                },
            },
        ),
        (
            "saturating green line",
            parallel(0.002, -0.004, beam(532e-9, 3e-5, 0.3)),
            [-0.02, 0.32],
            Exposure {
                power_w: 0.2,
                exposure_s: 5e-3,
                reflectance: 0.9,
                sensor: SensorNoise {
                    full_well_e: 10_000.0,
                    ..imx174(0.7)
                },
            },
        ),
    ]
}

#[test]
fn g22b_hand_calculations() {
    println!("G22b hand calculations (gate: rel. err ≤ {GATE:e})");
    let mut worst: f64 = 0.0;
    for (name, case, [a, b], x) in cases() {
        let got = case.head().stripe(a, b, &x).unwrap();
        let want = by_hand(&case, a, b, &x);
        let have = [
            got.irradiance_w_m2,
            got.pixel_power_w,
            got.signal.signal_e,
            got.signal.noise_e,
            got.signal.snr,
        ];
        let err = have
            .iter()
            .zip(&want)
            .map(|(h, w)| rel(*h, *w))
            .fold(0.0, f64::max);
        worst = worst.max(err);
        println!(
            "  {name}: E₀ {:.4e} W/m², Φ {:.4e} W, S {:.1} e⁻, σ {:.2} e⁻, SNR {:.2}, saturated {}; rel. err {err:.2e}",
            have[0], have[1], have[2], have[3], have[4], got.signal.saturated
        );
        let full = got.signal.signal_e + got.signal.dark_e >= x.sensor.full_well_e;
        assert_eq!(got.signal.saturated, full, "{name}");
        assert!(got.visible, "{name}: the point is in view");
    }
    let saturating = &cases()[2];
    assert!(
        saturating
            .1
            .head()
            .stripe(saturating.2[0], saturating.2[1], &saturating.3)
            .unwrap()
            .signal
            .saturated
    );
    println!("  worst rel. err {worst:.2e}");
    assert!(worst <= GATE, "{worst:e}");
}

#[test]
fn g22b_scaling() {
    let (_, case, [a, b], x) = cases().swap_remove(0);
    let head = case.head();
    let base = head.stripe(a, b, &x).unwrap();
    let with = |f: &dyn Fn(&mut Exposure)| {
        let mut y = x;
        f(&mut y);
        head.stripe(a, b, &y).unwrap()
    };
    let power = with(&|y| y.power_w *= 3.0);
    let time = with(&|y| y.exposure_s *= 3.0);
    let reflectance = with(&|y| y.reflectance *= 0.5);
    let qe = with(&|y| y.sensor.qe *= 0.5);
    let checks = [
        ("∝ power", power.signal.signal_e / base.signal.signal_e, 3.0),
        (
            "∝ exposure",
            time.signal.signal_e / base.signal.signal_e,
            3.0,
        ),
        (
            "∝ reflectance",
            reflectance.signal.signal_e / base.signal.signal_e,
            0.5,
        ),
        ("∝ QE", qe.signal.signal_e / base.signal.signal_e, 0.5),
    ];
    // ∝ 1/N²: the light through the pupil, before the pixel's share (blur changes with N).
    let slow = Case {
        f_number: 8.0,
        ..case
    };
    let stopped = slow.head().stripe(a, b, &x).unwrap();
    let through = |s: &etendue_core::head::Stripe| s.pixel_power_w / s.pixel_fraction;
    let n2 = through(&base) / through(&stopped);
    println!("G22b scaling (gate: rel. err ≤ 1e-12)");
    let mut worst: f64 = 0.0;
    for (name, got, want) in checks.into_iter().chain([("∝ 1/N² (f/4 → f/8)", n2, 4.0)]) {
        let err = rel(got, want);
        println!("  {name}: {got:.15} (want {want}), rel. err {err:.1e}");
        worst = worst.max(err);
    }
    assert!(worst <= 1e-12, "{worst:e}");
    // SNR rises with power, and saturation comes once.
    let mut last = 0.0;
    for k in 1..=40 {
        let s = with(&|y| y.power_w = 0.005 * f64::from(k)).signal;
        assert!(s.snr > last);
        last = s.snr;
    }
}

#[test]
fn g22b_recommendations_reach_their_targets() {
    let (_, case, _, x) = cases().swap_remove(1);
    let head = case.head();
    let window = Window {
        near: 0.28,
        far: 0.4,
        width: 0.04,
    };
    let grid = [17, 13];
    let at = |y: &Exposure| {
        let stripes = head.stripe_map(&window, grid, y).unwrap();
        summarise_stripes(&stripes, y, 25.0)
    };
    let now = at(&x);
    let t = now.exposure_for_target_s.unwrap();
    let p = now.power_for_target_w.unwrap();
    let t_sat = now.saturating_exposure_s.unwrap();
    let p_sat = now.saturating_power_w.unwrap();
    let by_time = at(&Exposure { exposure_s: t, ..x });
    let by_power = at(&Exposure { power_w: p, ..x });
    let full_time = at(&Exposure {
        exposure_s: t_sat,
        ..x
    });
    let full_power = at(&Exposure {
        power_w: p_sat,
        ..x
    });
    let dark = |t: f64| x.sensor.dark_current_e_per_s * t;
    let errs = [
        (
            "SNR at the recommended exposure",
            rel(by_time.min_snr.unwrap(), 25.0),
        ),
        (
            "SNR at the recommended power",
            rel(by_power.min_snr.unwrap(), 25.0),
        ),
        (
            "well at the saturating exposure",
            rel(
                full_time.max_signal_e.unwrap() + dark(t_sat),
                x.sensor.full_well_e,
            ),
        ),
        (
            "well at the saturating power",
            rel(
                full_power.max_signal_e.unwrap() + dark(x.exposure_s),
                x.sensor.full_well_e,
            ),
        ),
    ];
    println!(
        "G22b recommendations: min SNR {:.2} now; {:.3} ms or {:.1} mW for SNR 25; saturates at {:.2} ms or {:.0} mW",
        now.min_snr.unwrap(),
        t * 1e3,
        p * 1e3,
        t_sat * 1e3,
        p_sat * 1e3
    );
    for (name, err) in errs {
        println!("  {name}: rel. err {err:.1e}");
        assert!(err <= GATE, "{name}: {err:e}");
    }
}

#[test]
fn an_unknown_waist_or_a_bad_exposure() {
    let (_, mut case, [a, b], x) = cases().swap_remove(0);
    case.beam.waist = None;
    let s = case.head().stripe(a, b, &x).unwrap();
    assert!(s.signal.signal_e.is_nan() && s.irradiance_w_m2.is_nan());
    let stripes = case
        .head()
        .stripe_map(
            &Window {
                near: 0.3,
                far: 0.4,
                width: 0.02,
            },
            [4, 4],
            &x,
        )
        .unwrap();
    let summary = summarise_stripes(&stripes, &x, 20.0);
    assert!(summary.min_signal_e.is_none() && summary.exposure_for_target_s.is_none());
    let bad = Exposure {
        reflectance: 1.5,
        ..x
    };
    assert!(case.head().stripe(a, b, &bad).is_err());
}
