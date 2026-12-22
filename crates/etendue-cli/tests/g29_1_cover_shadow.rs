//! G29.1 (P29 step 1a): a covered pattern lit by next-event estimation through its cover
//! (`CoverLight::NextEvent`, the default) against the converged caustic render
//! (`CoverLight::Caustic`, the unbiased reference).
//!
//! The set-up is G24.3's (`g24/ring_cell.rs`): the coded ring grid at h = 175 mm, level and
//! tilted 24°, under the clear 1.6 mm cover of n = 1.5 and under its 15° anti-glare variant,
//! lit by the 125–350 mm light table (radiance 1, no ambient) or by a uniform ambient world
//! (radiance 1, no light). Each is rendered with next-event estimation at 256 samples per pixel
//! and along the caustic paths at 4096, both at two seeds; the bare board at 256 for the noise.
//!
//! - **Levels:** the mean of the white and of the black patch (`ring_cell::patches`), each the
//!   mean of the two seeds, next-event over caustic. Gate: within 1 % for the clear cover, both
//!   lights, both poses; the anti-glare cover is reported. The reference's own standard error
//!   is half the difference of its two seeds' means.
//! - **Noise:** the relative noise per pixel, `√(mean((x₀ − x₁)²) / 2) / mean(x)`, over the same
//!   patches.
//! - **Time:** per 720 × 540 frame, the interval between two frames' completion in one Blender
//!   run (Metal), after a warm-up frame.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g29_1_cover_shadow -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` measures the EXRs of an earlier run; `ETENDUE_G29_REF_SAMPLES` and
//! `ETENDUE_G29_SAMPLES` override the 4096 and 256 samples.

mod g24;

use std::collections::BTreeMap;

use etendue_cli::prints::ring_print;
use etendue_synth::images::{LinearImage, read_exr_combined};
use etendue_synth::job::{
    CoverLight, Device, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings, row_major,
};
use etendue_synth::ringgrid::RingPrint;
use etendue_synth::target_mesh::target_mesh;
use g24::ring_cell::{
    POSES, TABLE, canonical, covers, mean, paper_layout, patches, pose, relative_noise, surface,
};
use g24::{camera, frame_time, job, out_dir, render_timed, table_light};
use nalgebra::Isometry3;

/// The gate: next-event levels within this share of the caustic reference's.
const GATE: f64 = 0.01;
const LIGHTS: [&str; 2] = ["table", "ambient"];

fn samples(var: &str, default: u32) -> u32 {
    std::env::var(var)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// h175 and h175t24.
fn poses() -> [(&'static str, f64, f64); 2] {
    [POSES[1], POSES[3]]
}

fn mode_name(mode: CoverLight) -> &'static str {
    match mode {
        CoverLight::NextEvent => "next_event",
        CoverLight::Caustic => "caustic",
    }
}

/// Renders the covers (and, with next-event estimation, the bare board) at both poses under
/// `light`; the folder and the frames' times.
fn render(
    light: &str,
    mode: CoverLight,
    spp: u32,
    seed: u32,
    print: &RingPrint,
) -> (std::path::PathBuf, Vec<(String, f64)>) {
    let dir = out_dir(&format!(
        "g29_1/{light}_{}_spp{spp}_seed{seed}",
        mode_name(mode)
    ));
    let layout = paper_layout(print);
    let width = print.size_m()[0];
    let away = Isometry3::translation(0.0, 0.0, -10.0);
    let drawn: Vec<_> = covers()
        .into_iter()
        .filter(|(_, finish)| finish.is_some() || mode == CoverLight::NextEvent)
        .collect();
    let targets: Vec<JobTarget> = drawn
        .iter()
        .map(|(name, finish)| {
            JobTarget::from_mesh(name, name, target_mesh(&layout))
                .with_surface(&surface(finish.clone()))
                .unwrap()
        })
        .collect();
    let cameras = poses()
        .iter()
        .map(|&(name, h, _)| camera(name, &canonical(h, width)))
        .collect();
    let lights = if light == "table" {
        let power = std::f64::consts::PI.powi(2) * (TABLE.1.powi(2) - TABLE.0.powi(2)); // L = 1
        vec![table_light("table", TABLE.0, TABLE.1, power)]
    } else {
        vec![]
    };
    let shot = |capture: String, cover: &str, (cam, h, tilt): (&str, f64, f64)| {
        let mut poses: BTreeMap<String, [f64; 16]> = drawn
            .iter()
            .map(|&(name, _)| {
                let at = if name == cover { pose(h, tilt) } else { away };
                (name.to_owned(), row_major(&at))
            })
            .collect();
        if light == "table" {
            poses.insert("table".into(), row_major(&Isometry3::identity()));
        }
        for (name, ..) in self::poses() {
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
    let mut shots = vec![shot("warmup".into(), "clear", poses()[0])];
    for &(cover, _) in &drawn {
        for p in poses() {
            shots.push(shot(format!("{cover}_{}", p.0), cover, p));
        }
    }
    let job = job(
        RenderSettings {
            samples: spp,
            seed,
            device: Device::Gpu,
            ambient: if light == "ambient" { 1.0 } else { 0.0 },
            ambient_color: [1.0; 3],
            clip: [0.001, 10.0],
            photometric: true,
            diffuse_bounces: None,
            cover_light: mode,
            enclosure_light: etendue_synth::job::EnclosureLight::FinalGather,
            light_groups: false,
        },
        targets,
        lights,
        cameras,
        shots,
    );
    let times = render_timed(&job, &dir);
    (dir, times)
}

/// Two seeds of one set-up.
struct Pair {
    images: [LinearImage; 2],
    seconds: f64,
}

impl Pair {
    fn read(runs: &[(std::path::PathBuf, Vec<(String, f64)>); 2], capture: &str) -> Self {
        let image =
            |k: usize| read_exr_combined(&runs[k].0.join(format!("exr/{capture}.exr"))).unwrap();
        Self {
            images: [image(0), image(1)],
            seconds: 0.5 * (frame_time(&runs[0].1, capture) + frame_time(&runs[1].1, capture)),
        }
    }

    /// The mean of both seeds over `pixels`, and its standard error (half their difference).
    fn level(&self, pixels: &[usize]) -> (f64, f64) {
        let (a, b) = (mean(&self.images[0], pixels), mean(&self.images[1], pixels));
        (0.5 * (a + b), 0.5 * (a - b).abs())
    }

    fn noise(&self, pixels: &[usize]) -> f64 {
        relative_noise(&self.images[0], &self.images[1], pixels)
    }
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g29_1_next_event_through_the_cover_matches_the_caustic_render() {
    let print = ring_print(&g24::ring_cell::board()).unwrap().unwrap();
    let layout = print.layout(0.0);
    let width = print.size_m()[0];
    let (spp, ref_spp) = (
        samples("ETENDUE_G29_SAMPLES", 256),
        samples("ETENDUE_G29_REF_SAMPLES", 4096),
    );
    println!(
        "G29.1: next-event estimation at {spp} samples/px against the caustic render at {ref_spp}"
    );
    println!(
        "  {:<7} {:<9} {:<8} {:>10} {:>10} {:>8} {:>8}  {:>10} {:>10} {:>8} {:>8}  {:>7} {:>7} {:>7} {:>7}",
        "light",
        "cover",
        "pose",
        "W caustic",
        "W next-ev",
        "diff",
        "ref SE",
        "B caustic",
        "B next-ev",
        "diff",
        "ref SE",
        "noise W",
        "noise B",
        "s/frame",
        "ref s"
    );
    let mut worst: f64 = 0.0;
    for light in LIGHTS {
        let test = [0, 1].map(|seed| render(light, CoverLight::NextEvent, spp, seed, &print));
        let reference =
            [0, 1].map(|seed| render(light, CoverLight::Caustic, ref_spp, seed, &print));
        for (cover, finish) in covers() {
            for (pose_name, h, tilt) in poses() {
                let capture = format!("{cover}_{pose_name}");
                let model = canonical(h, width).model().unwrap();
                let (white, black) =
                    patches(&model, &pose(h, tilt), finish.is_some(), &print, &layout);
                let new = Pair::read(&test, &capture);
                if finish.is_none() {
                    println!(
                        "  {:<7} {:<9} {:<8} {:>10} {:>10} {:>8} {:>8}  {:>10} {:>10} {:>8} {:>8}  {:>6.2}% {:>6.2}% {:>7.2}",
                        light,
                        cover,
                        pose_name,
                        "",
                        format!("{:.6}", new.level(&white).0),
                        "",
                        "",
                        "",
                        format!("{:.6}", new.level(&black).0),
                        "",
                        "",
                        100.0 * new.noise(&white),
                        100.0 * new.noise(&black),
                        new.seconds,
                    );
                    continue;
                }
                let old = Pair::read(&reference, &capture);
                let ((w0, w0_se), (w1, _)) = (old.level(&white), new.level(&white));
                let ((b0, b0_se), (b1, _)) = (old.level(&black), new.level(&black));
                let (dw, db) = (w1 / w0 - 1.0, b1 / b0 - 1.0);
                if matches!(finish, Some(etendue_scene::CoverFinish::Clear)) {
                    worst = worst.max(dw.abs()).max(db.abs());
                }
                println!(
                    "  {:<7} {:<9} {:<8} {:>10.6} {:>10.6} {:>+7.2}% {:>7.3}%  {:>10.6} {:>10.6} {:>+7.2}% {:>7.3}%  {:>6.2}% {:>6.2}% {:>7.2} {:>7.1}",
                    light,
                    cover,
                    pose_name,
                    w0,
                    w1,
                    100.0 * dw,
                    100.0 * w0_se / w0,
                    b0,
                    b1,
                    100.0 * db,
                    100.0 * b0_se / b0,
                    100.0 * new.noise(&white),
                    100.0 * new.noise(&black),
                    new.seconds,
                    old.seconds,
                );
            }
        }
    }
    let pass = worst <= GATE;
    println!(
        "  worst level difference, clear cover: {:.2}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * GATE,
        if pass { "PASS" } else { "FAIL" }
    );
    assert!(pass, "G29.1 failed: {:.2}%", 100.0 * worst);
}
