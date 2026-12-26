//! The bench of gates G25.2 and G25.3: a planar target in front of an ideal camera with a tilted
//! sensor, imaged exactly (`etendue_synth::blur::reference`, by sampling the pupil) and by the
//! production operator (`etendue_synth::blur`), and both images detected by calibration-rs with
//! its blur measurement on.

// Shared by the G25.2 and G25.3 tests, each of which uses a part.
#![allow(dead_code)]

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
/// 65 536 pupil samples (8 192 points under the square's 8 symmetries); the G25.2 record gives
/// their convergence.
pub const SAMPLES: u64 = 65_536;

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
    // On a hexagonal lattice: calibration-rs 1.1.0 finds the rectangular one (the same rings) in
    // none of the 15° cases and in only some of the 5° ones; the hexagonal one in all 24.
    let plain = TargetSpec::ringgrid_plain(RinggridLatticeSpec::Hex, 0.012, 5, 7, 0.0048, 0.0024);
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
    let surface = BlurSurface {
        camera_se3_surface: plane,
        half_size_m: [10.0, 10.0],
    };
    let (field, _) = BlurCamera::new(optics.clone(), camera.pinhole(), SIZE[0], SIZE[1])
        .unwrap()
        .field(&[surface], None)
        .unwrap();
    // The production path over the frame and a margin that holds every kernel reaching into it;
    // the reference's raster a little wider.
    let largest = field.sigma_px().iter().fold(0.0_f64, |a, s| a.max(*s));
    let margin = (2.5 * largest + 5.0 * gaussian).ceil() as u32 + 8;
    let operator = BlurOperator::new(gaussian);
    let (wide, _) = BlurCamera::with_margin(&optics, camera.pinhole(), SIZE[0], SIZE[1], margin)
        .unwrap()
        .field(&[surface], None)
        .unwrap();
    let reach = operator.reach_px(&wide);
    assert!(
        reach <= f64::from(margin),
        "reach {reach} px, margin {margin} px"
    );
    let t = std::time::Instant::now();
    let raster = planar
        .raster(SIZE[0], SIZE[1], FINE, SUB, margin + 4)
        .unwrap();
    let t_raster = t.elapsed().as_secs_f64();
    let t = std::time::Instant::now();
    let reference = planar
        .image(&raster.sharp(FINE).unwrap(), SAMPLES, gaussian)
        .unwrap();
    let t_reference = t.elapsed().as_secs_f64();
    let mut production = Vec::new();
    let mut t_production = 0.0;
    for &scale in scales {
        let input = raster
            .sharp(FINE / scale)
            .unwrap()
            .pixels_with_margin(scale, margin);
        let (w, h) = (SIZE[0] + 2 * margin, SIZE[1] + 2 * margin);
        let mut img = LinearImage::black(w * scale, h * scale);
        for (k, v) in input.iter().enumerate() {
            img.rgb[3 * k..3 * k + 3].copy_from_slice(&[*v as f32; 3]);
        }
        let t = std::time::Instant::now();
        let out = operator
            .apply_with_margin(&img, &wide, scale, margin)
            .unwrap();
        if scale == SCALE {
            t_production = t.elapsed().as_secs_f64();
        }
        production.push((
            scale,
            out.rgb
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| f64::from(c[0]))
                .collect(),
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

/// The image difference over the pixels whose σ is in `range` (every pixel of the frame), as a
/// fraction of the print's contrast: `(max, RMS, pixels)`.
pub fn difference(a: &[f64], b: &[f64], field: &PsfField, range: [f64; 2]) -> (f64, f64, usize) {
    let sigma = field.sigma_px();
    let (mut max, mut sum, mut n) = (0.0_f64, 0.0, 0);
    for k in 0..a.len() {
        if !(range[0]..=range[1]).contains(&sigma[k]) {
            continue;
        }
        let d = (a[k] - b[k]).abs();
        max = max.max(d);
        sum += d * d;
        n += 1;
    }
    let c = PAPER - INK;
    (max / c, (sum / n.max(1) as f64).sqrt() / c, n)
}

/// The model's defocus σ (the Lambertian pupil the images use) where a feature lies: its pixel
/// cast onto the target's plane (in the projection frame: `backproject` gives the mechanical
/// frame's direction).
pub fn model_sigma(camera: &PhysicalCamera, pixel: [f64; 2]) -> f64 {
    let (_, d) = camera.backproject(&Point2::new(pixel[0], pixel[1]));
    let d = camera.optics().mech_se3_projection().rotation.inverse() * d;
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
