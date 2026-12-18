//! G24.3's characterisation (no gate): how fast a covered ring grid over the light table
//! converges in Cycles.
//!
//! The table is the large one: an annulus of 125–350 mm at z = 0, emitting +Z. The camera sits
//! at its centre and looks up. A coded ring grid faces down, parallel to the table, at h = 50,
//! 175 and 300 mm, and also tilted 24° at 175 mm. The focal length at each height makes the
//! board about 610 of the image's 720 px wide.
//!
//! Its surface is white 0.20 and black 0.025 under a specular front of n = 1.57 with a 15° lobe.
//! It is rendered bare, under a clear 1.6 mm cover of n = 1.5, and under the same cover with a
//! 15° anti-glare finish, at 64, 256 and 1024 samples per pixel. Each is rendered at two seeds.
//! Measured per case:
//!
//! - **(a)** the relative noise, `√(mean((x₀ − x₁)²) / 2) / mean(x)`, over pixels whose ray (refracted
//!   by the cover, as `seen_through` does) reaches white paper between the markers, and over
//!   pixels whose ray reaches the markers' inner and outer ink rings. Pixels whose mirror ray
//!   (off the top face, widened by 15°) reaches the table are left out.
//! - **(b)** calibration-rs's ring-grid detector on the seed-0 image, exposed so the white patch
//!   is 180 DN of 255 and clipped: markers found of those in the image, and their RMS distance
//!   from the ground truth's pixels (`seen_through`, the projection).
//! - **(c)** the render time of a frame, 720 × 540 on the GPU: the interval between two
//!   frames' completion in one Blender run (a warm-up frame first).
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g24_3_convergence -- --ignored --nocapture
//! ```

mod g24;

use std::sync::Mutex;
use std::time::Instant;

use etendue_cli::prints::ring_print;
use etendue_cli::progress::{Control, Progress};
use etendue_cli::render::{Blender, run_blender};
use etendue_scene::{CoverFinish, CoverSpec, SpecularSpec, SurfaceSpec};
use etendue_synth::board::BoardLayout;
use etendue_synth::gt::seen_through;
use etendue_synth::images::{LinearImage, read_exr_combined};
use etendue_synth::job::{
    Device, JobOutput, JobShot, JobTarget, OutputKind, RenderJob, RenderSettings, row_major,
};
use etendue_synth::ringgrid::RingPrint;
use etendue_synth::target_mesh::target_mesh;
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, facing_down, job, luminance, out_dir, reuse, root, table_light};
use nalgebra::{Isometry3, Point2, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::TargetCover;
use vision_calibration_dataset::TargetSpec;
use vision_calibration_detect::GrayImageView;
use vision_calibration_pipeline::dataset_runner::detect_target;

const SIZE: [u32; 2] = [720, 540];
const TABLE: (f64, f64) = (0.125, 0.35);
const COVER: (f64, f64) = (0.0016, 1.5);
const LOBE_RAD: f64 = 15.0 * std::f64::consts::PI / 180.0;
/// The board's width in the image (px).
const BOARD_PX: f64 = 610.0;
const WHITE_DN: f64 = 180.0;

fn board() -> TargetSpec {
    TargetSpec::ringgrid(0.008, 9, 10, 0.0048, 0.0032, 0.001152)
}

/// `(name, cover)`.
fn covers() -> [(&'static str, Option<CoverFinish>); 3] {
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
const POSES: [(&str, f64, f64); 4] = [
    ("h050", 0.05, 0.0),
    ("h175", 0.175, 0.0),
    ("h300", 0.3, 0.0),
    ("h175t24", 0.175, 24.0),
];

fn surface(finish: Option<CoverFinish>) -> SurfaceSpec {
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

fn pose(height: f64, tilt_deg: f64) -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::new(0.0, 0.0, height),
        UnitQuaternion::from_axis_angle(&Vector3::y_axis(), tilt_deg.to_radians()),
    ) * facing_down(Vector3::zeros())
}

fn canonical(height: f64, board_width: f64) -> CanonicalCamera {
    CanonicalCamera::pinhole(BOARD_PX * height / board_width, SIZE, PixelCentre::Integer)
}

/// Renders one job (all covers and poses) at `spp` and `seed` into its folder; the frames'
/// times (s) by capture, kept in `times.json` for a re-measurement.
fn render(spp: u32, seed: u32, print: &RingPrint) -> (std::path::PathBuf, Vec<(String, f64)>) {
    let dir = out_dir(&format!("g24_3_convergence/spp{spp}_seed{seed}"));
    let times_path = dir.join("times.json");
    if reuse(&dir) && times_path.is_file() {
        let times = serde_json::from_str(&std::fs::read_to_string(&times_path).unwrap()).unwrap();
        return (dir, times);
    }
    // The paper of a covered ring grid (`paper_margin_m`), for every cover alike.
    let layout = print.layout((0.5e-3 * print.pitch_mm).max(3.0 * COVER.0));
    let width = print.size_m()[0];
    let away = Isometry3::translation(0.0, 0.0, -10.0);
    let targets: Vec<JobTarget> = covers()
        .into_iter()
        .map(|(name, finish)| {
            JobTarget::from_mesh(name, name, target_mesh(&layout))
                .with_surface(&surface(finish))
                .unwrap()
        })
        .collect();
    let cameras = POSES
        .iter()
        .map(|&(name, h, _)| camera(name, &canonical(h, width)))
        .collect();
    let power = std::f64::consts::PI.powi(2) * (TABLE.1.powi(2) - TABLE.0.powi(2)); // L = 1
    let shot = |capture: String, cover: &str, (cam, h, tilt): (&str, f64, f64)| {
        let mut poses: std::collections::BTreeMap<String, [f64; 16]> = covers()
            .iter()
            .map(|&(name, _)| {
                let at = if name == cover { pose(h, tilt) } else { away };
                (name.to_owned(), row_major(&at))
            })
            .collect();
        poses.insert("table".into(), row_major(&Isometry3::identity()));
        for &(name, ..) in &POSES {
            poses.insert(name.into(), row_major(&Isometry3::identity()));
        }
        JobShot {
            capture: capture.clone(),
            sample: 0,
            poses,
            outputs: vec![JobOutput {
                camera: cam.into(),
                path: format!("exr/{capture}.exr"),
                kind: OutputKind::Image,
            }],
        }
    };
    // A warm-up frame first: the first frame's interval holds Blender's start and the scene's build.
    let mut shots = vec![shot("warmup".into(), "bare", POSES[2])];
    for (cover, _) in covers() {
        for p in POSES {
            shots.push(shot(format!("{cover}_{}", p.0), cover, p));
        }
    }
    let job: RenderJob = job(
        RenderSettings {
            samples: spp,
            seed,
            device: Device::Gpu,
            ambient: 0.0,
            ambient_color: [1.0; 3],
            clip: [0.001, 10.0],
            photometric: false,
            diffuse_bounces: None,
        },
        targets,
        vec![table_light("table", TABLE.0, TABLE.1, power)],
        cameras,
        shots,
    );
    let marks: Mutex<Vec<(Instant, String)>> = Mutex::new(Vec::new());
    let report = |p: Progress| {
        if let Progress::Log { line } = p
            && let Some(path) = line.strip_prefix("etendue: rendered exr/")
        {
            let capture = path.trim_end_matches(".exr").to_owned();
            marks.lock().unwrap().push((Instant::now(), capture));
        }
    };
    let blender = Blender::find(None, &[&root()]).unwrap();
    run_blender(&blender.exe, &job, &dir, &Control::new(&report, None)).unwrap();
    let marks = marks.into_inner().unwrap();
    let times: Vec<(String, f64)> = marks
        .windows(2)
        .map(|w| (w[1].1.clone(), (w[1].0 - w[0].0).as_secs_f64()))
        .collect();
    std::fs::write(&times_path, serde_json::to_string(&times).unwrap()).unwrap();
    (dir, times)
}

/// Where pixel `(i, j)`'s ray meets the pattern (target frame, m), and whether its mirror ray off
/// the top face (widened by the lobe) reaches the table.
fn trace(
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

/// The white and black patches' pixel indices.
fn patches(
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

fn lum(img: &LinearImage, k: usize) -> f64 {
    luminance(
        img,
        (k % SIZE[0] as usize) as i64,
        (k / SIZE[0] as usize) as i64,
    )
}

/// `√(mean((x₀ − x₁)²) / 2) / mean(x)` over `pixels`.
fn relative_noise(a: &LinearImage, b: &LinearImage, pixels: &[usize]) -> f64 {
    let n = pixels.len() as f64;
    let (mut d2, mut sum) = (0.0, 0.0);
    for &k in pixels {
        let (x, y) = (lum(a, k), lum(b, k));
        d2 += (x - y).powi(2);
        sum += 0.5 * (x + y);
    }
    (d2 / n / 2.0).sqrt() / (sum / n)
}

#[test]
#[ignore = "a characterisation: renders with Blender (local)"]
fn g24_3_a_covered_ring_grid_over_the_table_converges() {
    let board = board();
    let print = ring_print(&board).unwrap().unwrap();
    let layout = print.layout(0.0);
    let width = print.size_m()[0];
    let cover = TargetCover::new(COVER.0, COVER.1).unwrap();
    println!(
        "G24.3 convergence: table r {}–{} m, board {:.0} × {:.0} mm, {} markers, {}×{} px",
        TABLE.0,
        TABLE.1,
        print.size_m()[0] * 1e3,
        print.size_m()[1] * 1e3,
        layout.points.len(),
        SIZE[0],
        SIZE[1]
    );
    println!(
        "  {:<9} {:<8} {:>5} {:>8} {:>8} {:>6} {:>6} {:>9} {:>8} {:>6} {:>7}",
        "cover",
        "pose",
        "spp",
        "noise W",
        "noise B",
        "W px",
        "B px",
        "found",
        "RMS px",
        "sat %",
        "s/frame"
    );
    for spp in [64, 256, 1024] {
        let (dir0, times0) = render(spp, 0, &print);
        let (dir1, times1) = render(spp, 1, &print);
        for (name, finish) in covers() {
            let covered = finish.is_some();
            for (pose_name, h, tilt) in POSES {
                let capture = format!("{name}_{pose_name}");
                let model = canonical(h, width).model().unwrap();
                let world_se3_target = pose(h, tilt);
                let a = read_exr_combined(&dir0.join(format!("exr/{capture}.exr"))).unwrap();
                let b = read_exr_combined(&dir1.join(format!("exr/{capture}.exr"))).unwrap();
                let (white, black) = patches(&model, &world_se3_target, covered, &print, &layout);
                // (b): exposed to WHITE_DN on the white patch, detected.
                let white_mean =
                    white.iter().map(|&k| lum(&a, k)).sum::<f64>() / white.len() as f64;
                let scale = WHITE_DN / white_mean;
                let n_px = (SIZE[0] * SIZE[1]) as usize;
                let gray: Vec<u8> = (0..n_px)
                    .map(|k| (lum(&a, k) * scale).round().clamp(0.0, 255.0) as u8)
                    .collect();
                let saturated = gray.iter().filter(|&&v| v == 255).count() as f64 / n_px as f64;
                let features = detect_target(
                    GrayImageView::new(SIZE[0], SIZE[1], &gray).unwrap(),
                    &board,
                    None,
                )
                .unwrap();
                let eye = world_se3_target.inverse() * Point3::origin();
                let points = if covered {
                    seen_through(&cover, &eye, &layout.points).unwrap()
                } else {
                    layout.points.clone()
                };
                let pixels: Vec<Option<[f64; 2]>> = points
                    .iter()
                    .map(|p| {
                        model
                            .project_point_c(&(world_se3_target * p.xyz()).coords)
                            .map(|q| [q.x, q.y])
                            .filter(|q| {
                                q[0] >= 0.0
                                    && q[1] >= 0.0
                                    && q[0] <= f64::from(SIZE[0] - 1)
                                    && q[1] <= f64::from(SIZE[1] - 1)
                            })
                    })
                    .collect();
                let visible = pixels.iter().filter(|p| p.is_some()).count();
                let (mut sum2, mut n) = (0.0, 0);
                for f in &features {
                    let k = print.markers.iter().position(|m| {
                        (f64::from(m.xy_mm[0]) * 1e-3 - f.world_xyz[0]).abs() < 1e-9
                            && (f64::from(m.xy_mm[1]) * 1e-3 - f.world_xyz[1]).abs() < 1e-9
                    });
                    if let Some(want) = k.and_then(|k| pixels[k]) {
                        sum2 +=
                            (f.image_xy[0] - want[0]).powi(2) + (f.image_xy[1] - want[1]).powi(2);
                        n += 1;
                    }
                }
                let time = |times: &[(String, f64)]| {
                    times
                        .iter()
                        .find(|(c, _)| *c == capture)
                        .map(|t| t.1)
                        .unwrap_or(f64::NAN)
                };
                println!(
                    "  {:<9} {:<8} {:>5} {:>7.1}% {:>7.1}% {:>6} {:>6} {:>4}/{:<4} {:>8.3} {:>6.2} {:>7.2}",
                    name,
                    pose_name,
                    spp,
                    100.0 * relative_noise(&a, &b, &white),
                    100.0 * relative_noise(&a, &b, &black),
                    white.len(),
                    black.len(),
                    features.len(),
                    visible,
                    if n > 0 {
                        (sum2 / f64::from(n)).sqrt()
                    } else {
                        f64::NAN
                    },
                    100.0 * saturated,
                    0.5 * (time(&times0) + time(&times1)),
                );
            }
        }
    }
}
