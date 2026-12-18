//! Gate G28.1 (P28 step 1): the scene's ambient light, rendered.
//!
//! A scene with an `ambient` of radiance `L` (a colour `c`), no lights, rendered photometrically
//! (`RenderSettings::lit_by`: the world takes the scene's ambient), seen from 0.6 m above three
//! patches in the `z = 0` plane:
//!
//! - **(a)** a bare Lambertian patch of reflectance ρ = 0.5 images at the radiance `ρ·c·L`, each
//!   channel, within [`G28_1_TOLERANCE`]. It sees the whole upper hemisphere: `E = πL`.
//! - **(b)** a patch of reflectance 0 under a clear 1.6 mm cover (n = 1.52) images at the veil
//!   `R(θ)·c·L`, `R` Fresnel's at the pixel's incidence (`R(0) = ((n − 1)/(n + 1))² = 0.0426`),
//!   within the tolerance. Nothing else reaches the camera: the cover is a slab open below, so
//!   its pattern closes it in optical contact and the light that crosses the top face is
//!   absorbed (G24.3 (ii)): one air–glass interface, no inter-reflection to derive away. The
//!   veil is separated from everything else by the patch's black pattern, not by subtraction.
//!
//! Reported, not gated: **(c)** a covered patch of reflectance 0.2 against the criterion's
//! `PrintTransfer` (`ρ·L·f(ρ, θ) + R(θ)·L`, Saunderson's correction of a print under glass), the
//! model `etendue_core::radiometry::mirror` applies to the ambient light.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g28_1_ambient -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;

use etendue_core::radiometry::mirror::fresnel::{PrintTransfer, reflectance};
use etendue_scene::{AmbientSpec, CoverFinish, CoverSpec, SceneSpec, SurfaceSpec, TargetGeometry};
use etendue_synth::images::{LinearImage, read_exr_combined};
use etendue_synth::job::{
    Device, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings, row_major,
};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, facing_down, job, mean_se, out_dir, render, samples};
use nalgebra::{Isometry3, Point2, Vector3};

const G28_1_TOLERANCE: f64 = 0.02;

const INDEX: f64 = 1.52;
/// The camera's height above the patches.
const HEIGHT: f64 = 0.6;
/// The patches' centres on the x axis, and their side.
const CENTRES: [f64; 3] = [-0.25, 0.0, 0.25];
const SIDE: f64 = 0.2;
/// Pixels that see the plane within this of a patch's centre are averaged…
const PROBE_M: f64 = 0.06;
/// …and this far inside its edges.
const EDGE_M: f64 = 0.004;

fn patch(id: &str, x: f64, surface: &SurfaceSpec) -> JobTarget {
    let _ = x;
    JobTarget::new(
        id,
        id,
        &TargetGeometry::Rectangle {
            width: SIDE,
            height: SIDE,
        },
    )
    .unwrap()
    .with_surface(surface)
    .unwrap()
}

fn surface(rho: f64, cover: bool) -> SurfaceSpec {
    SurfaceSpec {
        white_reflectance: rho,
        black_reflectance: rho,
        specular: None,
        cover: cover.then_some(CoverSpec {
            thickness_m: 0.0016,
            refractive_index: INDEX,
            finish: CoverFinish::Clear,
            laser_scatter: None,
        }),
    }
}

/// The mean of channel `c` over the pixels, and its standard error.
fn channel(img: &LinearImage, pixels: &[(i64, i64)], c: usize) -> (f64, f64) {
    let v: Vec<f64> = pixels
        .iter()
        .map(|&(i, j)| f64::from(img.rgb[3 * (j as usize * img.width as usize + i as usize) + c]))
        .collect();
    mean_se(&v)
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g28_1_the_ambient_light_in_the_render() {
    let (radiance, colour) = (0.5, [1.0, 0.5, 0.25]);
    let rho = 0.5;
    let rho_c = 0.2;
    let mut scene = SceneSpec::new();
    scene.ambient = Some(AmbientSpec {
        radiance,
        color: colour,
    });
    scene.validate().unwrap();
    let spp = samples(512);
    let settings = RenderSettings {
        samples: spp,
        seed: 0,
        device: Device::Gpu,
        clip: [0.001, 10.0],
        photometric: true,
        ..RenderSettings::default()
    }
    .lit_by(&scene, None);
    assert_eq!(
        (settings.ambient, settings.ambient_color),
        (radiance, colour)
    );
    let targets = vec![
        patch("lambert", CENTRES[0], &surface(rho, false)),
        patch("veil", CENTRES[1], &surface(0.0, true)),
        patch("covered", CENTRES[2], &surface(rho_c, true)),
    ];
    let canonical = CanonicalCamera::pinhole(700.0, [1024, 1024], PixelCentre::Integer);
    let model = canonical.model().unwrap();
    let cam_pose = facing_down(Vector3::new(0.0, 0.0, HEIGHT));
    let mut poses: std::collections::BTreeMap<String, _> = ["lambert", "veil", "covered"]
        .iter()
        .zip(CENTRES)
        .map(|(id, x)| {
            (
                (*id).to_owned(),
                row_major(&Isometry3::translation(x, 0.0, 0.0)),
            )
        })
        .collect();
    poses.insert("cam".to_owned(), row_major(&cam_pose));
    let job = job(
        settings,
        targets,
        vec![],
        vec![camera("cam", &canonical)],
        vec![JobShot {
            capture: "a".into(),
            sample: 0,
            poses,
            outputs: vec![JobOutput {
                camera: "cam".into(),
                path: "exr/a.exr".into(),
                kind: OutputKind::Image,
            }],
        }],
    );
    let dir = out_dir("g28_1");
    render(&job, &dir);
    let img = read_exr_combined(&dir.join("exr/a.exr")).unwrap();

    println!("G28.1: ambient L = {radiance} W/(m²·sr), colour {colour:?}, {spp} samples/px");
    println!(
        "  {:<8} {:>3} {:>5} {:>10} {:>10} {:>9} {:>8}",
        "patch", "ch", "px", "render", "expected", "error", "SE"
    );
    let transfer = PrintTransfer::covered(INDEX);
    let mut worst = 0.0_f64;
    for (k, name) in ["lambert", "veil", "covered"].into_iter().enumerate() {
        let cx = CENTRES[k];
        // Every pixel whose ray meets the patch's plane within PROBE_M of its centre and at least
        // EDGE_M inside its edges; with its incidence (the camera looks straight down).
        let mut pixels = Vec::new();
        let mut cosines = Vec::new();
        for j in 0..img.height as i64 {
            for i in 0..img.width as i64 {
                let ray = model
                    .backproject_pixel(&Point2::new(i as f64, j as f64))
                    .direction;
                let p = ray * (HEIGHT / ray.z);
                let (dx, dy) = (p.x - cx, p.y);
                if dx.abs() > 0.5 * SIDE - EDGE_M
                    || dy.abs() > 0.5 * SIDE - EDGE_M
                    || dx.hypot(dy) > PROBE_M
                {
                    continue;
                }
                pixels.push((i, j));
                cosines.push(ray.z / ray.norm());
            }
        }
        // The camera looks down: its x axis is the world's x (a turn about x).
        for (c, &tint) in colour.iter().enumerate() {
            let expected: Vec<f64> = cosines
                .iter()
                .map(|&cos| match name {
                    "lambert" => rho * radiance * tint,
                    "veil" => reflectance(cos, INDEX) * radiance * tint,
                    _ => {
                        (rho_c * transfer.factor(rho_c, cos) + reflectance(cos, INDEX))
                            * radiance
                            * tint
                    }
                })
                .collect();
            let (mean_r, se) = channel(&img, &pixels, c);
            let (mean_e, _) = mean_se(&expected);
            let err = mean_r / mean_e - 1.0;
            if name != "covered" {
                worst = worst.max(err.abs());
            }
            println!(
                "  {:<8} {:>3} {:>5} {:>10.6} {:>10.6} {:>+8.3}% {:>7.3}%{}",
                name,
                ["R", "G", "B"][c],
                pixels.len(),
                mean_r,
                mean_e,
                100.0 * err,
                100.0 * se / mean_e,
                if name == "covered" {
                    "  (reported)"
                } else {
                    ""
                }
            );
        }
    }
    println!(
        "  worst {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G28_1_TOLERANCE,
        if worst <= G28_1_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G28_1_TOLERANCE, "{worst}");
}
