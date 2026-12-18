//! Gate G28.2 (P28 step 2): a rendered cell against the radiosity solve of the same box.
//!
//! An empty closed 1 × 1 × 1 m cell of wall reflectance ρ = 0.56, 0.90 and 0.95, lit by four
//! cove strips (`area` lights, 10 × 800 mm, 30 mm from each wall and 100 mm under the ceiling,
//! facing up, 6π W together, so that the mean wall radiance is ρ/(1 − ρ)). The scene is a
//! `SceneSpec`; the job takes its walls and bounce limit from it (`job_enclosures`,
//! `scene_diffuse_bounces`), the reference its box and strips (`etendue_synth::cell`).
//!
//! - **Walls**: from the centre of the cell a camera looks at the centre of each of the six
//!   faces; the pixels whose ray meets the wall within [`WALL_PROBE_M`] of the face's centre are
//!   compared, pixel by pixel, with the radiance of the patch the same ray meets in the solve.
//! - **Targets**: two 40 mm Lambertian cards (ρ = 0.9), one level and facing up, one upright
//!   facing +x, each seen square on from 0.3 m; `π L / ρ` of the card's image against the
//!   solve's irradiance at five points of it. A card is in the render and not in the solve: it
//!   is small, so that its two sides take 1e-3 of what the walls absorb at ρ = 0.95, and it is
//!   in the cell only for its own shot (it waits under the floor otherwise).
//!
//! Each within [`G28_2_TOLERANCE`]. Reported, not gated: every wall probe against the solve's
//! final gather at each pixel's wall point (`gathered_radiance`) as well; the wall just above a
//! strip, 10 to 90 mm over it (the solve's radiance is constant on a patch, the wall's is not);
//! the solve on half the patches;
//! and the render at ρ = 0.95 with fewer diffuse bounces than the job asks for.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g28_2_enclosure -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;

use std::collections::BTreeMap;
use std::f64::consts::PI;

use etendue_core::radiometry::radiosity::{Radiosity, Seen};
use etendue_scene::{
    EnclosureFaces, EnclosureSpec, FrameGraph, FrameRef, LightShape, LightSpec, SceneSpec,
    SurfaceSpec, TargetGeometry,
};
use etendue_synth::cell::solve_cell;
use etendue_synth::images::{LinearImage, read_exr_combined};
use etendue_synth::job::{
    Device, JobLight, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings, bounce_residual,
    job_enclosures, row_major, scene_diffuse_bounces,
};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, job, luminance, mean_se, out_dir, render, samples};
use nalgebra::{Isometry3, Point2, Point3, Translation3, UnitQuaternion, Vector3};

const G28_2_TOLERANCE: f64 = 0.03;

/// The cell's interior.
const SIZE: f64 = 1.0;
/// The strips' power together: mean wall radiance ρ/(1 − ρ).
const POWER_W: f64 = 6.0 * PI;
/// Patches along each axis in the reference.
const DIVISIONS: usize = 16;
/// The wall probes: pixels that see a wall within this of the probe point.
const WALL_PROBE_M: f64 = 0.12;
/// The cards: their side, reflectance, the radius of their probe.
const CARD_M: f64 = 0.04;
const CARD_RHO: f64 = 0.9;
const CARD_PROBE_M: f64 = 0.015;
/// The eye of the wall views.
const EYE: [f64; 3] = [0.0, 0.0, 0.5];

fn cell(rho: f64) -> SceneSpec {
    let mut scene = SceneSpec::new();
    scene.enclosures.push(EnclosureSpec {
        id: "cell".into(),
        parent: FrameRef::world(),
        parent_se3_self: Isometry3::identity(),
        size_m: [SIZE; 3],
        reflectance: rho,
        faces: EnclosureFaces::default(),
    });
    let at = 0.5 * SIZE - 0.03;
    for (id, x, y, size_m) in [
        ("strip_x_min", -at, 0.0, [0.01, 0.8]),
        ("strip_x_max", at, 0.0, [0.01, 0.8]),
        ("strip_y_min", 0.0, -at, [0.8, 0.01]),
        ("strip_y_max", 0.0, at, [0.8, 0.01]),
    ] {
        scene.lights.push(LightSpec {
            id: id.into(),
            parent: FrameRef::entity("cell"),
            parent_se3_self: Isometry3::translation(x, y, SIZE - 0.1),
            power_w: POWER_W / 4.0,
            color: [1.0; 3],
            shape: LightShape::Area { size_m },
        });
    }
    scene.validate().unwrap();
    scene
}

/// A CV camera at `eye` looking at `to`.
fn looking(eye: Point3<f64>, to: Point3<f64>) -> Isometry3<f64> {
    let forward = to - eye;
    let up = if forward.x.abs() + forward.y.abs() < 1e-9 {
        Vector3::y()
    } else {
        Vector3::z()
    };
    Isometry3::face_towards(&eye, &to, &up)
}

struct Probe {
    name: &'static str,
    gated: bool,
    /// The camera: `wide` or `tele`, and its pose.
    wide: bool,
    cam: Isometry3<f64>,
    /// A card's pose, for a target probe; a wall point otherwise.
    card: Option<Isometry3<f64>>,
    point: Point3<f64>,
    radius: f64,
}

fn cards() -> [(&'static str, Isometry3<f64>); 2] {
    [
        ("level", Isometry3::translation(0.25, 0.2, 0.3)),
        (
            "upright",
            Isometry3::from_parts(
                Translation3::new(-0.3, -0.25, 0.6),
                UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.5 * PI),
            ),
        ),
    ]
}

fn probes() -> Vec<Probe> {
    let eye = Point3::from(EYE);
    let h = 0.5 * SIZE;
    let wall = |name, gated, point: Point3<f64>, radius| Probe {
        name,
        gated,
        wide: true,
        cam: looking(eye, point),
        card: None,
        point,
        radius,
    };
    let mut out = vec![
        wall("x_min", true, Point3::new(-h, 0.0, h), WALL_PROBE_M),
        wall("x_max", true, Point3::new(h, 0.0, h), WALL_PROBE_M),
        wall("y_min", true, Point3::new(0.0, -h, h), WALL_PROBE_M),
        wall("y_max", true, Point3::new(0.0, h, h), WALL_PROBE_M),
        wall("floor", true, Point3::new(0.0, 0.0, 0.0), WALL_PROBE_M),
        wall("ceiling", true, Point3::new(0.0, 0.0, SIZE), WALL_PROBE_M),
        wall("over strip", false, Point3::new(h, 0.0, SIZE - 0.05), 0.04),
    ];
    for (name, pose) in cards() {
        let centre = pose * Point3::origin();
        out.push(Probe {
            name,
            gated: true,
            wide: false,
            cam: looking(pose * Point3::new(0.0, 0.0, 0.3), centre),
            card: Some(pose),
            point: centre,
            radius: CARD_PROBE_M,
        });
    }
    out
}

fn shot(scene: &SceneSpec, k: usize, probe: &Probe) -> JobShot {
    let graph = FrameGraph::build(scene, &[]).unwrap();
    let world = graph.resolve(|_, _| Isometry3::identity());
    let mut poses: BTreeMap<String, [f64; 16]> = graph
        .names()
        .zip(&world)
        .map(|(name, pose)| (name.to_owned(), row_major(pose)))
        .collect();
    // Only the card a shot reads is in the cell: the other waits outside (under the floor), so
    // that it takes none of the cell's light.
    for (id, pose) in cards() {
        let read = probe.card.is_some() && id == probe.name;
        let parked = Isometry3::translation(0.0, 0.0, -5.0);
        poses.insert(id.into(), row_major(if read { &pose } else { &parked }));
    }
    for id in ["wide", "tele"] {
        poses.insert(id.into(), row_major(&probe.cam));
    }
    JobShot {
        capture: format!("p{k}"),
        sample: 0,
        poses,
        outputs: vec![JobOutput {
            camera: if probe.wide { "wide" } else { "tele" }.into(),
            path: format!("exr/p{k}.exr"),
            kind: OutputKind::Image,
        }],
    }
}

/// The job of `scene` for `probes`, with the scene's own bounce limit or `bounces`.
fn cell_job(
    scene: &SceneSpec,
    probes: &[Probe],
    spp: u32,
    bounces: Option<u32>,
    cameras: [&CanonicalCamera; 2],
) -> etendue_synth::job::RenderJob {
    let card = SurfaceSpec {
        white_reflectance: CARD_RHO,
        black_reflectance: CARD_RHO,
        specular: None,
        cover: None,
    };
    let targets = cards()
        .iter()
        .map(|(id, _)| {
            let geometry = TargetGeometry::Rectangle {
                width: CARD_M,
                height: CARD_M,
            };
            JobTarget::new(id, id, &geometry)
                .unwrap()
                .with_surface(&card)
                .unwrap()
        })
        .collect();
    let lights = scene
        .lights
        .iter()
        .map(|l| JobLight {
            id: l.id.clone(),
            frame: l.id.clone(),
            power_w: l.power_w,
            color: l.color,
            shape: l.shape.clone(),
            radiance: None,
        })
        .collect();
    let settings = RenderSettings {
        samples: spp,
        seed: 0,
        device: Device::Gpu,
        clip: [0.001, 10.0],
        photometric: true,
        diffuse_bounces: bounces.or(scene_diffuse_bounces(scene)),
        ..RenderSettings::default()
    }
    .lit_by(scene, None);
    let mut job = job(
        settings,
        targets,
        lights,
        vec![camera("wide", cameras[0]), camera("tele", cameras[1])],
        probes
            .iter()
            .enumerate()
            .map(|(k, p)| shot(scene, k, p))
            .collect(),
    );
    job.enclosures = job_enclosures(scene);
    job
}

struct Reading {
    pixels: usize,
    rendered: f64,
    reference: f64,
    /// A wall probe: the mean of the solve's final gather at each pixel's wall point.
    gathered: Option<f64>,
    se: f64,
}

impl Reading {
    fn error(&self) -> f64 {
        self.rendered / self.reference - 1.0
    }
}

/// `probe` in `img` against `solved` (the cell's frame is the world's).
fn read(
    probe: &Probe,
    img: &LinearImage,
    canonical: &CanonicalCamera,
    solved: &Radiosity,
) -> Reading {
    let model = canonical.model().unwrap();
    let eye = probe.cam * Point3::origin();
    // A card's irradiance: the solve at its centre and at four points 10 mm from it.
    let card_reference = probe.card.map(|pose| {
        let normal = pose * Vector3::z();
        let offsets = [
            [0.0, 0.0],
            [0.01, 0.0],
            [-0.01, 0.0],
            [0.0, 0.01],
            [0.0, -0.01],
        ];
        offsets
            .iter()
            .map(|o| {
                solved
                    .irradiance(&(pose * Point3::new(o[0], o[1], 0.0)), &normal)
                    .total()
            })
            .sum::<f64>()
            / 5.0
    });
    let (mut rendered, mut residual, mut reference) = (Vec::new(), Vec::new(), Vec::new());
    let mut gathered = Vec::new();
    for j in 0..i64::from(img.height) {
        for i in 0..i64::from(img.width) {
            let ray = probe.cam
                * model
                    .backproject_pixel(&Point2::new(i as f64, j as f64))
                    .direction;
            let value = luminance(img, i, j);
            let expected = match (probe.card, card_reference) {
                (Some(pose), Some(e)) => {
                    // Where the ray meets the card's plane, in the card's frame.
                    let (o, d) = (pose.inverse() * eye, pose.inverse() * ray);
                    let p = o - d * (o.z / d.z);
                    if p.x.hypot(p.y) > probe.radius {
                        continue;
                    }
                    CARD_RHO * e / PI
                }
                _ => match solved.seen(&eye, &ray) {
                    Some(Seen::Wall { patch, radiance }) => {
                        // The wall point: on the patch's face, along the ray.
                        let face = solved.patch(patch).face;
                        let axis = face.axis();
                        let plane = if axis == 2 {
                            if face.is_max() { SIZE } else { 0.0 }
                        } else if face.is_max() {
                            0.5 * SIZE
                        } else {
                            -0.5 * SIZE
                        };
                        let hit = eye + ray * ((plane - eye[axis]) / ray[axis]);
                        if (hit - probe.point).norm() > probe.radius {
                            continue;
                        }
                        gathered.push(solved.gathered_radiance(face, &hit));
                        radiance
                    }
                    _ => continue,
                },
            };
            rendered.push(value);
            reference.push(expected);
            residual.push(value - expected);
        }
    }
    let (mean_r, _) = mean_se(&rendered);
    let (mean_e, _) = mean_se(&reference);
    let (_, se) = mean_se(&residual);
    Reading {
        pixels: rendered.len(),
        rendered: mean_r,
        reference: mean_e,
        gathered: (!gathered.is_empty()).then(|| mean_se(&gathered).0),
        se: se / mean_e,
    }
}

fn solve(scene: &SceneSpec, divisions: usize) -> Radiosity {
    let identity = |_: &str| Some(Isometry3::identity());
    // Every frame of this scene is the cell's or hangs in it unturned: resolve them properly.
    let graph = FrameGraph::build(scene, &[]).unwrap();
    let world = graph.resolve(|_, _| Isometry3::identity());
    let pose = |name: &str| graph.index_of(name).map(|i| world[i]).or(identity(name));
    let cell = solve_cell(scene, "cell", pose, [divisions; 3]).unwrap();
    assert!(cell.left_out.is_empty());
    cell.radiosity
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g28_2_a_rendered_cell_against_its_radiosity() {
    let spp = samples(1024);
    let wide = CanonicalCamera::pinhole(160.0, [160, 160], PixelCentre::Integer);
    let tele = CanonicalCamera::pinhole(800.0, [160, 160], PixelCentre::Integer);
    let probes = probes();
    println!(
        "G28.2: a closed {SIZE} m cell, four cove strips ({POWER_W:.3} W), {spp} samples/px, \
         reference on {DIVISIONS}³ patches"
    );
    let mut worst = 0.0_f64;
    for rho in [0.56, 0.90, 0.95] {
        let scene = cell(rho);
        let bounces = scene_diffuse_bounces(&scene).unwrap();
        let job = cell_job(&scene, &probes, spp, None, [&wide, &tele]);
        let dir = out_dir(&format!("g28_2/rho{:02}", (rho * 100.0_f64).round() as u32));
        let started = std::time::Instant::now();
        render(&job, &dir);
        let seconds = started.elapsed().as_secs_f64();
        let (solved, coarse) = (solve(&scene, DIVISIONS), solve(&scene, DIVISIONS / 2));
        println!(
            "ρ = {rho}: {bounces} diffuse bounces (residual {:.1e}), rendered in {seconds:.0} s; \
             solve: {} sweeps, bound {:.1e}, direct light {:+.2e} of the power, mean wall \
             radiance {:.5} (cavity {:.5})",
            bounce_residual(rho, bounces),
            solved.iterations(),
            solved.error_bound(),
            solved.direct_balance(),
            solved.mean_radiance(),
            rho / (1.0 - rho),
        );
        println!(
            "  {:<11} {:>5} {:>10} {:>10} {:>9} {:>8} {:>9} {:>10} {:>9}",
            "probe", "px", "render", "reference", "error", "SE", "8³ − 16³", "gathered", "error"
        );
        for (k, probe) in probes.iter().enumerate() {
            let img = read_exr_combined(&dir.join(format!("exr/p{k}.exr"))).unwrap();
            let canonical = if probe.wide { &wide } else { &tele };
            let r = read(probe, &img, canonical, &solved);
            let half = read(probe, &img, canonical, &coarse);
            if probe.gated {
                worst = worst.max(r.error().abs());
            }
            // A card reads irradiance: π L / ρ.
            let scale = if probe.card.is_some() {
                PI / CARD_RHO
            } else {
                1.0
            };
            println!(
                "  {:<11} {:>5} {:>10.5} {:>10.5} {:>+8.3}% {:>7.3}% {:>+8.3}% {:>21}{}",
                probe.name,
                r.pixels,
                scale * r.rendered,
                scale * r.reference,
                100.0 * r.error(),
                100.0 * r.se,
                100.0 * (half.reference / r.reference - 1.0),
                r.gathered.map_or(String::new(), |g| format!(
                    "{g:>10.5} {:>+8.3}%",
                    100.0 * (r.rendered / g - 1.0)
                )),
                if probe.gated { "" } else { "  (reported)" }
            );
        }
    }

    // The bounce limit: the x_max wall at ρ = 0.95 with fewer diffuse bounces than the job asks.
    let rho = 0.95;
    let scene = cell(rho);
    let solved = solve(&scene, DIVISIONS);
    let asked = scene_diffuse_bounces(&scene).unwrap();
    println!("bounce limit at ρ = {rho} (the x_max wall; the job asks for {asked}):");
    println!(
        "  {:>7} {:>10} {:>10} {:>10} {:>8} {:>12}",
        "bounces", "render", "reference", "ratio", "SE", "1 − ρ^(N+1)"
    );
    for n in [4, 8, 16, 32, 64, 128, asked] {
        let job = cell_job(&scene, &probes[1..2], spp, Some(n), [&wide, &tele]);
        let dir = out_dir(&format!("g28_2/bounces{n:04}"));
        render(&job, &dir);
        let img = read_exr_combined(&dir.join("exr/p0.exr")).unwrap();
        let r = read(&probes[1], &img, &wide, &solved);
        println!(
            "  {:>7} {:>10.5} {:>10.5} {:>10.4} {:>7.3}% {:>12.4}",
            n,
            r.rendered,
            r.reference,
            r.rendered / r.reference,
            100.0 * r.se,
            1.0 - bounce_residual(rho, n)
        );
    }
    println!(
        "  worst gated error {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G28_2_TOLERANCE,
        if worst <= G28_2_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G28_2_TOLERANCE, "{worst}");
}
