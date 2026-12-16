//! Ring grids as etendue draws them (P24c): the print `etendue_cli::prints` reads from
//! `ringgrid`, drawn by `etendue_synth::ringgrid`, is what calibration-rs's ring-grid detector
//! finds, and the ground truth's points are the drawn rings' centres.
//!
//! Without Blender: the layout's ring sectors and dots are ray-cast through a pinhole and
//! area-sampled (as `detect_targets.rs` does for calib-targets' prints), and detected with
//! `vision_calibration_pipeline::dataset_runner::detect_target`, the detection a calibration of
//! the dataset runs.

use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

use etendue_cli::prints::ring_print;
use etendue_synth::board::{BoardLayout, RingSector};
use etendue_synth::ringgrid::RingPrint;
use etendue_synth::target_mesh::{PAPER_DROP_M, target_mesh};
use nalgebra::{Isometry3, Point3, Rotation3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_dataset::{RinggridLatticeSpec, TargetSpec};
use vision_calibration_detect::GrayImageView;
use vision_calibration_pipeline::dataset_runner::detect_target;

const BACKGROUND: f64 = 120.0;
const PAPER: f64 = 204.0;
const INK: f64 = 7.0;
const SUBSAMPLES: u32 = 3;
const SIZE: [usize; 2] = [1024, 800];
const FOCAL_PX: f64 = 1400.0;
/// Every detection within this of its point's projection.
const MAX_ERR_PX: f64 = 0.25;

/// A pinhole at distance `d` from the target's centre, looking at it, turned `tilt` about the
/// target's y axis.
fn camera(d: f64, tilt: f64) -> Isometry3<f64> {
    let r = Rotation3::from_axis_angle(&Vector3::y_axis(), tilt)
        * Rotation3::from_axis_angle(&Vector3::x_axis(), PI);
    let z = r * Vector3::z();
    Isometry3::from_parts(
        Translation3::from(-d * z),
        UnitQuaternion::from_rotation_matrix(&r),
    )
}

fn centre(n: usize) -> f64 {
    (n as f64 - 1.0) / 2.0
}

fn project(target_se3_camera: &Isometry3<f64>, p: [f64; 2]) -> [f64; 2] {
    let q = target_se3_camera.inverse() * Point3::new(p[0], p[1], 0.0);
    [
        FOCAL_PX * q.x / q.z + centre(SIZE[0]),
        FOCAL_PX * q.y / q.z + centre(SIZE[1]),
    ]
}

/// The layout's ink, looked up by marker bin.
struct Ink<'a> {
    layout: &'a BoardLayout,
    bin: f64,
    bins: HashMap<(i64, i64), Vec<usize>>,
}

impl<'a> Ink<'a> {
    fn new(layout: &'a BoardLayout) -> Self {
        let bin = layout.rings.iter().map(|r| r.radii[1]).fold(0.0, f64::max) * 2.0;
        let mut bins: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (k, r) in layout.rings.iter().enumerate() {
            let key = |c: [f64; 2]| ((c[0] / bin).floor() as i64, (c[1] / bin).floor() as i64);
            bins.entry(key(r.center)).or_default().push(k);
        }
        Self { layout, bin, bins }
    }

    fn inside(r: &RingSector, p: [f64; 2]) -> bool {
        let (dx, dy) = (p[0] - r.center[0], p[1] - r.center[1]);
        let rho = dx.hypot(dy);
        if rho < r.radii[0] || rho >= r.radii[1] {
            return false;
        }
        let theta = dy.atan2(dx);
        [theta, theta + TAU]
            .iter()
            .any(|t| *t >= r.angles[0] && *t < r.angles[1])
    }

    fn radiance(&self, p: [f64; 2]) -> f64 {
        let [w, h] = self.layout.size_m;
        if p[0].abs() > w / 2.0 || p[1].abs() > h / 2.0 {
            return BACKGROUND;
        }
        let (bx, by) = (
            (p[0] / self.bin).floor() as i64,
            (p[1] / self.bin).floor() as i64,
        );
        for i in bx - 1..=bx + 1 {
            for j in by - 1..=by + 1 {
                for &k in self.bins.get(&(i, j)).into_iter().flatten() {
                    let ring = &self.layout.rings[k];
                    if Self::inside(ring, p) {
                        return if ring.dark { INK } else { PAPER };
                    }
                }
            }
        }
        for d in &self.layout.discs {
            if (p[0] - d.center[0]).hypot(p[1] - d.center[1]) < d.radius {
                return if d.dark { INK } else { PAPER };
            }
        }
        PAPER
    }
}

/// The print seen by a camera at `target_se3_camera`, 8-bit.
fn image(layout: &BoardLayout, target_se3_camera: &Isometry3<f64>) -> Vec<u8> {
    let ink = Ink::new(layout);
    let r = target_se3_camera.rotation;
    let o = target_se3_camera.translation.vector;
    let mut out = vec![0u8; SIZE[0] * SIZE[1]];
    let s = f64::from(SUBSAMPLES);
    for v in 0..SIZE[1] {
        for u in 0..SIZE[0] {
            let mut sum = 0.0;
            for a in 0..SUBSAMPLES {
                for b in 0..SUBSAMPLES {
                    let x = u as f64 - 0.5 + (f64::from(a) + 0.5) / s;
                    let y = v as f64 - 0.5 + (f64::from(b) + 0.5) / s;
                    let ray = r * Vector3::new(
                        (x - centre(SIZE[0])) / FOCAL_PX,
                        (y - centre(SIZE[1])) / FOCAL_PX,
                        1.0,
                    );
                    let t = -o.z / ray.z;
                    sum += ink.radiance([o.x + t * ray.x, o.y + t * ray.y]);
                }
            }
            out[v * SIZE[0] + u] = (sum / (s * s)).round() as u8;
        }
    }
    out
}

/// The layout point of a detected board position (the detector reports ringgrid's board
/// millimetres in metres).
fn point_of(print: &RingPrint, layout: &BoardLayout, world_xyz: [f64; 3]) -> Option<usize> {
    print
        .markers
        .iter()
        .position(|m| {
            (f64::from(m.xy_mm[0]) * 1e-3 - world_xyz[0]).abs() < 1e-9
                && (f64::from(m.xy_mm[1]) * 1e-3 - world_xyz[1]).abs() < 1e-9
        })
        .filter(|&k| k < layout.points.len())
}

/// Detect `board` drawn from its print at `tilts`; every detection lands on its own point.
///
/// A check of the print, not of the detector's accuracy: a wrong code sector, a mirrored board
/// or a shifted centre misses by a marker pitch (tens of pixels here), so the bound is loose
/// ([`MAX_ERR_PX`]); the measured errors are printed.
fn detects(board: &TargetSpec, tilts: &[f64]) {
    let print = ring_print(board).unwrap().unwrap();
    // Half a pitch of paper, as etendue draws a ring grid.
    let layout = print.layout(0.5e-3 * print.pitch_mm);
    for &tilt in tilts {
        let pose = camera(0.3, tilt);
        let gray = image(&layout, &pose);
        let features = detect_target(
            GrayImageView::new(SIZE[0] as u32, SIZE[1] as u32, &gray).unwrap(),
            board,
            None,
        )
        .unwrap();
        let mut worst = 0.0_f64;
        let mut sum2 = 0.0;
        for f in &features {
            let k = point_of(&print, &layout, f.world_xyz).expect("a detected marker is printed");
            let want = project(&pose, layout.points[k].position_m);
            let e = (f.image_xy[0] - want[0]).hypot(f.image_xy[1] - want[1]);
            worst = worst.max(e);
            sum2 += e * e;
        }
        let found = features.len() as f64 / layout.points.len() as f64;
        println!(
            "tilt {:.0}°: {} of {} markers, RMS {:.4} px, worst {:.4} px",
            tilt.to_degrees(),
            features.len(),
            layout.points.len(),
            (sum2 / features.len().max(1) as f64).sqrt(),
            worst
        );
        assert!(found == 1.0, "found {found}");
        assert!(worst <= MAX_ERR_PX, "worst {worst} px");
    }
}

#[test]
fn ringgrids_detector_finds_a_coded_print_at_its_points() {
    detects(
        &TargetSpec::ringgrid(0.008, 9, 10, 0.0048, 0.0032, 0.001152),
        &[0.0, 0.35],
    );
}

#[test]
fn ringgrids_detector_finds_a_plain_print_by_its_dots() {
    detects(
        &TargetSpec::ringgrid_plain(RinggridLatticeSpec::Rect, 0.014, 6, 8, 0.0056, 0.0028),
        &[0.2],
    );
}

#[test]
fn the_points_are_the_drawn_rings_centres() {
    let board = TargetSpec::ringgrid(0.008, 3, 4, 0.0048, 0.0032, 0.001152);
    let print = ring_print(&board).unwrap().unwrap();
    let layout = print.layout(0.0);
    // Each marker's sectors share its point as their centre, bit for bit.
    for ring in &layout.rings {
        assert!(layout.points.iter().any(|p| p.position_m == ring.center));
    }
    // And the mesh Blender draws puts each sector's vertices around it, on the points' plane
    // (the paper lies below it): their centroid over a marker's full turn is the point, to
    // rounding.
    let mesh = target_mesh(&layout);
    assert!(
        mesh.positions
            .iter()
            .all(|p| p[2] == 0.0 || p[2] == -PAPER_DROP_M)
    );
    let ink: Vec<[f64; 3]> = mesh
        .positions
        .iter()
        .copied()
        .filter(|p| p[2] == 0.0)
        .collect();
    let r3 = print.ink_radii_mm[3] / 1000.0;
    for point in &layout.points {
        let c = point.position_m;
        let around: Vec<&[f64; 3]> = ink
            .iter()
            .filter(|p| (p[0] - c[0]).hypot(p[1] - c[1]) <= r3 * (1.0 + 1e-9))
            .collect();
        assert!(!around.is_empty());
        // The outer ring's vertices (r = r₃) sit evenly on the circle: their mean is the centre.
        let outer: Vec<&&[f64; 3]> = around
            .iter()
            .filter(|p| ((p[0] - c[0]).hypot(p[1] - c[1]) - r3).abs() < 1e-12)
            .collect();
        let mut seen: Vec<[i64; 2]> = Vec::new();
        let (mut sx, mut sy) = (0.0, 0.0);
        for p in outer {
            // Arcs share their end vertices: count each position once.
            let key = [(p[0] * 1e12).round() as i64, (p[1] * 1e12).round() as i64];
            if !seen.contains(&key) {
                seen.push(key);
                sx += p[0] - c[0];
                sy += p[1] - c[1];
            }
        }
        let n = seen.len() as f64;
        assert!(
            seen.len().is_multiple_of(16),
            "{} outer vertices",
            seen.len()
        );
        assert!((sx / n).abs() < 1e-15 && (sy / n).abs() < 1e-15);
    }
}

/// calibration-rs's ring-grid detector on a rendered dataset (`etendue gt` and `etendue render`
/// into `ETENDUE_RINGGRID_DATASET`): per view, the markers found and their distance from the
/// ground truth's pixels.
#[test]
#[ignore = "reads a rendered dataset (ETENDUE_RINGGRID_DATASET)"]
fn ringgrids_detector_on_a_rendered_dataset() {
    use etendue_scene::TargetGeometry;
    use etendue_synth::dataset::GroundTruth;
    use etendue_synth::images::read_png_luma8;
    let dir = std::path::PathBuf::from(
        std::env::var("ETENDUE_RINGGRID_DATASET").expect("ETENDUE_RINGGRID_DATASET"),
    );
    let gt: GroundTruth =
        serde_json::from_str(&std::fs::read_to_string(dir.join("gt.json")).unwrap()).unwrap();
    let Some(TargetGeometry::Board { board }) = &gt.target.geometry else {
        panic!("a board target");
    };
    let print = ring_print(board).unwrap().expect("a ring grid");
    let layout = print.layout(0.0);
    let offset = gt.pixel_centre.offset();
    let (mut found, mut visible, mut sum2, mut worst, mut n) = (0, 0, 0.0, 0.0_f64, 0);
    // The outermost markers (centres within a pitch of the print's edge) apart: under a cover,
    // the slab's sides are nearest them.
    let [w, h] = print.size_m();
    let outer =
        |q: [f64; 2]| (w / 2.0 - q[0].abs()).min(h / 2.0 - q[1].abs()) < print.pitch_mm / 1e3;
    let (mut outer_sum2, mut outer_worst, mut outer_n) = (0.0, 0.0_f64, 0);
    for capture in &gt.captures {
        for view in &capture.views {
            let image = read_png_luma8(&dir.join(&view.image)).unwrap();
            let features = detect_target(
                GrayImageView::new(image.width, image.height, &image.data).unwrap(),
                board,
                None,
            )
            .unwrap();
            visible += view.points.iter().filter(|p| p.visible()).count();
            found += features.len();
            for f in &features {
                let k = point_of(&print, &layout, f.world_xyz).expect("a printed marker");
                let Some(px) = view.points[k].pixel else {
                    continue;
                };
                let e = (f.image_xy[0] + offset - px[0]).hypot(f.image_xy[1] + offset - px[1]);
                sum2 += e * e;
                worst = worst.max(e);
                n += 1;
                if outer(layout.points[k].position_m) {
                    outer_sum2 += e * e;
                    outer_worst = outer_worst.max(e);
                    outer_n += 1;
                }
            }
        }
    }
    println!(
        "{found} markers found of {visible} visible; against the ground truth: RMS {:.3} px, \
         worst {worst:.3} px; the {outer_n} outermost: RMS {:.3} px, worst {outer_worst:.3} px",
        (sum2 / f64::from(n.max(1))).sqrt(),
        (outer_sum2 / f64::from(outer_n.max(1))).sqrt()
    );
}

#[test]
fn preview_layout_matches_ringgrid_print_points_and_bounds() {
    use etendue_scene::TargetGeometry;
    use vision_calibration_dataset::RinggridLatticeSpec;

    for board in [
        TargetSpec::ringgrid(0.008, 9, 10, 0.0032, 0.0016, 0.0006),
        TargetSpec::ringgrid(0.0072, 12, 11, 0.00288, 0.00144, 0.00055),
        TargetSpec::ringgrid_rect(0.01, 5, 6, 0.004, 0.002, 0.001),
        TargetSpec::ringgrid_plain(RinggridLatticeSpec::Hex, 0.008, 7, 8, 0.0048, 0.0032),
    ] {
        let print = ring_print(&board).unwrap().expect("ringgrid print");
        let margin = 0.5e-3 * print.pitch_mm;
        let expected = print.layout(margin);
        let preview = etendue_synth::board::layout(&TargetGeometry::Board { board })
            .unwrap()
            .expect("preview layout");
        for (a, b) in preview.size_m.iter().zip(expected.size_m) {
            assert!((a - b).abs() < 1e-6, "size_m mismatch: {a} vs {b}");
        }
        assert_eq!(preview.points.len(), expected.points.len());
        for (a, b) in preview.points.iter().zip(&expected.points) {
            assert_eq!(a.grid, b.grid);
            assert_eq!(a.id, b.id);
            assert!(
                (a.position_m[0] - b.position_m[0]).abs() < 1e-6
                    && (a.position_m[1] - b.position_m[1]).abs() < 1e-6,
                "point {:?} mismatch: {:?} vs {:?}",
                a.grid,
                a.position_m,
                b.position_m
            );
        }
    }
}
