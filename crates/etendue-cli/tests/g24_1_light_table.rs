//! Gate G24.1 (P24c): the annular light table (r 125–350 mm, z = 0, emitting +Z) over a white
//! Lambertian plane facing down at h = 50, 175, 300 mm, seen by a camera on the axis looking up.
//! The render's radiance `L_out = ρ/π · E` on the axis and at a corner of a 209.66 × 157.25 mm
//! target (ρ = 131 mm off axis) against the closed forms of `etendue_core::radiometry::annulus`:
//! within [`G24_1_TOLERANCE`] at all six points. The table is an emitter with a black surface:
//! what the plane reflects back onto it is absorbed.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g24_1_light_table -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;

use etendue_core::radiometry::annulus::annulus_irradiance;
use etendue_scene::{SurfaceSpec, TargetGeometry};
use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{
    CoverLight, Device, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings, row_major,
};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, facing_down, job, luminance, mean_se, out_dir, render, samples, table_light};
use nalgebra::{Isometry3, Point2, Vector3};

const G24_1_TOLERANCE: f64 = 0.02;

/// The light table.
const TABLE: [f64; 2] = [0.125, 0.350];
/// The target and its corner.
const TARGET_M: [f64; 2] = [0.20966, 0.15725];
/// The pixels that see the plane within this of each probe point are averaged…
const PROBE_M: f64 = 0.006;
/// …and this far inside its edges.
const EDGE_M: f64 = 0.0015;

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g24_1_the_light_tables_irradiance() {
    let (a, b) = (TABLE[0], TABLE[1]);
    // Radiance 1 W/(m²·sr): the power that gives it.
    let power = std::f64::consts::PI * std::f64::consts::PI * (b * b - a * a);
    let rho = 0.9;
    let plane = SurfaceSpec {
        white_reflectance: rho,
        black_reflectance: rho,
        specular: None,
        cover: None,
    };
    let target = JobTarget::new(
        "plane",
        "plane",
        &TargetGeometry::Rectangle {
            width: TARGET_M[0],
            height: TARGET_M[1],
        },
    )
    .unwrap()
    .with_surface(&plane)
    .unwrap();
    // The camera 20 mm below the table, looking up its axis (CV +Z along world +Z).
    let cam_z = -0.02;
    let canonical = CanonicalCamera::pinhole(320.0, [1024, 1024], PixelCentre::Integer);
    let model = canonical.model().unwrap();
    let heights: [f64; 3] = [0.05, 0.175, 0.3];
    let shots = heights
        .iter()
        .map(|&h| JobShot {
            capture: format!("h{:03}", (h * 1000.0).round() as u32),
            sample: 0,
            poses: [
                ("table".to_owned(), row_major(&Isometry3::identity())),
                (
                    "plane".to_owned(),
                    row_major(&facing_down(Vector3::new(0.0, 0.0, h))),
                ),
                (
                    "cam".to_owned(),
                    row_major(&Isometry3::translation(0.0, 0.0, cam_z)),
                ),
            ]
            .into(),
            outputs: vec![JobOutput {
                camera: "cam".into(),
                path: format!("exr/h{:03}.exr", (h * 1000.0).round() as u32),
                kind: OutputKind::Image,
            }],
        })
        .collect();
    let spp = samples(1024);
    let job = job(
        RenderSettings {
            samples: spp,
            seed: 0,
            device: Device::Gpu,
            ambient: 0.0,
            ambient_color: [1.0; 3],
            clip: [0.001, 10.0],
            photometric: false,
            diffuse_bounces: None,
            cover_light: CoverLight::NextEvent,
            enclosure_light: etendue_synth::job::EnclosureLight::FinalGather,
            light_groups: false,
        },
        vec![target],
        vec![table_light("table", a, b, power)],
        vec![camera("cam", &canonical)],
        shots,
    );
    let dir = out_dir("g24_1");
    render(&job, &dir);

    println!("G24.1: table r {a}–{b} m, L = 1 W/(m²·sr), plane ρ = {rho}, {spp} samples/px");
    println!(
        "  {:>6} {:>7} {:>5} {:>11} {:>11} {:>9} {:>8}  E/(πL) at the mean ρ",
        "h mm", "ρ mm", "px", "render", "closed", "error", "SE"
    );
    let corner = [TARGET_M[0] / 2.0, TARGET_M[1] / 2.0];
    let mut worst = 0.0_f64;
    for &h in &heights {
        let img =
            read_exr_combined(&dir.join(format!("exr/h{:03}.exr", (h * 1000.0).round() as u32)))
                .unwrap();
        // Every pixel whose ray meets the plane within PROBE_M of the axis, or of the corner and
        // at least EDGE_M inside the plane's edges (a pixel's filter reaches about a pixel, 1 mm
        // at 300 mm, beyond its centre).
        for at in [[0.0, 0.0], corner] {
            let centre = model
                .project_point_c(&Vector3::new(at[0], at[1], h - cam_z))
                .unwrap();
            let (ci, cj) = (centre.x.round() as i64, centre.y.round() as i64);
            let (mut rendered, mut expected, mut offsets) = (Vec::new(), Vec::new(), Vec::new());
            for j in cj - 40..=cj + 40 {
                for i in ci - 40..=ci + 40 {
                    // Where the pixel centre's ray meets the plane.
                    let ray = model
                        .backproject_pixel(&Point2::new(i as f64, j as f64))
                        .direction;
                    let p = ray * ((h - cam_z) / ray.z);
                    let inside = p.x.abs() <= corner[0] - EDGE_M && p.y.abs() <= corner[1] - EDGE_M;
                    if !inside || (p.x - at[0]).hypot(p.y - at[1]) > PROBE_M {
                        continue;
                    }
                    rendered.push(luminance(&img, i, j));
                    let off = p.x.hypot(p.y);
                    offsets.push(off);
                    expected
                        .push(rho / std::f64::consts::PI * annulus_irradiance(1.0, a, b, h, off));
                }
            }
            let residual: Vec<f64> = rendered.iter().zip(&expected).map(|(r, e)| r - e).collect();
            let (mean_r, _) = mean_se(&rendered);
            let (mean_e, _) = mean_se(&expected);
            let (_, se) = mean_se(&residual);
            let err = mean_r / mean_e - 1.0;
            worst = worst.max(err.abs());
            let off = offsets.iter().sum::<f64>() / offsets.len() as f64;
            println!(
                "  {:>6.0} {:>7.1} {:>5} {:>11.6} {:>11.6} {:>+8.3}% {:>7.3}%  {:.4}",
                h * 1e3,
                off * 1e3,
                rendered.len(),
                mean_r,
                mean_e,
                100.0 * err,
                100.0 * se / mean_e,
                annulus_irradiance(1.0, a, b, h, off) / std::f64::consts::PI
            );
        }
    }
    println!(
        "  worst {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G24_1_TOLERANCE,
        if worst <= G24_1_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G24_1_TOLERANCE, "{worst}");
}
