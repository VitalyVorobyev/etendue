//! The ambient term: a uniform radiance adds `ρ·L_amb` to the print's white and black and
//! `R(θ)·L_amb` to the veil. Every number here is by hand.

use super::tests::{COVER, pattern, ring, run};
use super::*;

/// One cell at the principal point, the emitter's irradiance computed at it.
fn centre(ambient: f64) -> Options {
    Options {
        grid_cols: 1,
        irradiance_stride: 1,
        ambient_radiance: ambient,
        ..Options::default()
    }
}

/// A light that emits nothing, so only the ambient light is left.
fn dark_disc() -> Emitter {
    Emitter {
        radiance: 0.0,
        ..ring(0.0, 0.35, [0.0; 2])
    }
}

/// The print's radiance over `ρ·L_amb` seen straight on, `n = 1.5` (`PrintTransfer`'s docs:
/// `r̄ₑ = 0.0918`, `rᵢ = 0.596`): `(1 − r̄ₑ)(1 − R) / (n² (1 − rᵢ ρ))`.
fn transfer(rho: f64) -> f64 {
    (1.0 - 0.0918) * 0.96 / (2.25 * (1.0 - 0.596 * rho))
}

#[test]
fn ambient_only_at_normal_incidence() {
    // Normal view: R = ((n − 1)/(n + 1))² = 0.04 for n = 1.5. White 0.2, black 0.025, with the
    // cover's transfer: L_w = 0.2 · f(0.2) · A, L_b = 0.025 · f(0.025) · A, veil 0.04 · A.
    let a = 0.5;
    let g = run(
        [0.0; 3],
        &pattern(0.16, 0.0),
        &COVER,
        &dark_disc(),
        &centre(a),
    );
    let (lw, lb) = (0.2 * transfer(0.2) * a, 0.025 * transfer(0.025) * a);
    let expected = (lw + 0.04 * a) / (lb + 0.04 * a);
    let got = g.contrast_min.unwrap();
    assert!((got / expected - 1.0).abs() < 2e-3, "{got} vs {expected}");
    // The ambient light does not depend on its level in the ratio.
    let g2 = run(
        [0.0; 3],
        &pattern(0.16, 0.0),
        &COVER,
        &dark_disc(),
        &centre(7.0),
    );
    assert!((g2.contrast_min.unwrap() / got - 1.0).abs() < 1e-12);
    // The veil costs most of the contrast: well under half of the unveiled 8.9.
    assert!(got < 0.5 * g.contrast_unveiled, "{got}");
    // A uniform veil has no edge and the emitter is dark: tiers 1 and 2 hold.
    assert!(g.tiers.dark_field || g.max_gradient == 0.0, "{g:?}");
    assert_eq!(g.max_gradient, 0.0);
    assert!(g.tiers.edge_free);
}

#[test]
fn the_veil_of_the_bare_ratio() {
    // Without the transfer (a bare white 0.20, black 0.025 under a mirror of R = 0.0426, n = 1.52):
    // (0.20 + 0.0426) / (0.025 + 0.0426) = 3.59, the veil's whole effect on the ratio.
    let r = fresnel::reflectance(1.0, 1.52);
    assert!((r - 0.0426).abs() < 1e-4, "{r}");
    let c = (0.20 + r) / (0.025 + r);
    assert!((c - 3.59).abs() < 0.01, "{c}");
}

#[test]
fn ambient_is_seen_when_the_emitter_is_not() {
    // The light faces away: its mirror image is not above it, nothing of it is mirrored. The
    // ambient light still veils the cover.
    let away = Emitter {
        world_se3_light: Isometry3::from_parts(
            nalgebra::Translation3::new(0.0, 0.0, 0.0),
            nalgebra::UnitQuaternion::from_axis_angle(
                &nalgebra::Vector3::x_axis(),
                core::f64::consts::PI,
            ),
        ),
        ..ring(0.0, 0.35, [0.0; 2])
    };
    let with = run([0.0; 3], &pattern(0.16, 0.0), &COVER, &away, &centre(0.5));
    let without = run([0.0; 3], &pattern(0.16, 0.0), &COVER, &away, &centre(0.0));
    assert!(!with.reflects && with.tiers.dark_field);
    assert_eq!(without.contrast_min, Some(without.contrast_unveiled));
    let got = with.contrast_min.unwrap();
    let expected = (0.2 * transfer(0.2) + 0.04) / (0.025 * transfer(0.025) + 0.04);
    assert!((got / expected - 1.0).abs() < 2e-3, "{got} vs {expected}");
}

#[test]
fn ambient_adds_to_the_emitters_veil_and_a_bare_print_ignores_it() {
    let disc = ring(0.0, 0.35, [0.0; 2]);
    let lit = run([0.0; 3], &pattern(0.16, 0.0), &COVER, &disc, &centre(0.0));
    let both = run([0.0; 3], &pattern(0.16, 0.0), &COVER, &disc, &centre(1.0));
    // By hand, as the emitter-only closed form of `the_contrast_at_the_centre_in_closed_form`
    // plus the ambient light's terms: white and black gain ρ·f·A, the veil 0.04·A.
    let e = super::super::annulus::disc_irradiance(3.0, 0.35, 0.16 - 0.0016, 0.0);
    let (a, pi) = (1.0, core::f64::consts::PI);
    let (fw, fb) = (transfer(0.2), transfer(0.025));
    let lw = 0.2 * fw * (e / pi + a) + 0.04 * 3.0 + 0.04 * a;
    let lb = 0.025 * fb * (e / pi + a) + 0.04 * 3.0 + 0.04 * a;
    let got = both.contrast_min.unwrap();
    assert!((got / (lw / lb) - 1.0).abs() < 2e-3, "{got} vs {}", lw / lb);
    assert!(got != lit.contrast_min.unwrap());
    // The ambient veil is no edge: the gradient numerator is the emitter's alone.
    assert!(both.max_gradient <= lit.max_gradient + 1e-12);
    let bare = Print {
        interface: Interface::None,
        ..COVER
    };
    let a = run([0.0; 3], &pattern(0.16, 0.0), &bare, &disc, &centre(0.0));
    let b = run([0.0; 3], &pattern(0.16, 0.0), &bare, &disc, &centre(3.0));
    assert_eq!(a, b);
}

#[test]
fn no_ambient_is_the_old_result_bit_for_bit() {
    let disc = ring(0.09, 0.35, [0.0; 2]);
    for alpha in [0.0, 0.2] {
        let old = run(
            [0.0, 0.0, 0.0],
            &pattern(0.16, alpha),
            &COVER,
            &disc,
            &Options::default(),
        );
        let zero = run(
            [0.0, 0.0, 0.0],
            &pattern(0.16, alpha),
            &COVER,
            &disc,
            &Options {
                ambient_radiance: 0.0,
                ..Options::default()
            },
        );
        assert_eq!(old, zero);
    }
}
