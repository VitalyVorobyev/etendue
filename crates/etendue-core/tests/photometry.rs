//! The camera equation (P24c, `etendue_core::photometry`) against independent forms: the paraxial
//! camera equation on the axis, the P22b stripe chain's object-space count for a patch on the
//! axis, the cos⁴ law untilted, and, for a tilted sensor, the object-space étendue of a pixel
//! from calibration-rs's back-projection (its Jacobian by finite differences).
//!
//! ```bash
//! cargo test -p etendue-core --test photometry -- --nocapture
//! ```

use std::f64::consts::PI;

use etendue_core::calibration::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};
use etendue_core::optics::camera::{Lens, PhysicalCamera};
use etendue_core::photometry::{
    electrons_per_radiance_s, irradiance_per_radiance, relative_illumination,
};
use etendue_core::radiometry::{SensorNoise, lambertian_radiance, pupil_solid_angle_sr, signal};
use nalgebra::{Point2, Point3, Vector3};

const PITCH: f64 = 5.86e-6;
const RES: [f64; 2] = [1936.0, 1216.0];

fn camera(g: f64, e: f64, tilt: [f64; 2]) -> PhysicalCamera {
    let as_built = CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 1.0,
            fy: 1.0,
            cx: 968.0,
            cy: 608.0,
        },
    );
    let lens = Lens::new(0.025, 4.0)
        .with_principal_gap_m(g)
        .with_entrance_pupil_m(e);
    PhysicalCamera::new(lens, PITCH, 0.35, tilt, &as_built).unwrap()
}

/// A thin lens; a thick one with its entrance pupil 8 mm in front of H (`m_p ≈ 1.47`).
fn thin() -> PhysicalCamera {
    camera(0.0, 0.0, [0.0, 0.0])
}
fn thick(tilt: [f64; 2]) -> PhysicalCamera {
    camera(0.004, 0.008, tilt)
}

/// The image's corners, edge midpoints, centre and a few pixels between.
fn pixels() -> Vec<Point2<f64>> {
    let mut out = Vec::new();
    for fx in [0.0, 0.1, 0.37, 0.5, 0.81, 1.0] {
        for fy in [0.0, 0.23, 0.5, 0.9, 1.0] {
            out.push(Point2::new(
                fx * (RES[0] - 1.0) - 0.0,
                fy * (RES[1] - 1.0) - 0.0,
            ));
        }
    }
    out
}

fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / b.abs()
}

/// The object-side chief ray of `pixel` as normalised coordinates `(x, y)` in P.
fn normalised(cam: &PhysicalCamera, pixel: &Point2<f64>) -> [f64; 2] {
    let (_, d) = cam.backproject(pixel);
    [d.x / d.z, d.y / d.z]
}

/// The object-space étendue of `pixel` per unit pupil area: `cos θ · Ω_pix`, with the pixel's
/// solid angle `cos³ θ · |∂(x, y)/∂(u, v)|` from the back-projection's Jacobian (central
/// differences).
fn object_etendue(cam: &PhysicalCamera, pixel: &Point2<f64>) -> f64 {
    let h = 0.25;
    let at = |du: f64, dv: f64| normalised(cam, &Point2::new(pixel.x + du, pixel.y + dv));
    let (xp, xm, yp, ym) = (at(h, 0.0), at(-h, 0.0), at(0.0, h), at(0.0, -h));
    let j = [
        [(xp[0] - xm[0]) / (2.0 * h), (yp[0] - ym[0]) / (2.0 * h)],
        [(xp[1] - xm[1]) / (2.0 * h), (yp[1] - ym[1]) / (2.0 * h)],
    ];
    let det = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs();
    let [x, y] = normalised(cam, pixel);
    let cos = 1.0 / (1.0 + x * x + y * y).sqrt();
    cos.powi(4) * det
}

#[test]
fn sensor_points_lie_on_the_image_side_chief_rays() {
    for cam in [
        thin(),
        thick([0.08, 0.0]),
        camera(0.003, 0.0, [0.05, -0.01]),
    ] {
        let pts = cam.optics().cardinal_points();
        let exit = Point3::new(0.0, 0.0, pts.exit_pupil);
        let mp = cam.optics().pupil_magnification();
        for object in [
            Point3::new(0.0, 0.0, 0.4),
            Point3::new(0.03, -0.02, 0.35),
            Point3::new(-0.05, 0.04, 0.5),
        ] {
            let pixel = cam.project(&object).unwrap();
            let p = cam.optics().sensor_point(&pixel);
            let q = object - Point3::new(0.0, 0.0, pts.entrance_pupil);
            let along = -Vector3::new(q.x / (q.z * mp), q.y / (q.z * mp), 1.0);
            let miss = (p - exit).cross(&along.normalize()).norm();
            assert!(miss < 1e-14, "{miss}");
            assert!(cam.optics().sensor_plane().normal.dot(&p.coords).abs() < 1e-15);
        }
    }
}

#[test]
fn on_the_axis_it_is_the_paraxial_camera_equation() {
    for cam in [thin(), thick([0.0, 0.0])] {
        let [cx, cy] = cam.optics().principal_point();
        let n_w = cam.optics().working_f_number();
        let got = irradiance_per_radiance(&cam, &Point2::new(cx, cy));
        let want = PI / (4.0 * n_w * n_w);
        println!("N_w = {n_w:.6}: E/L = {got:.9e} sr, π/(4N_w²) = {want:.9e}");
        assert!(rel(got, want) < 1e-12);
    }
    // A thin lens: N_w = N (1 + m).
    let cam = thin();
    let n_w = 4.0 * (1.0 + cam.optics().magnification());
    assert!(rel(cam.optics().working_f_number(), n_w) < 1e-15);
}

/// The same electrons as the P22b chain for a Lambertian patch on the axis, at any distance.
#[test]
fn on_the_axis_it_counts_what_the_stripe_chain_counts() {
    let sensor = SensorNoise {
        qe: 0.7,
        full_well_e: 32_000.0,
        read_noise_e: 6.0,
        dark_current_e_per_s: 5.0,
    };
    let (wavelength, t) = (532e-9, 2e-3);
    for cam in [thin(), thick([0.0, 0.0])] {
        let rate = electrons_per_radiance_s(&cam, &sensor, wavelength, 1.0);
        let pupil = cam.optics().cardinal_points().entrance_pupil;
        for z in [0.2, 0.35, 1.0, 3.0] {
            // P22b: radiance × the pixel's footprint × the entrance pupil's solid angle.
            let radiance = lambertian_radiance(0.8, 120.0);
            let footprint = cam.object_pixel_m(z);
            let omega =
                pupil_solid_angle_sr(cam.optics().entrance_pupil_diameter_m(), z - pupil, 1.0);
            let p22b = signal(
                radiance * footprint * footprint * omega,
                wavelength,
                t,
                &sensor,
            );
            let mine = radiance * rate * t;
            println!(
                "z = {z} m: P22b {:.9} e⁻, camera equation {mine:.9} e⁻",
                p22b.signal_e
            );
            assert!(rel(mine, p22b.signal_e) < 1e-12);
        }
        // Transmission scales it.
        let half = electrons_per_radiance_s(&cam, &sensor, wavelength, 0.5);
        assert!(rel(half, 0.5 * rate) < 1e-15);
    }
}

#[test]
fn untilted_it_falls_off_as_cos4_of_the_image_side_angle() {
    for cam in [thin(), thick([0.0, 0.0])] {
        let mp = cam.optics().pupil_magnification();
        let mut worst: f64 = 0.0;
        for pixel in pixels() {
            let [x, y] = normalised(&cam, &pixel);
            let tan2 = (x * x + y * y) / (mp * mp);
            let want = (1.0 / (1.0 + tan2)).powi(2);
            let got = relative_illumination(&cam, &pixel);
            assert!(got <= 1.0 + 1e-15);
            worst = worst.max(rel(got, want));
        }
        println!("m_p = {mp:.4}: worst |RI − cos⁴θ′| / cos⁴θ′ = {worst:.2e}");
        assert!(worst < 1e-12);
    }
}

/// With `m_p = 1` the chief rays keep their angles through the lens, so the image-side camera
/// equation equals the object-side étendue of each pixel, which calibration-rs's back-projection
/// gives independently, tilt and all.
#[test]
fn tilted_it_is_the_pixels_object_space_etendue() {
    // The tilt of examples/laser_scheimpflug_ur5e's cameras, behind a thick lens with m_p = 1.
    let cam = camera(0.003, 0.0, [0.05, -0.01]);
    assert_eq!(cam.optics().pupil_magnification(), 1.0);
    let [cx, cy] = cam.optics().principal_point();
    let axis = object_etendue(&cam, &Point2::new(cx, cy));
    let (mut worst, mut max_ri): (f64, f64) = (0.0, 0.0);
    for pixel in pixels() {
        let got = relative_illumination(&cam, &pixel);
        worst = worst.max(rel(got, object_etendue(&cam, &pixel) / axis));
        max_ri = max_ri.max(got);
    }
    println!("tilted, m_p = 1: worst relative difference {worst:.2e}, max RI {max_ri:.6}");
    assert!(worst < 1e-7);
    // On the axis, any tilt and pupil magnification: the image side's `cos τ` is the object
    // side's footprint.
    for cam in [thick([0.08, 0.0]), thick([0.0, -0.06]), cam] {
        let pitch = cam.optics().pixel_pitch_m();
        let image = irradiance_per_radiance(&cam, &Point2::new(cx, cy)) * pitch * pitch;
        let d = cam.optics().entrance_pupil_diameter_m();
        let object = PI * d * d / 4.0 * object_etendue(&cam, &Point2::new(cx, cy));
        let cos_tau = cam.optics().sensor_plane().normal.z;
        println!(
            "tilt {:?}: on-axis image/object {:.3e}, cos τ {cos_tau:.6}",
            cam.optics().physical_tilt(),
            rel(image, object)
        );
        assert!(rel(image, object) < 1e-8);
    }
}
