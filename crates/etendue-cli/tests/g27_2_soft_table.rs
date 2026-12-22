//! Gate G27.2 (P27 step 3): the station's soft-edged light table (r 90–350 mm, the radiance
//! rising over 100 mm from each edge as a raised cosine, `LightShape::Annulus::edge_taper`) over a
//! white Lambertian plane facing down at h = 50, 175, 300 mm, seen by a camera on the axis looking
//! up: G24.1's set-up with the tapered table. The render's radiance `L_out = ρ/π · E` on the axis
//! and at a corner of a 209.66 × 157.25 mm target against
//! `etendue_core::radiometry::annulus_taper::tapered_annulus_irradiance`: within
//! [`G27_2_TOLERANCE`] at all six points (G24.1's tolerance).
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g27_2_soft_table -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;

use std::f64::consts::PI;

use etendue_core::radiometry::annulus::annulus_irradiance;
use etendue_core::radiometry::annulus_taper::{
    tapered_annulus_area, tapered_annulus_irradiance, tapered_annulus_radiance,
};
use etendue_scene::{AnnulusTaper, LightShape, SurfaceSpec, TargetGeometry};
use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{
    CoverLight, Device, JobLight, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings,
    row_major,
};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, facing_down, job, luminance, mean_se, out_dir, render, samples};
use nalgebra::{Isometry3, Point2, Vector3};

const G27_2_TOLERANCE: f64 = 0.02;

/// The station's table and its ramps.
const TABLE: [f64; 2] = [0.09, 0.35];
const TAPER: [f64; 2] = [0.1, 0.1];
/// The target and its corner.
const TARGET_M: [f64; 2] = [0.20966, 0.15725];
/// The pixels that see the plane within this of each probe point are averaged…
const PROBE_M: f64 = 0.006;
/// …and this far inside its edges.
const EDGE_M: f64 = 0.0015;

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g27_2_the_soft_edged_tables_irradiance() {
    let (a, b) = (TABLE[0], TABLE[1]);
    // Radiance 1 W/(m²·sr) on the untapered part: the power that gives it.
    let power = PI * tapered_annulus_area(a, b, TAPER);
    let radiance = tapered_annulus_radiance(power, a, b, TAPER);
    assert!((radiance - 1.0).abs() < 1e-14);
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
    let light = JobLight {
        id: "table".into(),
        frame: "table".into(),
        power_w: power,
        color: [1.0; 3],
        shape: LightShape::Annulus {
            inner_radius_m: a,
            outer_radius_m: b,
            edge_taper: Some(AnnulusTaper {
                inner_width_m: TAPER[0],
                outer_width_m: TAPER[1],
            }),
        },
        radiance: Some(radiance),
    };
    // The camera 20 mm below the table, looking up its axis (CV +Z along world +Z).
    let cam_z = -0.02;
    let canonical = CanonicalCamera::pinhole(320.0, [1024, 1024], PixelCentre::Integer);
    let model = canonical.model().unwrap();
    let heights: [f64; 3] = [0.05, 0.175, 0.3];
    let name = |h: f64| format!("h{:03}", (h * 1000.0).round() as u32);
    let shots = heights
        .iter()
        .map(|&h| JobShot {
            capture: name(h),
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
                path: format!("exr/{}.exr", name(h)),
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
        vec![light],
        vec![camera("cam", &canonical)],
        shots,
    );
    let dir = out_dir("g27_2");
    render(&job, &dir);

    println!(
        "G27.2: table r {a}–{b} m, ramps {} and {} m, L = 1 W/(m²·sr), plane ρ = {rho}, {spp} samples/px",
        TAPER[0], TAPER[1]
    );
    println!(
        "  {:>6} {:>7} {:>5} {:>11} {:>11} {:>9} {:>8}  {:>8}  hard edges",
        "h mm", "ρ mm", "px", "render", "analytic", "error", "SE", "E/(πL)"
    );
    let corner = [TARGET_M[0] / 2.0, TARGET_M[1] / 2.0];
    let mut worst = 0.0_f64;
    for &h in &heights {
        let img = read_exr_combined(&dir.join(format!("exr/{}.exr", name(h)))).unwrap();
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
                    expected.push(rho / PI * tapered_annulus_irradiance(1.0, a, b, TAPER, h, off));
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
                "  {:>6.0} {:>7.1} {:>5} {:>11.6} {:>11.6} {:>+8.3}% {:>7.3}%  {:>8.4}  {:.4}",
                h * 1e3,
                off * 1e3,
                rendered.len(),
                mean_r,
                mean_e,
                100.0 * err,
                100.0 * se / mean_e,
                tapered_annulus_irradiance(1.0, a, b, TAPER, h, off) / PI,
                annulus_irradiance(1.0, a, b, h, off) / PI
            );
        }
    }
    println!(
        "  worst {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G27_2_TOLERANCE,
        if worst <= G27_2_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G27_2_TOLERANCE, "{worst}");
}
