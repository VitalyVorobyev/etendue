//! A camera given by its image distance, and the map from directions to pixels.
//!
//! ```bash
//! cargo test -p etendue-optics --test image_distance
//! ```

use etendue_optics::{CameraOptics, Lens};
use nalgebra::{Point3, Vector3};

const PITCH: f64 = 3.45e-6;
const CENTRE: [f64; 2] = [720.0, 540.0];

fn close(a: f64, b: f64, relative: f64) -> bool {
    (a - b).abs() <= relative * b.abs()
}

/// Lenses that differ in focal length, principal gap (of both signs) and pupil magnification.
fn lenses() -> [Lens; 3] {
    [(0.008, 0.0, 1.0), (0.025, 0.006, 2.3), (0.05, -0.01, 0.5)].map(|(f, g, mp)| {
        Lens::new(f, 4.0)
            .with_principal_gap_m(g)
            .with_pupil_magnification(mp)
    })
}

#[test]
fn the_focus_follows_from_the_lens_equation() {
    // f = 10 mm, g = 2 mm. v0 = 12.5 mm: 1/d = 1/10 − 1/12.5 = 1/50. v0 = 30 mm: d = 15 mm.
    let lens = Lens::new(0.01, 4.0).with_principal_gap_m(0.002);
    for (v0, d, focus, magnification) in [
        (0.0125, 0.05, 0.0645, 0.25),
        (0.02, 0.02, 0.042, 1.0),
        (0.03, 0.015, 0.047, 2.0),
    ] {
        let cam = CameraOptics::from_image_distance(lens, PITCH, v0, [0.0; 2], CENTRE).unwrap();
        assert_eq!(cam.image_distance_m(), v0);
        assert!(close(cam.object_distance_m(), d, 1e-14));
        assert!(close(cam.focus_distance_m(), focus, 1e-14));
        assert!(close(cam.magnification(), magnification, 1e-14));
        // The point in focus images onto the datum, the sensor's pivot.
        let image = cam
            .image_of(&Point3::new(0.0, 0.0, cam.focus_distance_m()))
            .unwrap();
        assert!(image.z.abs() < 1e-16, "image {} m off the sensor", image.z);
    }
}

#[test]
fn below_unit_magnification_it_is_the_camera_of_the_focus_distance() {
    let tilt = [0.1, -0.03];
    for lens in lenses() {
        for focus in [5.0 * lens.focal_length_m, 0.3, 2.0] {
            let by_focus = CameraOptics::new(lens, PITCH, focus, tilt, CENTRE).unwrap();
            let v0 = by_focus.image_distance_m();
            let cam = CameraOptics::from_image_distance(lens, PITCH, v0, tilt, CENTRE).unwrap();
            // `new` finds v0 as a small difference of numbers near d, and dd/dv0 = −(d / v0)².
            let bound = 1e-15 * (by_focus.object_distance_m() / v0).powi(2);
            assert!(close(cam.focus_distance_m(), focus, bound));
            assert_eq!(cam.cardinal_points(), by_focus.cardinal_points());
            assert_eq!(cam.sensor_plane(), by_focus.sensor_plane());
            assert_eq!(cam.physical_tilt(), tilt);
            assert_eq!(cam.principal_point(), CENTRE);
            assert_eq!(cam.pixel_homography(), by_focus.pixel_homography());
        }
    }
}

#[test]
fn moving_the_sensor_changes_the_scale_by_the_pupil_magnification() {
    // The sensor moves back by δ behind a fixed lens. The chief rays leave E′ with slopes divided
    // by m_p, so fx grows by δ / (m_p · pitch), and the focus moves by −δ (d / v0)² to first order.
    let step = 1e-6;
    for lens in lenses() {
        let v0 = 1.1 * lens.focal_length_m;
        let at =
            |v0: f64| CameraOptics::from_image_distance(lens, PITCH, v0, [0.0; 2], CENTRE).unwrap();
        let (cam, near, far) = (at(v0), at(v0 - step), at(v0 + step));
        let fx = |c: &CameraOptics| c.pixel_homography()[(0, 0)];
        let expected = step / (lens.pupil_magnification() * PITCH);
        assert!(close(fx(&far) - fx(&cam), expected, 1e-9));
        let slope = (far.object_distance_m() - near.object_distance_m()) / (2.0 * step);
        // The third-order term of d(v0) is (step / (v0 − f))² of the slope: under 2e-6 here.
        assert!(close(slope, -(cam.object_distance_m() / v0).powi(2), 3e-6));
    }
}

#[test]
fn the_homography_is_the_paraxial_image_of_the_chief_ray() {
    // The exit pupil is found by imaging the entrance pupil, and the ray leaves it for the point's
    // own image: neither the pupil magnification nor the exit pupil's closed form enters.
    for lens in lenses() {
        for tilt in [[0.0, 0.0], [0.2, 0.0], [0.1, -0.15]] {
            for v0 in [1.05, 1.5, 3.0].map(|k| k * lens.focal_length_m) {
                let cam = CameraOptics::from_image_distance(lens, PITCH, v0, tilt, CENTRE).unwrap();
                let entrance = Point3::new(0.0, 0.0, cam.cardinal_points().entrance_pupil);
                let exit = cam.image_of(&entrance).unwrap();
                for at in [[0.02, -0.03, 0.4], [-0.1, 0.04, 0.7], [0.0, 0.0, 0.5]] {
                    let in_p = Vector3::from(at);
                    let image = cam.image_of(&(entrance + in_p)).unwrap();
                    let normal = cam.sensor_plane().normal;
                    let ray = image - exit;
                    let hit = exit - ray * (normal.dot(&exit.coords) / normal.dot(&ray));
                    let traced = cam.sensor_pixel(&hit);
                    let p = cam.pixel_homography() * (in_p / in_p.z);
                    let error = (p.xy() / p.z - traced.coords).norm();
                    // Rounding: 1e-16 of a focal length of 1e4 px, times the trace's conditioning.
                    assert!(error < 1e-10, "{error} px for {lens:?} {tilt:?} {v0}");
                }
            }
        }
    }
}

#[test]
fn an_untilted_camera_is_a_plain_pinhole() {
    for lens in lenses() {
        let v0 = 1.2 * lens.focal_length_m;
        let cam = CameraOptics::from_image_distance(lens, PITCH, v0, [0.0; 2], CENTRE).unwrap();
        let h = cam.pixel_homography();
        let fx = cam.magnification() * (cam.object_distance_m() - lens.entrance_pupil_m) / PITCH;
        assert!(close(h[(0, 0)], fx, 1e-13) && close(h[(1, 1)], fx, 1e-13));
        assert_eq!([h[(0, 2)], h[(1, 2)]], CENTRE);
        assert_eq!(
            [h[(0, 1)], h[(1, 0)], h[(2, 0)], h[(2, 1)], h[(2, 2)]],
            [0.0, 0.0, 0.0, 0.0, 1.0]
        );
    }
}

#[test]
fn a_moved_principal_point_leaves_the_rest() {
    // At magnification 2, where rebuilding from the focus distance would give magnification 1/2.
    let lens = Lens::new(0.025, 4.0);
    let cam = CameraOptics::from_image_distance(lens, PITCH, 0.075, [0.1, 0.0], CENTRE).unwrap();
    let moved = cam.clone().with_principal_point([10.0, 20.0]).unwrap();
    assert_eq!(moved.principal_point(), [10.0, 20.0]);
    assert_eq!(moved.magnification(), cam.magnification());
    assert_eq!(moved.cardinal_points(), cam.cardinal_points());
    assert_eq!(moved.sensor_plane(), cam.sensor_plane());
    assert!(cam.with_principal_point([0.0, f64::NAN]).is_err());
}

#[test]
fn what_has_no_focus_is_refused() {
    let lens = Lens::new(0.01, 4.0);
    let at = |lens, v0| CameraOptics::from_image_distance(lens, PITCH, v0, [0.0; 2], CENTRE);
    assert!(at(lens, 0.010_001).is_ok());
    for v0 in [0.01, 0.009, 0.0, -0.02, f64::NAN, f64::INFINITY, 1e308] {
        assert!(at(lens, v0).is_err(), "{v0}");
    }
    assert!(at(Lens::new(1e160, 4.0), 2e160).is_err(), "d overflows");
    assert!(at(Lens::new(1e-170, 4.0), 2e-170).is_err(), "d vanishes");
    // The checks shared with `new`.
    assert!(at(Lens::new(-0.01, 4.0), 0.02).is_err());
    assert!(at(Lens::new(0.01, 0.0), 0.02).is_err());
    assert!(at(lens.with_entrance_pupil_m(0.01), 0.02).is_err());
    let tilted = |tilt| CameraOptics::from_image_distance(lens, PITCH, 0.02, tilt, CENTRE);
    assert!(tilted([0.8, 0.0]).is_err());
    assert!(tilted([0.0, f64::NAN]).is_err());
    assert!(CameraOptics::from_image_distance(lens, 0.0, 0.02, [0.0; 2], CENTRE).is_err());
    let off = [f64::NAN, 0.0];
    assert!(CameraOptics::from_image_distance(lens, PITCH, 0.02, [0.0; 2], off).is_err());
}
