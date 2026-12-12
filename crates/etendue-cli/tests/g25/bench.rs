//! The bench of gates G25.2 and G25.3: a planar target in front of an ideal camera with a tilted
//! sensor, imaged exactly (`etendue_synth::blur::reference`, by sampling the pupil) and by the
//! production operator (`etendue_synth::blur`), and both images detected by calibration-rs with
//! its blur measurement on.

use std::f64::consts::PI;

use etendue_core::optics::{Lens, PhysicalCamera, PupilWeighting};
use etendue_scene::TargetGeometry;
use etendue_synth::blur::reference::{Fill, Planar};
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface, PsfField};
use etendue_synth::images::LinearImage;
use nalgebra::{Isometry3, Point2, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use serde_json::json;
use vision_calibration_core::{
    CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
};
use vision_calibration_dataset::{DetectorSpec, RinggridLatticeSpec, TargetSpec};
use vision_calibration_detect::{Feature, GrayImageView};
use vision_calibration_pipeline::dataset_runner::detect_target;

use super::pattern::{INK, PAPER, Pattern};

pub const SIZE: [u32; 2] = [480, 400];
pub const PITCH_M: f64 = 5e-6;
pub const FOCAL_M: f64 = 0.012;
pub const F_NUMBER: f64 = 2.8;
/// The target's centre, on the camera axis, m.
pub const DISTANCE_M: f64 = 0.55;
/// The target turned about its y axis, rad.
pub const TARGET_TURN: f64 = 0.35;
/// The production path's supersampling.
pub const SCALE: u32 = 4;
/// The reference's raster: nodes per pixel side, N-rooks points per node side; pupil samples.
pub const FINE: u32 = 16;
pub const SUB: u32 = 3;
/// 16384 antithetic pupil samples: ring centres within 0.002 px of 65536 samples' at σ 2–4 px.
pub const SAMPLES: u64 = 16384;

pub struct Target {
    pub name: &'static str,
    pub spec: TargetSpec,
    pub pattern: Pattern,
    pub detector: DetectorSpec,
}

fn printed(target: serde_json::Value) -> TargetGeometry {
    serde_json::from_value(json!({ "type": "printed", "target": target })).unwrap()
}

fn layout_of(geometry: &TargetGeometry) -> etendue_synth::board::BoardLayout {
    etendue_synth::board::layout(geometry).unwrap().unwrap()
}

fn ring(spec: TargetSpec) -> Pattern {
    let print = etendue_cli::prints::ring_print(&spec).unwrap().unwrap();
    Pattern::new(print.layout(0.5e-3 * print.pitch_mm))
}

/// The targets of the gates.
pub fn targets() -> Vec<Target> {
    let blur: DetectorSpec = serde_json::from_value(json!({ "measure_blur": true })).unwrap();
    let rings: DetectorSpec =
        serde_json::from_value(json!({ "ringgrid": { "center_method": "photometric" } })).unwrap();
    // Rings large enough to be found up to a σ of 4 px (about 5 px per mm on the target).
    let plain = TargetSpec::ringgrid_plain(RinggridLatticeSpec::Rect, 0.012, 5, 7, 0.0048, 0.0024);
    let coded = TargetSpec::ringgrid(0.012, 7, 7, 0.0072, 0.0048, 0.001728);
    let chess = serde_json::from_value(json!({
        "type": "board",
        "board": { "kind": "chessboard", "rows": 6, "cols": 8, "square_size_m": 0.008 }
    }))
    .unwrap();
    let puzzle = printed(json!({
        "kind": "puzzle_board", "rows": 9, "cols": 11, "square_size_mm": 7.0
    }));
    vec![
        Target {
            name: "ringgrid_plain",
            pattern: ring(plain.clone()),
            spec: plain,
            detector: rings,
        },
        Target {
            name: "ringgrid_coded",
            pattern: ring(coded.clone()),
            spec: coded,
            detector: rings,
        },
        Target {
            name: "chessboard",
            pattern: Pattern::new(layout_of(&chess)),
            spec: TargetSpec::chessboard(6, 8, 0.008),
            detector: blur,
        },
        Target {
            name: "puzzleboard",
            pattern: Pattern::new(layout_of(&puzzle)),
            spec: TargetSpec::puzzleboard("puzzle_9x11", 0.007),
            detector: blur,
        },
    ]
}

/// Which side of the target the camera is focused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Focused beyond the target.
    Far,
    /// Focused before it.
    Near,
}

/// The camera's pose seen from the target (the target faces +Z, the camera looks down its −Z,
/// the print upright), turned by [`TARGET_TURN`] about the target's y axis.
pub fn proj_se3_plane() -> Isometry3<f64> {
    let r = Rotation3::from_axis_angle(&Vector3::y_axis(), TARGET_TURN)
        * Rotation3::from_axis_angle(&Vector3::x_axis(), PI);
    let z = r * Vector3::z();
    Isometry3::from_parts(
        Translation3::from(-DISTANCE_M * z),
        UnitQuaternion::from_rotation_matrix(&r),
    )
    .inverse()
}

fn as_built() -> CameraParams {
    CameraParams::new(
        ProjectionParams::Pinhole,
        DistortionParams::None,
        SensorParams::Identity,
        FxFyCxCy {
            fx: 1.0,
            fy: 1.0,
            cx: f64::from(SIZE[0] - 1) / 2.0,
            cy: f64::from(SIZE[1] - 1) / 2.0,
        },
    )
}

pub fn camera(focus_m: f64, tilt: f64) -> PhysicalCamera {
    PhysicalCamera::new(
        Lens::new(FOCAL_M, F_NUMBER),
        PITCH_M,
        focus_m,
        [tilt, 0.0],
        &as_built(),
    )
    .unwrap()
}

/// The defocus σ (uniform pupil) of the projection-frame point `x`, px.
pub fn sigma_at(camera: &PhysicalCamera, x: &Point3<f64>) -> f64 {
    let m = camera.optics().mech_se3_projection() * x;
    camera
        .optics()
        .defocus_footprint(&m, &PupilWeighting::Uniform)
        .map_or(f64::NAN, |f| f.sigma_px())
}

/// The focus distance (from the datum) that gives the target's centre a σ of `sigma` px on `side`.
pub fn focus_for(sigma: f64, side: Side, tilt: f64) -> Option<f64> {
    let centre = Point3::new(0.0, 0.0, DISTANCE_M);
    let at = |d: f64| sigma_at(&camera(d, tilt), &centre);
    // The focus that puts the centre in focus: σ's minimum along the axis.
    let (mut lo, mut hi) = (0.2, 2.0);
    for _ in 0..200 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if at(a) < at(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    let sharp = 0.5 * (lo + hi);
    let (mut a, mut b) = match side {
        Side::Far => (sharp, 50.0),
        Side::Near => (sharp, 6.0 * FOCAL_M),
    };
    if at(b) < sigma {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (a + b);
        if at(mid) < sigma {
            a = mid;
        } else {
            b = mid;
        }
    }
    Some(0.5 * (a + b))
}

/// The two images of one case and the production field.
pub struct Images {
    pub camera: PhysicalCamera,
    pub field: PsfField,
    pub reference: Vec<f64>,
    /// The production image at each scale (1, 2 and [`SCALE`]).
    pub production: Vec<(u32, Vec<f64>)>,
    pub seconds: [f64; 3],
}

/// The image in 8 bits, `offset` DN added before rounding.
fn gray(v: &[f64], offset: f64) -> Vec<u8> {
    v.iter()
        .map(|x| (x * 255.0 + offset).round().clamp(0.0, 255.0) as u8)
        .collect()
}

/// The number of dither offsets [`detect_mean`] averages over.
pub const DITHERS: u32 = 16;

pub fn render(target: &Target, focus_m: f64, tilt: f64, gaussian: f64, scales: &[u32]) -> Images {
    let camera = camera(focus_m, tilt);
    let optics = camera.optics().clone();
    let plane = proj_se3_plane();
    let radiance = |p: [f64; 2]| target.pattern.radiance(p);
    let planar = Planar {
        optics: &optics,
        mech_se3_plane: optics.mech_se3_projection() * plane,
        radiance: &radiance,
        fill: Fill::Lambertian,
    };
    let blur = BlurCamera::new(optics.clone(), camera.pinhole(), SIZE[0], SIZE[1]).unwrap();
    let surface = BlurSurface {
        camera_se3_surface: plane,
        half_size_m: [10.0, 10.0],
    };
    let (field, _) = blur.field(&[surface], None).unwrap();
    let reach = field.sigma_px().iter().fold(0.0_f64, |a, s| a.max(*s));
    let margin = (2.5 * reach + 5.0 * gaussian).ceil() as u32 + 8;
    let t = std::time::Instant::now();
    let raster = planar.raster(SIZE[0], SIZE[1], FINE, SUB, margin).unwrap();
    let t_raster = t.elapsed().as_secs_f64();
    let t = std::time::Instant::now();
    let reference = planar
        .image(&raster.sharp(FINE).unwrap(), SAMPLES, gaussian)
        .unwrap();
    let t_reference = t.elapsed().as_secs_f64();
    let mut production = Vec::new();
    let mut t_production = 0.0;
    for &scale in scales {
        let input = raster.sharp(FINE / scale).unwrap().pixels(scale);
        let mut img = LinearImage::black(SIZE[0] * scale, SIZE[1] * scale);
        for (k, v) in input.iter().enumerate() {
            img.rgb[3 * k..3 * k + 3].copy_from_slice(&[*v as f32; 3]);
        }
        let t = std::time::Instant::now();
        let out = BlurOperator::new(gaussian)
            .apply_supersampled(&img, &field, scale)
            .unwrap();
        if scale == SCALE {
            t_production = t.elapsed().as_secs_f64();
        }
        production.push((
            scale,
            out.rgb.chunks_exact(3).map(|c| f64::from(c[0])).collect(),
        ));
    }
    Images {
        camera,
        field,
        reference,
        production,
        seconds: [t_raster, t_reference, t_production],
    }
}

pub fn detect(target: &Target, image: &[f64]) -> Vec<Feature> {
    detect_offset(target, image, 0.0)
}

fn detect_offset(target: &Target, image: &[f64], offset: f64) -> Vec<Feature> {
    let g = gray(image, offset);
    detect_target(
        GrayImageView::new(SIZE[0], SIZE[1], &g).unwrap(),
        &target.spec,
        Some(&target.detector),
    )
    .unwrap()
}

/// The image difference over the pixels whose σ is in `range` (10 px from the borders), as a
/// fraction of the print's contrast: `(max, RMS, pixels)`.
pub fn difference(a: &[f64], b: &[f64], field: &PsfField, range: [f64; 2]) -> (f64, f64, usize) {
    let sigma = field.sigma_px();
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let (mut max, mut sum, mut n) = (0.0_f64, 0.0, 0);
    for y in 10..h - 10 {
        for x in 10..w - 10 {
            let k = y * w + x;
            if !(range[0]..=range[1]).contains(&sigma[k]) {
                continue;
            }
            let d = (a[k] - b[k]).abs();
            max = max.max(d);
            sum += d * d;
            n += 1;
        }
    }
    let c = PAPER - INK;
    (max / c, (sum / n.max(1) as f64).sqrt() / c, n)
}

/// The model's defocus σ (the Lambertian pupil the images use) where a feature lies: its pixel
/// cast onto the target's plane.
pub fn model_sigma(camera: &PhysicalCamera, pixel: [f64; 2]) -> f64 {
    let (_, d) = camera.backproject(&Point2::new(pixel[0], pixel[1]));
    let plane = proj_se3_plane();
    let n = plane.rotation * Vector3::z();
    let t = n.dot(&plane.translation.vector) / n.dot(&d);
    let x = Point3::from(d * t);
    let toward = if n.dot(&d) > 0.0 { -n } else { n };
    let optics = camera.optics();
    let to_mech = optics.mech_se3_projection();
    optics
        .defocus_footprint(
            &(to_mech * x),
            &PupilWeighting::Lambertian {
                normal: to_mech * toward,
            },
        )
        .map_or(f64::NAN, |f| f.sigma_px())
}

/// `σ = √(tr Σ / 2)` of a detector's PSF covariance.
pub fn sigma_of(psf: [f64; 3]) -> f64 {
    (0.5 * (psf[0] + psf[2])).max(0.0).sqrt()
}

/// A feature as [`detect_mean`] gives it: its board point, and its centre and PSF covariance
/// averaged over the dithers.
pub struct MeanFeature {
    pub key: [u64; 3],
    pub image_xy: [f64; 2],
    pub psf_px: Option<[f64; 3]>,
}

/// The features detected in the image at [`DITHERS`] offsets `(d + ½)/DITHERS − ½` DN before
/// the 8-bit rounding, their centres and PSFs averaged over the offsets that found them; a
/// feature counts if at least half the offsets found it. Also the number of offsets that found
/// anything: the plain ring grid's detector finds nothing at all at some. The detector reads 8 bits; a change of a
/// few hundredths of a DN flips the rounding of many pixels and moves a ring centre by up to
/// 0.015 px. Over a
/// uniform dither of one DN the quantiser's mean is the image itself, so the average is what the
/// detector makes of the image, not of its rounding.
pub fn detect_mean(target: &Target, image: &[f64]) -> (Vec<MeanFeature>, u32) {
    use std::collections::HashMap;
    // Per feature: the offsets that found it, its centres' and PSFs' sums, the PSFs found.
    type Sums = (u32, [f64; 2], [f64; 3], u32);
    let mut sums: HashMap<[u64; 3], Sums> = HashMap::new();
    let mut found = 0;
    for d in 0..DITHERS {
        let offset = (f64::from(d) + 0.5) / f64::from(DITHERS) - 0.5;
        let features = detect_offset(target, image, offset);
        if features.is_empty() {
            continue;
        }
        found += 1;
        for f in features {
            let e = sums
                .entry(f.world_xyz.map(f64::to_bits))
                .or_insert((0, [0.0; 2], [0.0; 3], 0));
            e.0 += 1;
            e.1[0] += f.image_xy[0];
            e.1[1] += f.image_xy[1];
            if let Some(b) = f.blur {
                e.3 += 1;
                for (a, v) in e.2.iter_mut().zip(b.psf_px) {
                    *a += v;
                }
            }
        }
    }
    let mut out: Vec<MeanFeature> = sums
        .into_iter()
        .filter(|(_, e)| 2 * e.0 >= DITHERS)
        .map(|(key, (n, c, p, b))| MeanFeature {
            key,
            image_xy: [c[0] / f64::from(n), c[1] / f64::from(n)],
            psf_px: (b == n).then(|| p.map(|v| v / f64::from(b))),
        })
        .collect();
    out.sort_by_key(|f| f.key);
    (out, found)
}

/// The least-squares shift `δ` (px) that best explains `a − b` as `b` moved by `δ`
/// (`a ≈ b − δ·∇b`), over the image less a 10 px border: what the difference of two images is as
/// a shift of the whole picture, whatever a detector makes of it.
pub fn image_shift(a: &[f64], b: &[f64]) -> [f64; 2] {
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let (mut sxx, mut sxy, mut syy, mut bx, mut by) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for y in 10..h - 10 {
        for x in 10..w - 10 {
            let k = y * w + x;
            let gx = 0.5 * (b[k + 1] - b[k - 1]);
            let gy = 0.5 * (b[k + w] - b[k - w]);
            let d = a[k] - b[k];
            sxx += gx * gx;
            sxy += gx * gy;
            syy += gy * gy;
            bx -= d * gx;
            by -= d * gy;
        }
    }
    let det = sxx * syy - sxy * sxy;
    [(syy * bx - sxy * by) / det, (sxx * by - sxy * bx) / det]
}

/// `image` with a deterministic uniform noise of ± `fraction` of the contrast added: the
/// detector's repeatability on a change of that size, which carries no geometry.
pub fn perturbed(image: &[f64], fraction: f64) -> Vec<f64> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    image
        .iter()
        .map(|v| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let u = (state >> 11) as f64 / (1_u64 << 53) as f64;
            v + (2.0 * u - 1.0) * fraction * (PAPER - INK)
        })
        .collect()
}

/// The centre differences (px) of the features `a` and `b` share: largest, median, and how many
/// exceed `limit`.
pub fn centre_differences(a: &[MeanFeature], b: &[MeanFeature], limit: f64) -> (f64, f64, usize) {
    let by: std::collections::HashMap<_, _> = b.iter().map(|f| (f.key, f)).collect();
    let mut d: Vec<f64> = a
        .iter()
        .filter_map(|f| {
            let g = by.get(&f.key)?;
            Some((f.image_xy[0] - g.image_xy[0]).hypot(f.image_xy[1] - g.image_xy[1]))
        })
        .collect();
    d.sort_by(f64::total_cmp);
    if d.is_empty() {
        return (0.0, 0.0, 0);
    }
    (
        d[d.len() - 1],
        d[d.len() / 2],
        d.iter().filter(|v| **v > limit).count(),
    )
}
