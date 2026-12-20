//! The criterion end to end, on a pinhole looking up through a light table at a target above it.

use core::f64::consts::PI;

use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::{
    CameraModel, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};

use super::super::annulus::disc_irradiance;
use super::fresnel::PrintTransfer;
use super::*;

pub(super) fn pinhole() -> CameraModel {
    CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 600.0,
            fy: 600.0,
            cx: 319.5,
            cy: 239.5,
        },
    )
    .build()
    .unwrap()
}

/// A camera at `at` looking along world +Z.
pub(super) fn up(at: [f64; 3]) -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(at[0], at[1], at[2]),
        UnitQuaternion::identity(),
    )
}

/// A 200 × 160 mm pattern at `height`, facing down, tilted `alpha` about world x.
pub(super) fn pattern(height: f64, alpha: f64) -> Pattern {
    Pattern::new(
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, height),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), alpha)
                * UnitQuaternion::from_axis_angle(&Vector3::x_axis(), PI),
        ),
        [-0.1, -0.08, 0.1, 0.08],
        0.004,
    )
}

pub(super) const COVER: Print = Print::new(
    0.2,
    0.025,
    Interface::Cover {
        index: 1.5,
        thickness_m: 0.0016,
        clear: true,
    },
);

/// The default options, changed by `f`.
pub(super) fn options(f: impl FnOnce(&mut Options)) -> Options {
    let mut o = Options::default();
    f(&mut o);
    o
}

/// `print` with no specular interface.
pub(super) fn matte(print: Print) -> Print {
    Print::new(print.white, print.black, Interface::None)
}

pub(super) fn ring(inner: f64, outer: f64, taper: [f64; 2]) -> Emitter {
    Emitter::new(
        Isometry3::identity(),
        3.0,
        EmitterShape::annulus(inner, outer, taper),
    )
}

pub(super) fn run(
    camera: [f64; 3],
    p: &Pattern,
    print: &Print,
    e: &Emitter,
    options: &Options,
) -> Glare {
    let model = pinhole();
    let view = View {
        model: &model,
        resolution: [640, 480],
        world_se3_camera: up(camera),
    };
    evaluate(&view, p, print, e, options)
}

#[test]
fn a_level_view_is_mirrored_twice_its_size() {
    // The whole image sees the pattern (±85 × ±63 mm at 0.16 m): the footprint is the visible
    // patch ×2 about the pupil, 4× its area; the farthest point is twice the corner's distance.
    let g = run(
        [0.0, 0.0, 0.0],
        &pattern(0.16, 0.0),
        &COVER,
        &ring(0.3, 0.35, [0.0; 2]),
        &Options::default(),
    );
    assert!(g.reflects);
    assert!(
        (g.footprint_area_m2 / g.visible_area_m2 - 4.0).abs() < 1e-9,
        "{g:?}"
    );
    let h = 0.16 - 0.0016;
    let corner = (320.0f64.hypot(240.0)) / 600.0 * h;
    let [near, far] = g.radius_range_m.unwrap();
    assert_eq!(near, 0.0);
    assert!(
        (far - 2.0 * corner).abs() < 1e-9,
        "{far} vs {}",
        2.0 * corner
    );
    // Its farthest point is short of the 0.3 m hole: dark field, every tier passes.
    assert!(far < 0.3);
    assert_eq!(g.overlap_fraction, 0.0);
    assert_eq!(g.veiled_fraction, 0.0);
    assert_eq!(
        (g.tiers.dark_field, g.tiers.edge_free, g.tiers.contrast),
        (true, true, true)
    );
    assert_eq!(g.contrast_min, Some(g.contrast_unveiled));
    for p in &g.footprint {
        assert!(p[2].abs() < 1e-12);
    }
}

#[test]
fn the_contrast_at_the_centre_in_closed_form() {
    // One grid cell, the principal point: P straight above the pupil mirrors the disc's centre.
    let disc = ring(0.0, 0.35, [0.0; 2]);
    let options = options(|o| {
        o.grid_cols = 1;
        o.irradiance_stride = 1;
    });
    let g = run(
        [0.0, 0.0, 0.0],
        &pattern(0.16, 0.0),
        &COVER,
        &disc,
        &options,
    );
    let h = 0.16 - 0.0016;
    let lm = 0.04 * 3.0;
    let e = disc_irradiance(3.0, 0.35, h, 0.0);
    let t = PrintTransfer::covered(1.5);
    let (lw, lb) = (
        0.2 * e / PI * t.factor(0.2, 1.0),
        0.025 * e / PI * t.factor(0.025, 1.0),
    );
    let c = (lw + lm) / (lb + lm);
    assert!(
        (g.contrast_min.unwrap() / c - 1.0).abs() < 1e-12,
        "{g:?} vs {c}"
    );
    // The veil costs most of the print's contrast here (about 8.9 without it).
    assert!(c < 0.3 * g.contrast_unveiled, "{c}");
    assert!(!g.tiers.dark_field && g.overlap_fraction > 0.99);
}

#[test]
fn the_contrast_does_not_depend_on_the_power() {
    let p = pattern(0.15, 0.2);
    let a = run(
        [0.02, 0.0, 0.0],
        &p,
        &COVER,
        &ring(0.03, 0.35, [0.02, 0.1]),
        &Options::default(),
    );
    let mut brighter = ring(0.03, 0.35, [0.02, 0.1]);
    brighter.radiance *= 7.0;
    let b = run([0.02, 0.0, 0.0], &p, &COVER, &brighter, &Options::default());
    let (ca, cb) = (a.contrast_min.unwrap(), b.contrast_min.unwrap());
    assert!((ca / cb - 1.0).abs() < 1e-12, "{ca} vs {cb}");
    assert!((a.max_gradient - b.max_gradient).abs() < 1e-12);
}

#[test]
fn the_interpolated_irradiance_is_close() {
    let p = pattern(0.12, 0.15);
    let e = ring(0.02, 0.35, [0.05, 0.1]);
    let fine = options(|o| o.irradiance_stride = 1);
    let (a, b) = (
        run([0.01, -0.02, 0.0], &p, &COVER, &e, &fine),
        run([0.01, -0.02, 0.0], &p, &COVER, &e, &Options::default()),
    );
    for (x, y) in [
        (a.contrast_min.unwrap(), b.contrast_min.unwrap()),
        (a.contrast_median.unwrap(), b.contrast_median.unwrap()),
    ] {
        assert!((x / y - 1.0).abs() < 2e-3, "{x} vs {y}");
    }
}

#[test]
fn soft_edges_have_no_step() {
    // A hole of 30 mm with hard edges under the view: the inner edge crosses the footprint.
    let p = pattern(0.15, 0.0);
    let hard = run(
        [0.0, 0.0, 0.0],
        &p,
        &COVER,
        &ring(0.03, 0.35, [0.0; 2]),
        &Options::default(),
    );
    assert!(hard.hard_edge && !hard.tiers.edge_free);
    let soft = run(
        [0.0, 0.0, 0.0],
        &p,
        &COVER,
        &ring(0.03, 0.35, [0.15, 0.1]),
        &Options::default(),
    );
    assert!(!soft.hard_edge);
    assert!(
        soft.max_gradient < 0.5 * hard.max_gradient,
        "{} vs {}",
        soft.max_gradient,
        hard.max_gradient
    );
    assert_eq!(soft.azimuth_deg, Some([0.0, 360.0]));
}

#[test]
fn nothing_mirrors_without_an_interface_or_behind_the_target() {
    let matte = matte(COVER);
    let g = run(
        [0.0, 0.0, 0.0],
        &pattern(0.15, 0.0),
        &matte,
        &ring(0.0, 0.35, [0.0; 2]),
        &Options::default(),
    );
    assert!(!g.reflects && g.tiers.dark_field);
    assert!((g.contrast_unveiled - 8.0).abs() < 1e-12);
    assert_eq!(g.contrast_min, Some(8.0));
    // The camera above the target sees its back.
    let g = run(
        [0.0, 0.0, 0.3],
        &pattern(0.15, 0.0),
        &COVER,
        &ring(0.0, 0.35, [0.0; 2]),
        &Options::default(),
    );
    assert!(!g.reflects && g.visible_area_m2 == 0.0 && g.contrast_min.is_none());
}

/// A deterministic sequence in `[0, 1)`.
fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

#[test]
fn the_tiers_agree_with_the_geometry() {
    let mut s = 11;
    for _ in 0..40 {
        let camera = [0.08 * (lcg(&mut s) - 0.5), 0.08 * (lcg(&mut s) - 0.5), 0.0];
        let p = pattern(0.08 + 0.12 * lcg(&mut s), 0.45 * (lcg(&mut s) - 0.5));
        let inner = 0.02 + 0.2 * lcg(&mut s);
        let e = ring(inner, 0.35, [0.0; 2]);
        let g = run(camera, &p, &COVER, &e, &Options::default());
        assert!((0.0..=1.0).contains(&g.overlap_fraction));
        if let Some([near, far]) = g.radius_range_m {
            let disjoint = far <= inner || near >= 0.35;
            assert_eq!(disjoint, g.tiers.dark_field, "{g:?}");
        }
        if g.tiers.dark_field {
            assert!(g.azimuth_deg.is_none());
        }
        // The sampled veil lies within the footprint's overlap.
        if g.veiled_fraction > 0.0 {
            assert!(g.overlap_fraction > 0.0);
        }
        if g.tiers.dark_field {
            assert!(g.tiers.edge_free && g.max_gradient == 0.0);
        }
    }
}
