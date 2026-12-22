//! Gate G24.3 (P24c): the target cover, rendered.
//!
//! - **(i)**: dots under a 1.6 mm, n = 1.5 clear cover at normal, 30° and 50° incidence. Each
//!   dot's edge is located in a render with the cover and one without; the shift against the
//!   ground truth's cover model (`etendue_synth::gt::seen_through`, calibration-rs's
//!   `TargetCover`): within [`SHIFT_PX`].
//! - **(ii)**: a covered target whose pattern is black, at normal incidence, mirrors a ring
//!   emitter: its reflectance against one air–glass interface's Fresnel `F0(1.5) = 0.04`, within
//!   [`REFLECTANCE`] (a second, bottom interface would add another 0.037).
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g24_3_cover -- --ignored --nocapture --test-threads 1
//! ```
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;

use etendue_core::radiometry::lobe::fresnel_f0;
use etendue_scene::{CoverFinish, CoverSpec, SurfaceSpec, TargetGeometry};
use etendue_synth::board::{BoardLayout, Cell, RingSector, Surface};
use etendue_synth::gt::{BoardPoint, seen_through};
use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{
    CoverLight, Device, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings, row_major,
};
use etendue_synth::target_mesh::target_mesh;
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{camera, facing_down, job, luminance, mean_se, out_dir, render, samples, table_light};
use nalgebra::{Isometry3, Point2, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_core::TargetCover;

const SHIFT_PX: f64 = 0.05;
const REFLECTANCE: f64 = 0.10;

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g24_3_ii_one_air_glass_interface() {
    // A ring emitter r 20–100 mm at z = 0 facing up, the camera 5 mm below its centre looking up,
    // the covered black target facing down 300 mm above: the camera sees the ring mirrored in the
    // cover at 2–9.5° incidence (F within 1e-4 of F0).
    let (a, b, height) = (0.02, 0.1, 0.3);
    let power = std::f64::consts::PI * std::f64::consts::PI * (b * b - a * a); // L = 1
    let black = SurfaceSpec {
        white_reflectance: 0.0,
        black_reflectance: 0.0,
        specular: None,
        cover: Some(CoverSpec {
            thickness_m: 0.0016,
            refractive_index: 1.5,
            finish: CoverFinish::Clear,
            laser_scatter: None,
        }),
    };
    let target = JobTarget::new(
        "black",
        "black",
        &TargetGeometry::Rectangle {
            width: 0.2,
            height: 0.2,
        },
    )
    .unwrap()
    .with_surface(&black)
    .unwrap();
    let cam_z = -0.005;
    let canonical = CanonicalCamera::pinhole(1200.0, [1024, 1024], PixelCentre::Integer);
    let model = canonical.model().unwrap();
    let spp = samples(256);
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
        vec![table_light("ring", a, b, power)],
        vec![camera("cam", &canonical)],
        vec![JobShot {
            capture: "normal".into(),
            sample: 0,
            poses: [
                ("ring".to_owned(), row_major(&Isometry3::identity())),
                (
                    "black".to_owned(),
                    row_major(&facing_down(Vector3::new(0.0, 0.0, height))),
                ),
                (
                    "cam".to_owned(),
                    row_major(&Isometry3::translation(0.0, 0.0, cam_z)),
                ),
            ]
            .into(),
            outputs: vec![JobOutput {
                camera: "cam".into(),
                path: "exr/normal.exr".into(),
                kind: OutputKind::Image,
            }],
        }],
    );
    let dir = out_dir("g24_3_ii");
    render(&job, &dir);
    let img = read_exr_combined(&dir.join("exr/normal.exr")).unwrap();
    // The ring's mirror image: the virtual ring 2·height − z_top above, seen from the camera.
    // Pixels whose ray, reflected at the cover's top, lands well inside the ring band.
    let top = height - 0.0016;
    let (mut inside, mut hole) = (Vec::new(), Vec::new());
    for j in 0..img.height as i64 {
        for i in 0..img.width as i64 {
            let ray = model
                .backproject_pixel(&Point2::new(i as f64, j as f64))
                .direction;
            // Up to the top face, then back down to z = 0.
            let s = (top - cam_z) / ray.z + top / ray.z;
            let r = (ray.x * s).hypot(ray.y * s);
            if r > a + 0.01 && r < b - 0.01 {
                inside.push(luminance(&img, i, j));
            } else if r < a - 0.005 {
                hole.push(luminance(&img, i, j));
            }
        }
    }
    let (reflectance, se) = mean_se(&inside);
    let (dark, _) = mean_se(&hole);
    let f0 = fresnel_f0(1.5);
    let err = reflectance / f0 - 1.0;
    println!(
        "G24.3 (ii): {spp} samples/px; ring image {} px: reflectance {reflectance:.5} ± {se:.5} \
         (F0 = {f0:.5}, {:+.2}%); the hole's image {} px: {dark:.2e}: {}",
        inside.len(),
        100.0 * err,
        hole.len(),
        if err.abs() <= REFLECTANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(err.abs() <= REFLECTANCE, "{err}");
}

/// G24.3 (i)'s dot radius.
const RADIUS_M: f64 = 0.0025;

/// G24.3 (i)'s dots: 7 × 5, 12 mm apart, 2.5 mm radius, in the middle of 200 × 160 mm paper
/// (light entering the cover's sides grades the paper within a few centimetres of them).
///
/// The dots are measured, so they are drawn as ring grids' rings are, on `z = 0` (full-turn ring
/// sectors from radius 0) with the paper `target_mesh::PAPER_DROP_M` below; a disk mark would be
/// lifted off the ground-truth plane (`target_mesh::DISC_LIFT_M`).
fn dots() -> BoardLayout {
    let (cols, rows, pitch, radius) = (7, 5, 0.012, RADIUS_M);
    let (w, h) = (0.2, 0.16);
    let centre = |k: i32, n: i32| (f64::from(k) - f64::from(n - 1) / 2.0) * pitch;
    let mut dots = Vec::new();
    let mut points = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let at = [centre(c, cols), centre(r, rows)];
            dots.push(RingSector {
                center: at,
                radii: [0.0, radius],
                angles: [0.0, std::f64::consts::TAU],
                dark: true,
            });
            points.push(BoardPoint::planar(at, Some([c, r]), None));
        }
    }
    BoardLayout {
        surface: Surface::Plane,
        size_m: [w, h],
        cells: vec![Cell {
            rect: [-w / 2.0, -h / 2.0, w / 2.0, h / 2.0],
            dark: false,
        }],
        discs: Vec::new(),
        rings: dots,
        points,
    }
}

/// Bilinear sample of the luminance at `(x, y)` (pixel `i` centred at `i`).
fn sample(img: &etendue_synth::images::LinearImage, x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (fx, fy) = (x - i, y - j);
    let (i, j) = (i as i64, j as i64);
    let l = |di: i64, dj: i64| luminance(img, i + di, j + dj);
    (1.0 - fy) * ((1.0 - fx) * l(0, 0) + fx * l(1, 0)) + fy * ((1.0 - fx) * l(0, 1) + fx * l(1, 1))
}

/// Rays per dot.
const RAYS: usize = 360;

/// How far the imaged dot `boundary` (its edge mapped into the image, any order) lies from where
/// `img` shows it: the least-squares translation `d` with `R_img(φ) − R(φ) ≈ d · (cos φ, sin φ)`
/// over rays from `c`, `R` the boundary's distance from `c` along a ray and `R_img` the image's
/// half-way crossing between ink (inside the dot) and paper just outside it.
///
/// An edge, not a centroid: the paper a few millimetres from a dot under a cover is darkened by
/// the light the dot absorbs (light trapped in the glass by total internal reflection comes back
/// down 2 t tan θc away), which an ink-weighted centroid would take as ink.
fn offset(
    img: &etendue_synth::images::LinearImage,
    c: [f64; 2],
    boundary: &[[f64; 2]],
) -> [f64; 2] {
    let mut polar: Vec<(f64, f64)> = boundary
        .iter()
        .map(|p| {
            (
                (p[1] - c[1]).atan2(p[0] - c[0]),
                (p[0] - c[0]).hypot(p[1] - c[1]),
            )
        })
        .collect();
    polar.sort_by(|a, b| a.0.total_cmp(&b.0));
    let radius = |phi: f64| {
        let k = polar
            .partition_point(|q| q.0 < phi)
            .min(polar.len() - 1)
            .max(1);
        let (a, b) = (polar[k - 1], polar[k]);
        a.1 + (b.1 - a.1) * (phi - a.0) / (b.0 - a.0)
    };
    let (mut dx, mut dy) = (0.0, 0.0);
    for k in 0..RAYS {
        let phi = -std::f64::consts::PI + (k as f64 + 0.5) * std::f64::consts::TAU / RAYS as f64;
        let (u, v) = (phi.cos(), phi.sin());
        let r = radius(phi);
        let at = |t: f64| sample(img, c[0] + t * u, c[1] + t * v);
        let ink = (0..10)
            .map(|i| at(r * (0.2 + 0.04 * f64::from(i))))
            .sum::<f64>()
            / 10.0;
        let paper = (0..10)
            .map(|i| at(r + 3.0 + 0.3 * f64::from(i)))
            .sum::<f64>()
            / 10.0;
        let half = 0.5 * (ink + paper);
        // The crossing nearest the boundary, in 0.05 px steps over ±3 px.
        let mut best: Option<f64> = None;
        let mut t = r - 3.0;
        while t < r + 3.0 {
            let (a, b) = (at(t) - half, at(t + 0.05) - half);
            if a <= 0.0 && b > 0.0 {
                let x = t + 0.05 * a / (a - b);
                if best.is_none_or(|y| (x - r).abs() < (y - r).abs()) {
                    best = Some(x);
                }
            }
            t += 0.05;
        }
        let d = best.expect("the dot's edge crosses half-way") - r;
        dx += d * u;
        dy += d * v;
    }
    [2.0 * dx / RAYS as f64, 2.0 * dy / RAYS as f64]
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g24_3_i_the_cover_shifts_the_features_as_the_ground_truth_says() {
    let (thickness, index) = (0.0016, 1.5);
    let surface = |cover: bool| SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.04,
        specular: None,
        cover: cover.then_some(CoverSpec {
            thickness_m: thickness,
            refractive_index: index,
            finish: CoverFinish::Clear,
            laser_scatter: None,
        }),
    };
    let layout = dots();
    let target = |id: &str, cover: bool| {
        JobTarget::from_mesh(id, id, target_mesh(&layout))
            .with_surface(&surface(cover))
            .unwrap()
    };
    // Camera at the origin looking up +Z; the target 0.25 m up, facing it, turned about y.
    let distance = 0.25;
    let canonical = CanonicalCamera::pinhole(2400.0, [1280, 1024], PixelCentre::Integer);
    let model = canonical.model().unwrap();
    let angles_deg = [0.0, 30.0, 50.0];
    let pose = |deg: f64| {
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, distance),
            UnitQuaternion::from_axis_angle(&Vector3::y_axis(), deg.to_radians()),
        ) * facing_down(Vector3::zeros())
    };
    // Covered and bare targets in turn: the other one is parked far behind the camera.
    let away = Isometry3::translation(0.0, 0.0, -10.0);
    let mut shots = Vec::new();
    for &deg in &angles_deg {
        for (name, covered) in [("cover", true), ("bare", false)] {
            let (c, b) = if covered {
                (pose(deg), away)
            } else {
                (away, pose(deg))
            };
            shots.push(JobShot {
                capture: format!("{name}{deg:02.0}"),
                sample: 0,
                poses: [
                    ("covered".to_owned(), row_major(&c)),
                    ("bare".to_owned(), row_major(&b)),
                    ("cam".to_owned(), row_major(&Isometry3::identity())),
                ]
                .into(),
                outputs: vec![JobOutput {
                    camera: "cam".into(),
                    path: format!("exr/{name}{deg:02.0}.exr"),
                    kind: OutputKind::Image,
                }],
            });
        }
    }
    // 256 passes too (0.030 px worst against 0.026 px at 1024).
    let spp = samples(1024);
    let job = job(
        RenderSettings {
            samples: spp,
            seed: 0,
            device: Device::Gpu,
            // A uniform white environment lights the paper through the cover.
            ambient: 1.0,
            ambient_color: [1.0; 3],
            clip: [0.001, 100.0],
            photometric: false,
            diffuse_bounces: None,
            cover_light: CoverLight::NextEvent,
            enclosure_light: etendue_synth::job::EnclosureLight::FinalGather,
            light_groups: false,
        },
        vec![target("covered", true), target("bare", false)],
        vec![],
        vec![camera("cam", &canonical)],
        shots,
    );
    let dir = out_dir("g24_3_i");
    render(&job, &dir);

    let cover = TargetCover::new(thickness, index).unwrap();
    println!(
        "G24.3 (i): {thickness} m cover, n = {index}, {spp} samples/px, {} dots",
        layout.points.len()
    );
    println!(
        "  {:>5} {:>13} {:>13} {:>10} {:>10} {:>10} {:>10} {:>17} {:>17}",
        "θ °",
        "mean shift px",
        "max shift px",
        "RMS err",
        "max err",
        "RMS cover",
        "RMS bare",
        "mean cover",
        "mean bare"
    );
    let mut worst = 0.0_f64;
    for &deg in &angles_deg {
        let world_se3_target = pose(deg);
        let eye = world_se3_target.inverse() * Point3::origin();
        let seen = seen_through(&cover, &eye, &layout.points).unwrap();
        let px = |p: Point3<f64>| {
            let q = model
                .project_point_c(&(world_se3_target * p).coords)
                .unwrap();
            [q.x, q.y]
        };
        let read =
            |name: &str| read_exr_combined(&dir.join(format!("exr/{name}{deg:02.0}.exr"))).unwrap();
        let (covered, bare) = (read("cover"), read("bare"));
        let edge = |c: [f64; 2], through: &dyn Fn(Point3<f64>) -> Point3<f64>| -> Vec<[f64; 2]> {
            (0..2048)
                .map(|k| {
                    let t = std::f64::consts::TAU * f64::from(k) / 2048.0;
                    px(through(Point3::new(
                        c[0] + RADIUS_M * t.cos(),
                        c[1] + RADIUS_M * t.sin(),
                        0.0,
                    )))
                })
                .collect()
        };
        let (mut sum_shift, mut max_shift, mut sum2, mut max_err) = (0.0, 0.0_f64, 0.0, 0.0_f64);
        // Each image's own offset from its prediction: which of the two the error comes from.
        let (mut sum_a2, mut sum_b2, mut mean_a, mut mean_b) = (0.0, 0.0, [0.0, 0.0], [0.0, 0.0]);
        for (p, s) in layout.points.iter().zip(&seen) {
            let (at, at_seen) = (px(p.xyz()), px(s.xyz()));
            let predicted = [at_seen[0] - at[0], at_seen[1] - at[1]];
            // Each image against its own prediction: the bare dot's edge, and the covered dot's
            // edge seen through the cover (the ground truth's map); the measured shift is the
            // predicted one plus the difference of the two offsets.
            let a = offset(
                &covered,
                at_seen,
                &edge(p.position_m, &|q| cover.exit_point(&eye, &q)),
            );
            let b = offset(&bare, at, &edge(p.position_m, &|q| q));
            let measured = [predicted[0] + a[0] - b[0], predicted[1] + a[1] - b[1]];
            sum_a2 += a[0] * a[0] + a[1] * a[1];
            sum_b2 += b[0] * b[0] + b[1] * b[1];
            mean_a = [mean_a[0] + a[0], mean_a[1] + a[1]];
            mean_b = [mean_b[0] + b[0], mean_b[1] + b[1]];
            let err = (measured[0] - predicted[0]).hypot(measured[1] - predicted[1]);
            let shift = predicted[0].hypot(predicted[1]);
            sum_shift += shift;
            max_shift = max_shift.max(shift);
            sum2 += err * err;
            max_err = max_err.max(err);
        }
        let n = layout.points.len() as f64;
        worst = worst.max(max_err);
        println!(
            "  {deg:>5.0} {:>13.3} {:>13.3} {:>10.4} {:>10.4} {:>10.4} {:>10.4} {:>17} {:>17}",
            sum_shift / n,
            max_shift,
            (sum2 / n).sqrt(),
            max_err,
            (sum_a2 / n).sqrt(),
            (sum_b2 / n).sqrt(),
            format!("({:+.4}, {:+.4})", mean_a[0] / n, mean_a[1] / n),
            format!("({:+.4}, {:+.4})", mean_b[0] / n, mean_b[1] / n)
        );
    }
    println!(
        "  worst {worst:.4} px (gate {SHIFT_PX} px): {}",
        if worst <= SHIFT_PX { "PASS" } else { "FAIL" }
    );
    assert!(worst <= SHIFT_PX, "{worst}");
}
