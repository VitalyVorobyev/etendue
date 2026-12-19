//! G24.3's covered ring grid over the light table (`g24_3_convergence.rs`), shared with G29.1
//! (`g29_1_cover_shadow.rs`): the table, the board and its surface, its poses and camera, and
//! the white and black patches of an image.
//!
//! The table is the large one: an annulus of 125–350 mm at z = 0, emitting +Z. The camera sits
//! at its centre and looks up. A coded ring grid faces down, parallel to the table, at h = 50,
//! 175 and 300 mm, and also tilted 24° at 175 mm. The focal length at each height makes the
//! board about 610 of the image's 720 px wide. Its surface is white 0.20 and black 0.025 under a
//! specular front of n = 1.57 with a 15° lobe, bare, under a clear 1.6 mm cover of n = 1.5, or
//! under the same cover with a 15° anti-glare finish.

use etendue_scene::{CoverFinish, CoverSpec, SpecularSpec, SurfaceSpec};
use etendue_synth::board::BoardLayout;
use etendue_synth::images::LinearImage;
use etendue_synth::ringgrid::RingPrint;
use etendue_synth::{CanonicalCamera, PixelCentre};
use nalgebra::{Isometry3, Point2, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_dataset::TargetSpec;

use super::{facing_down, luminance};

pub const SIZE: [u32; 2] = [720, 540];
pub const TABLE: (f64, f64) = (0.125, 0.35);
pub const COVER: (f64, f64) = (0.0016, 1.5);
pub const LOBE_RAD: f64 = 15.0 * std::f64::consts::PI / 180.0;
/// The board's width in the image (px).
pub const BOARD_PX: f64 = 610.0;

pub fn board() -> TargetSpec {
    TargetSpec::ringgrid(0.008, 9, 10, 0.0048, 0.0032, 0.001152)
}

/// `(name, cover)`.
pub fn covers() -> [(&'static str, Option<CoverFinish>); 3] {
    [
        ("bare", None),
        ("clear", Some(CoverFinish::Clear)),
        (
            "antiglare",
            Some(CoverFinish::AntiGlare {
                lobe_fwhm_rad: LOBE_RAD,
            }),
        ),
    ]
}

/// `(name, height m, tilt about y, degrees)`.
pub const POSES: [(&str, f64, f64); 4] = [
    ("h050", 0.05, 0.0),
    ("h175", 0.175, 0.0),
    ("h300", 0.3, 0.0),
    ("h175t24", 0.175, 24.0),
];

pub fn surface(finish: Option<CoverFinish>) -> SurfaceSpec {
    SurfaceSpec {
        white_reflectance: 0.20,
        black_reflectance: 0.025,
        specular: Some(SpecularSpec {
            refractive_index: 1.57,
            lobe_fwhm_rad: LOBE_RAD,
        }),
        cover: finish.map(|finish| CoverSpec {
            thickness_m: COVER.0,
            refractive_index: COVER.1,
            finish,
            laser_scatter: None,
        }),
    }
}

pub fn pose(height: f64, tilt_deg: f64) -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(0.0, 0.0, height),
        UnitQuaternion::from_axis_angle(&Vector3::y_axis(), tilt_deg.to_radians()),
    ) * facing_down(Vector3::zeros())
}

pub fn canonical(height: f64, board_width: f64) -> CanonicalCamera {
    CanonicalCamera::pinhole(BOARD_PX * height / board_width, SIZE, PixelCentre::Integer)
}

/// The paper of a covered ring grid (`paper_margin_m`), for every cover alike.
pub fn paper_layout(print: &RingPrint) -> BoardLayout {
    print.layout((0.5e-3 * print.pitch_mm).max(3.0 * COVER.0))
}

/// Where pixel `(i, j)`'s ray meets the pattern (target frame, m), and whether its mirror ray off
/// the top face (widened by the lobe) reaches the table.
pub fn trace(
    model: &vision_calibration_core::CameraModel,
    world_se3_target: &Isometry3<f64>,
    covered: bool,
    i: u32,
    j: u32,
) -> Option<([f64; 2], bool)> {
    let ray = model.backproject_pixel(&Point2::new(f64::from(i), f64::from(j)));
    let inv = world_se3_target.inverse();
    let o = inv * Point3::origin();
    let d = (inv.rotation * ray.direction).normalize();
    if d.z >= 0.0 {
        return None;
    }
    let top = if covered { COVER.0 } else { 0.0 };
    let hit = o + d * ((top - o.z) / d.z);
    let at = if covered {
        // Snell at the top face, then down to the pattern.
        let eta = 1.0 / COVER.1;
        let cosi = -d.z;
        let k = 1.0 - eta * eta * (1.0 - cosi * cosi);
        let dr = d * eta + Vector3::z() * (eta * cosi - k.sqrt());
        hit + dr * (-top / dr.z)
    } else {
        hit
    };
    let mirror = world_se3_target.rotation * Vector3::new(d.x, d.y, -d.z);
    let hit_w = world_se3_target * hit;
    let glare = mirror.z < 0.0 && {
        let s = -hit_w.z / mirror.z;
        let r = (hit_w.x + s * mirror.x).hypot(hit_w.y + s * mirror.y);
        let m = s * LOBE_RAD.tan();
        r > TABLE.0 - m && r < TABLE.1 + m
    };
    Some(([at.x, at.y], glare))
}

/// The white and black patches' pixel indices: pixels whose ray (refracted by the cover) reaches
/// white paper between the markers, more than 1 mm from any ink, and those reaching the markers'
/// inner and outer ink rings, 0.25 mm inside their edges. Pixels whose mirror ray reaches the
/// table are left out.
pub fn patches(
    model: &vision_calibration_core::CameraModel,
    world_se3_target: &Isometry3<f64>,
    covered: bool,
    print: &RingPrint,
    layout: &BoardLayout,
) -> (Vec<usize>, Vec<usize>) {
    let [r0, b, c, r3] = print.ink_radii_mm;
    let margin = 0.25;
    let (mut white, mut black) = (Vec::new(), Vec::new());
    for j in 0..SIZE[1] {
        for i in 0..SIZE[0] {
            let Some((at, glare)) = trace(model, world_se3_target, covered, i, j) else {
                continue;
            };
            if glare {
                continue;
            }
            let rho = layout
                .points
                .iter()
                .map(|p| (p.position_m[0] - at[0]).hypot(p.position_m[1] - at[1]))
                .fold(f64::INFINITY, f64::min)
                * 1000.0;
            let k = (j * SIZE[0] + i) as usize;
            if rho > r3 + 1.0 && rho < 9.0 {
                white.push(k);
            } else if (rho > r0 + margin && rho < b - margin)
                || (rho > c + margin && rho < r3 - margin)
            {
                black.push(k);
            }
        }
    }
    (white, black)
}

pub fn lum(img: &LinearImage, k: usize) -> f64 {
    luminance(
        img,
        (k % SIZE[0] as usize) as i64,
        (k / SIZE[0] as usize) as i64,
    )
}

/// The mean of `pixels`.
pub fn mean(img: &LinearImage, pixels: &[usize]) -> f64 {
    pixels.iter().map(|&k| lum(img, k)).sum::<f64>() / pixels.len() as f64
}

/// `√(mean((x₀ − x₁)²) / 2) / mean(x)` over `pixels`.
pub fn relative_noise(a: &LinearImage, b: &LinearImage, pixels: &[usize]) -> f64 {
    let n = pixels.len() as f64;
    let (mut d2, mut sum) = (0.0, 0.0);
    for &k in pixels {
        let (x, y) = (lum(a, k), lum(b, k));
        d2 += (x - y).powi(2);
        sum += 0.5 * (x + y);
    }
    (d2 / n / 2.0).sqrt() / (sum / n)
}
