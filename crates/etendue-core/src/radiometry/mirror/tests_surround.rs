//! The surroundings' term: a surround that is a uniform radiance `L` over the sphere is the
//! ambient light of the same radiance (irradiance `πL`, mirrored radiance `R(θ)·L`), and none is
//! the criterion without it, bit for bit.

use super::tests::{COVER, pattern, pinhole, ring, up};
use super::*;

/// A uniform radiance over the sphere.
struct Uniform(f64);

impl Surround for Uniform {
    fn irradiance(&self, _: &Point3<f64>, _: &Vector3<f64>) -> f64 {
        core::f64::consts::PI * self.0
    }
    fn radiance(&self, _: &Point3<f64>, _: &Vector3<f64>) -> f64 {
        self.0
    }
}

fn run_in(e: &Emitter, print: &Print, options: &Options, surround: Option<&dyn Surround>) -> Glare {
    let model = pinhole();
    let view = View {
        model: &model,
        resolution: [640, 480],
        world_se3_camera: up([0.0; 3]),
    };
    evaluate_in(&view, &pattern(0.16, 0.1), print, e, options, surround)
}

#[test]
fn a_uniform_surround_is_the_ambient_light() {
    let options = Options {
        irradiance_stride: 1,
        ..Options::default()
    };
    for e in [ring(0.09, 0.35, [0.0; 2]), ring(0.3, 0.35, [0.0; 2])] {
        let ambient = run_in(
            &e,
            &COVER,
            &Options {
                ambient_radiance: 0.4,
                ..options
            },
            None,
        );
        let surround = run_in(&e, &COVER, &options, Some(&Uniform(0.4)));
        let (a, s) = (
            ambient.contrast_min.unwrap(),
            surround.contrast_min.unwrap(),
        );
        assert!((a / s - 1.0).abs() < 1e-12, "{a} vs {s}");
        let (a, s) = (
            ambient.contrast_median.unwrap(),
            surround.contrast_median.unwrap(),
        );
        assert!((a / s - 1.0).abs() < 1e-12, "{a} vs {s}");
        assert_eq!(ambient.tiers, surround.tiers);
        assert!((ambient.max_gradient - surround.max_gradient).abs() < 1e-12);
    }
}

#[test]
fn no_surround_is_the_old_result_bit_for_bit_and_a_bare_print_ignores_it() {
    let disc = ring(0.09, 0.35, [0.0; 2]);
    let options = Options::default();
    let model = pinhole();
    let view = View {
        model: &model,
        resolution: [640, 480],
        world_se3_camera: up([0.0; 3]),
    };
    let old = evaluate(&view, &pattern(0.16, 0.1), &COVER, &disc, &options);
    assert_eq!(old, run_in(&disc, &COVER, &options, None));
    let veiled = run_in(&disc, &COVER, &options, Some(&Uniform(0.4)));
    assert_ne!(veiled.contrast_min, old.contrast_min);
    let bare = Print {
        interface: Interface::None,
        ..COVER
    };
    assert_eq!(
        run_in(&disc, &bare, &options, None),
        run_in(&disc, &bare, &options, Some(&Uniform(0.4)))
    );
}
