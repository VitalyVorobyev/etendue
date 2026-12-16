use etendue_scene::{CoverFinish, CoverSpec, LaserSpec};
use nalgebra::{Point2, Translation3, UnitQuaternion};

use super::*;
use crate::images::RenderPasses;
use crate::laser_cover::LaserCover;
use crate::laser_render::{LaserCovers, laser_radiance_over_cover};
use crate::remap::{CanonicalCamera, PixelCentre};

const T: f64 = 0.00155;
const N: f64 = 1.5;
const DEPTH: f64 = 0.3;
const W: usize = 240;
const H: usize = 12;
const FOCAL_PX: f64 = 3000.0;
const WHITE: f64 = 0.4;
const BLACK: f64 = 0.1;

fn surface(finish: CoverFinish, scatter: LaserScatter) -> SurfaceSpec {
    SurfaceSpec {
        white_reflectance: WHITE,
        black_reflectance: BLACK,
        specular: None,
        cover: Some(CoverSpec {
            thickness_m: T,
            refractive_index: N,
            finish,
            laser_scatter: Some(scatter),
        }),
    }
}

/// A target facing the camera (at the world's origin, looking along +Z): its top face
/// `DEPTH` away, the pattern the cover's thickness farther.
fn world_se3_target() -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(0.0, 0.0, DEPTH + T),
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), PI),
    )
}

/// A laser 80 mm to the camera's side, its sheet (the laser's y–z plane) through the point
/// of the top face on the camera's axis: 15° of triangulation, the stripe along the image's y.
fn world_se3_laser() -> Isometry3<f64> {
    let tilt = (0.08_f64 / DEPTH).atan();
    Isometry3::from_parts(
        Translation3::new(-0.08, 0.0, 0.0),
        UnitQuaternion::from_axis_angle(&Vector3::y_axis(), tilt),
    )
}

fn laser() -> LaserSpec {
    serde_json::from_value(serde_json::json!({
        "id": "laser", "parent": "world",
        "parent_se3_self": {"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]},
        "fan_half_angle": 0.3, "fan_length": 2.0,
        "wavelength_nm": 405.0, "beam_waist_m": 2e-4, "power_w": 1e-3
    }))
    .unwrap()
}

/// Paper over ±50 mm, and ink on top of it over the target's `y > 0` half (the image's
/// upper rows: the target faces the camera turned about x).
fn ink() -> InkMap {
    let quad =
        |y0: f64, y1: f64, z: f64| [[-0.05, y0, z], [0.05, y0, z], [0.05, y1, z], [-0.05, y1, z]];
    let positions = [quad(-0.05, 0.05, -1e-6), quad(0.0, 0.05, 0.0)].concat();
    let triangles = [[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]];
    InkMap::new(&positions, &triangles, &[false, false, true, true]).unwrap()
}

fn canonical() -> CanonicalCamera {
    CanonicalCamera::pinhole(FOCAL_PX, [W as u32, H as u32], PixelCentre::Half)
}

/// The laser image of the cover: every pixel the glass's top face.
fn image(surface: &SurfaceSpec) -> Vec<f64> {
    let passes = RenderPasses {
        width: W as u32,
        height: H as u32,
        depth: vec![DEPTH as f32; W * H],
        normal: Some([0.0, 0.0, -1.0].repeat(W * H)),
        albedo: Some(vec![0.0; 3 * W * H]),
    };
    let beam = Beam::new(&laser(), &world_se3_laser(), vec![]).unwrap();
    let map = ink();
    let covers = LaserCovers {
        top_albedo: cover_scatter_albedo(surface.cover.as_ref().unwrap()),
        on_pattern: PatternUnderCover::new(surface, world_se3_target(), &map)
            .unwrap()
            .into_iter()
            .collect(),
    };
    laser_radiance_over_cover(
        &canonical(),
        &Isometry3::identity(),
        &passes,
        &[&beam],
        Some(&covers),
    )
    .unwrap()
    .rgb
    .chunks(3)
    .map(|c| f64::from(c[0]))
    .collect()
}

/// A row's flux and the centroid of its line, in pixel coordinates.
fn line(image: &[f64], row: usize) -> (f64, f64) {
    let r = &image[row * W..(row + 1) * W];
    let flux: f64 = r.iter().sum();
    let offset = PixelCentre::Half.offset();
    let centre = r
        .iter()
        .enumerate()
        .map(|(i, v)| (i as f64 + offset) * v)
        .sum::<f64>()
        / flux;
    (flux, centre)
}

/// Where the ground truth puts the stripe in image row `row` (its `u`), under `scatter`.
fn truth(scatter: LaserScatter, row: usize) -> f64 {
    let cover = LaserCover {
        cover: TargetCover::new(T, N).unwrap(),
        scatter,
    };
    let target = world_se3_target();
    let stripe = cover
        .stripe(&laser(), &world_se3_laser(), &target, [0.1, 0.1], 2e-5)
        .unwrap();
    let eye = target.inverse() * Point3::origin();
    let seen = cover.seen(&eye, &stripe.points).unwrap();
    let model = canonical().model().unwrap();
    let pixels: Vec<Point2<f64>> = seen
        .iter()
        .map(|p| model.project_point(&(target * p.xyz())).unwrap())
        .collect();
    let v = row as f64 + PixelCentre::Half.offset();
    let k = (1..pixels.len())
        .find(|&k| (pixels[k - 1].y - v) * (pixels[k].y - v) <= 0.0)
        .expect("the stripe crosses the row");
    let (a, b) = (pixels[k - 1], pixels[k]);
    a.x + (b.x - a.x) * (v - a.y) / (b.y - a.y)
}

#[test]
fn the_ink_map_reads_the_top_layer() {
    let map = ink();
    assert_eq!(map.dark_at(0.01, 0.02), Some(true));
    assert_eq!(map.dark_at(0.01, -0.02), Some(false));
    assert_eq!(map.dark_at(-0.049, 0.049), Some(true));
    assert_eq!(map.dark_at(0.06, 0.0), None);
    assert_eq!(map.dark_at(0.0, -0.051), None);
    assert!(InkMap::new(&[], &[], &[]).is_err());
}

/// Under a clear cover the line is drawn where the ground truth has it, on the pattern seen
/// through the glass, and not where the top-face model would put it.
#[test]
fn the_line_under_a_clear_cover_is_where_the_ground_truth_puts_it() {
    let image = image(&surface(CoverFinish::Clear, LaserScatter::Pattern));
    for row in [1, H - 2] {
        let (flux, centre) = line(&image, row);
        assert!(flux > 0.0);
        let (pattern, top) = (
            truth(LaserScatter::Pattern, row),
            truth(LaserScatter::CoverTop, row),
        );
        assert!(
            (top - pattern).abs() > 1.0,
            "the two models differ: {top} {pattern}"
        );
        assert!(
            (centre - pattern).abs() < 0.02,
            "row {row}: line at {centre}, truth {pattern} (top face {top})"
        );
    }
    // The top-face model draws it on the top face, as before.
    let on_top = image_on_top();
    let (_, centre) = line(&on_top, 1);
    assert!((centre - truth(LaserScatter::CoverTop, 1)).abs() < 0.02);
}

fn image_on_top() -> Vec<f64> {
    image(&surface(CoverFinish::Clear, LaserScatter::CoverTop))
}

/// The line's flux follows the pattern under it: over ink it is the ink's share of the
/// paper's. On the top face it does not.
#[test]
fn the_line_s_flux_follows_the_ink_under_a_clear_cover() {
    let image = image(&surface(CoverFinish::Clear, LaserScatter::Pattern));
    // Rows 1 and H − 2 are mirror images about the camera's axis: ink above, paper below.
    let (ink, paper) = (line(&image, 1).0, line(&image, H - 2).0);
    assert!(
        (ink / paper - BLACK / WHITE).abs() < 1e-6,
        "{}",
        ink / paper
    );
    let on_top = image_on_top();
    let (a, b) = (line(&on_top, 1).0, line(&on_top, H - 2).0);
    assert!((a / b - 1.0).abs() < 1e-6);

    // The level, against the closed form at the line's centre: ρ/π·E·T_l·T_v/n² with the
    // laser 15° off the normal and the camera on it.
    let (white, bare) = (paper, WHITE);
    let cos_l = DEPTH / 0.08_f64.hypot(DEPTH);
    let through = (1.0 - reflectance(cos_l, N)) * (1.0 - reflectance(1.0, N)) / (N * N);
    // The same line on a bare Lambertian surface of the paper's reflectance, at the top face.
    let top_flux = line(&on_top, H - 2).0 / cover_scatter_albedo(&cover_spec()) * bare;
    assert!(
        (white / (top_flux * through) - 1.0).abs() < 0.01,
        "{}",
        white / (top_flux * through)
    );
}

fn cover_spec() -> CoverSpec {
    surface(CoverFinish::Clear, LaserScatter::Pattern)
        .cover
        .unwrap()
}

/// The top face's own return: none on a polished cover; on an anti-glare one, the GGX lobe
/// of its finish, at the unrefracted position.
#[test]
fn an_anti_glare_top_adds_its_lobe_at_the_unrefracted_position() {
    let clear = image(&surface(CoverFinish::Clear, LaserScatter::Pattern));
    let row = 1; // over ink, where the top face's share is largest
    let (pattern_flux, _) = line(&clear, row);
    for fwhm_deg in [2.0_f64, 5.0, 10.0, 20.0, 40.0] {
        let finish = CoverFinish::AntiGlare {
            lobe_fwhm_rad: fwhm_deg.to_radians(),
        };
        let image = image(&surface(finish, LaserScatter::Pattern));
        let extra: Vec<f64> = (0..W)
            .map(|i| image[row * W + i] - clear[row * W + i])
            .collect();
        let flux: f64 = extra.iter().sum();
        let centre = extra
            .iter()
            .enumerate()
            .map(|(i, v)| (i as f64 + 0.5) * v)
            .sum::<f64>()
            / flux;
        let white = line(&clear, H - 2).0;
        println!(
            "lobe {fwhm_deg}°: top-face return {:.4} of the white-ink line, {:.4} of the \
             black-ink line",
            flux / white,
            flux / pattern_flux
        );
        assert!(flux > 0.0);
        assert!((centre - truth(LaserScatter::CoverTop, row)).abs() < 0.05);
    }
}
