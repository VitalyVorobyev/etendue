//! G24.3's characterisation (no gate): how fast a covered ring grid over the light table
//! converges in Cycles.
//!
//! The set-up is `g24/ring_cell.rs`'s. The board is rendered bare, under a clear 1.6 mm cover
//! of n = 1.5, and under the same cover with a 15° anti-glare finish, at 64, 256 and 1024 samples
//! per pixel, the cover lit along its caustic paths only (`CoverLight::Caustic`, the path this
//! record measured; G29.1 measures the default). Each is rendered at two seeds. Measured per
//! case:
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

use etendue_cli::prints::ring_print;
use etendue_synth::gt::seen_through;
use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{
    CoverLight, Device, JobOutput, JobShot, JobTarget, OutputKind, RenderJob, RenderSettings,
    row_major,
};
use etendue_synth::ringgrid::RingPrint;
use etendue_synth::target_mesh::target_mesh;
use g24::ring_cell::{
    COVER, POSES, SIZE, TABLE, board, canonical, covers, lum, paper_layout, patches, pose,
    relative_noise, surface,
};
use g24::{camera, frame_time, job, out_dir, render_timed, table_light};
use nalgebra::{Isometry3, Point3};
use vision_calibration_core::TargetCover;
use vision_calibration_detect::GrayImageView;
use vision_calibration_pipeline::dataset_runner::detect_target;

const WHITE_DN: f64 = 180.0;

/// Renders one job (all covers and poses) at `spp` and `seed` into its folder; the frames'
/// times (s) by capture, kept in `times.json` for a re-measurement.
fn render(spp: u32, seed: u32, print: &RingPrint) -> (std::path::PathBuf, Vec<(String, f64)>) {
    let dir = out_dir(&format!("g24_3_convergence/spp{spp}_seed{seed}"));
    let layout = paper_layout(print);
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
            cover_light: CoverLight::Caustic,
            enclosure_light: etendue_synth::job::EnclosureLight::FinalGather,
            light_groups: false,
        },
        targets,
        vec![table_light("table", TABLE.0, TABLE.1, power)],
        cameras,
        shots,
    );
    let times = render_timed(&job, &dir);
    (dir, times)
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
                    0.5 * (frame_time(&times0, &capture) + frame_time(&times1, &capture)),
                );
            }
        }
    }
}
