//! Where a replay's views mirror the light table, and what the detector does there (the cover
//! study, P24f; `docs/measurements/g24_5_cover_study.md`). On a replay `etendue real replay`
//! wrote, `ETENDUE_REPLAY_OUT` naming its output folder; `#[ignore]`d, it prints aggregate
//! numbers (`cargo test -p etendue-cli replay::glare -- --ignored --nocapture`).
//!
//! A feature is **in the glare** when the camera's ray to it, reflected off the cover's top face
//! (or the bare surface), lands on the table's annulus: the specular image of the table covers
//! it. The ray is taken from the camera's entrance pupil (the replay's camera frame) to the point
//! `thickness` above the feature along the target's normal; the refraction moves where the ray
//! meets the top face by at most `t·tan θ`, about a millimetre, against a table hundreds of
//! millimetres wide. The table is the station's, fixed to the rig: `z = 0` of the frame with the
//! capture's entrance-pupil centroid at its origin and the cameras' mean axis along +Z, as
//! `placement: auto` puts it, or a rig-frame placement at the same pose (an eye-in-hand rig). With `ETENDUE_GLARE_LOBE_DEG` the reflected ray is widened by that half-angle: a
//! feature is in the glare when any ray within it reaches the annulus (an anti-glare lobe).
//!
//! Printed, per camera and over all cameras: the features expected (visible in the ground
//! truth), the share of them in the glare, the detections in and out of it, their RMS distance
//! from the true pixels, and those more than 1 px off (gross mismatches); then the views by the
//! share of their features in the glare.
//!
//! `ETENDUE_GLARE_IMAGES` reads the images of another render of the replay's scene instead
//! (`etendue render scene.json <baked> --photometric <document> -o <dir>`: `<dir>`; the views it
//! does not hold are skipped), detected into `<dir>/.detections`. `ETENDUE_GLARE_PAIR` names the
//! same render at another seed: the white patch's relative noise, `√(Σ(a − b)²/2n) / mean(a)`,
//! over the paper about the features out of the glare (each feature's window, as the replay's
//! levels take it; its pixels at or above the window's 75th percentile). `ETENDUE_GLARE_VIEWS`
//! prints each view.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use etendue_synth::dataset::GroundTruth;
use etendue_synth::images::read_png_raw;
use etendue_synth::sensor::RawImage;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::dataset_runner::{Detection, detection_detail};

use super::DETECTIONS;
use super::images::{Lookup, half_spacing};
use super::report::ReplayReport;
use super::target::replay_target;
use crate::load::read_json;

/// A detection this far (px) from its true pixel is a gross mismatch.
const GROSS_PX: f64 = 1.0;

/// The station of a capture's cameras (each at its entrance pupil), from the world: their
/// centroid at the origin, their mean optical axis along +Z (as `cell::station_se3_rig`).
fn station_se3_world<'a>(cameras: impl Iterator<Item = &'a Isometry3<f64>>) -> Isometry3<f64> {
    let (mut sum, mut axis, mut n) = (Vector3::zeros(), Vector3::zeros(), 0.0);
    for c in cameras {
        sum += c.translation.vector;
        axis += c.rotation * Vector3::z();
        n += 1.0;
    }
    let rotation = UnitQuaternion::rotation_between(&axis, &Vector3::z()).unwrap();
    Isometry3::from_parts(Translation3::from(-(rotation * (sum / n))), rotation)
}

/// Whether the ray from `eye` to `point` (world), reflected about the unit `normal` at `point`,
/// meets the plane `z = 0` within the annulus `[inner, outer]`, or (with `half_angle > 0`) comes
/// within that angle of a direction that does.
#[must_use]
pub fn mirrors_table(
    eye: &Point3<f64>,
    point: &Point3<f64>,
    normal: &Vector3<f64>,
    [inner, outer]: [f64; 2],
    half_angle: f64,
) -> bool {
    let d = (point - eye).normalize();
    let r = d - 2.0 * d.dot(normal) * normal;
    let hits = |r: &Vector3<f64>| {
        if r.z >= 0.0 {
            return false;
        }
        let s = -point.z / r.z;
        let q = point + s * r;
        let rho = q.x.hypot(q.y);
        (inner..=outer).contains(&rho)
    };
    if half_angle <= 0.0 {
        return hits(&r);
    }
    // The cone about r: 8 rings × 24 directions (and the axis).
    let a = if r.x.abs() < 0.9 {
        Vector3::x()
    } else {
        Vector3::y()
    };
    let u = r.cross(&a).normalize();
    let v = r.cross(&u);
    if hits(&r) {
        return true;
    }
    (1..=8).any(|k| {
        let theta = half_angle * f64::from(k) / 8.0;
        (0..24).any(|j| {
            let phi = std::f64::consts::TAU * f64::from(j) / 24.0;
            let w = theta.cos() * r + theta.sin() * (phi.cos() * u + phi.sin() * v);
            hits(&w)
        })
    })
}

#[derive(Default, Clone)]
struct Tally {
    expected: [usize; 2],
    detected: [usize; 2],
    sq: [f64; 2],
    gross: [usize; 2],
}

impl Tally {
    fn add(&mut self, o: &Self) {
        for k in 0..2 {
            self.expected[k] += o.expected[k];
            self.detected[k] += o.detected[k];
            self.sq[k] += o.sq[k];
            self.gross[k] += o.gross[k];
        }
    }

    fn line(&self, name: &str) -> String {
        let rms = |k: usize| {
            if self.detected[k] == 0 {
                f64::NAN
            } else {
                (self.sq[k] / self.detected[k] as f64).sqrt()
            }
        };
        let all = self.expected[0] + self.expected[1];
        format!(
            "{name:>8} {all:>7} {:>6.1}% | {:>6}/{:<6} {:>7.3} {:>5} | {:>6}/{:<6} {:>7.3} {:>5}",
            100.0 * self.expected[1] as f64 / all.max(1) as f64,
            self.detected[0],
            self.expected[0],
            rms(0),
            self.gross[0],
            self.detected[1],
            self.expected[1],
            rms(1),
            self.gross[1],
        )
    }
}

#[test]
#[ignore = "needs a replay on disk (ETENDUE_REPLAY_OUT)"]
fn glare_and_detections() {
    let Ok(out) = std::env::var("ETENDUE_REPLAY_OUT") else {
        eprintln!("ETENDUE_REPLAY_OUT not set: skipped");
        return;
    };
    let out = PathBuf::from(out);
    let lobe = std::env::var("ETENDUE_GLARE_LOBE_DEG")
        .ok()
        .map_or(0.0, |s| s.parse::<f64>().unwrap().to_radians());
    let report: ReplayReport = read_json(&out.join(super::REPLAY_REPORT), "replay report").unwrap();
    let table = [
        report.cell.table.inner_radius_m,
        report.cell.table.outer_radius_m,
    ];
    let lift = report.cover.cell_thickness_m.unwrap_or(0.0);
    let data = out.join("dataset");
    let spec = DatasetSpec::from_path(data.join("dataset.toml")).unwrap();
    let gt: GroundTruth = read_json(&out.join("gt.json"), "ground truth").unwrap();
    let target = replay_target(&spec.target).unwrap();
    let lookup = Lookup::new(&target);
    // Another render of (some of) the same views, and a second seed of it for the noise.
    let images = std::env::var("ETENDUE_GLARE_IMAGES")
        .ok()
        .map(PathBuf::from);
    let pair = std::env::var("ETENDUE_GLARE_PAIR").ok().map(PathBuf::from);
    let root = images.clone().unwrap_or_else(|| data.clone());
    let cache = FsDetectionCache::new(match &images {
        Some(r) => r.join(DETECTIONS),
        None => out.join("run").join(DETECTIONS),
    });
    let per_view = std::env::var("ETENDUE_GLARE_VIEWS").is_ok();
    let mut noise = vec![[0.0f64; 3]; gt.cameras.len()];

    let cams = gt.cameras.len();
    let mut per_camera = vec![Tally::default(); cams];
    let mut views: Vec<(f64, usize, usize, usize)> = Vec::new();
    let mut heights = Vec::new();
    let mut max_tilt = 0.0_f64;
    for capture in &gt.captures {
        let station = station_se3_world(capture.views.iter().map(|v| &v.world_se3_camera));
        let station_se3_target = station * capture.world_se3_target;
        let normal = station_se3_target.rotation * Vector3::z();
        heights.push(station_se3_target.translation.z);
        max_tilt = max_tilt.max(normal.z.abs().clamp(0.0, 1.0).acos());
        for (c, view) in capture.views.iter().enumerate() {
            if !root.join(&view.image).is_file() {
                continue;
            }
            let eye = Point3::from((station * view.world_se3_camera).translation.vector);
            let mut glare: HashMap<usize, bool> = HashMap::new();
            for p in view
                .points
                .iter()
                .filter(|p| p.visible() && p.pixel.is_some())
            {
                let [x, y] = gt.target.points[p.point].position_m;
                let at = station_se3_target * Point3::new(x, y, lift);
                glare.insert(p.point, mirrors_table(&eye, &at, &normal, table, lobe));
            }
            let mut t = Tally::default();
            for g in glare.values() {
                t.expected[usize::from(*g)] += 1;
            }
            if let Some(pair) = &pair {
                let visible: Vec<usize> = (0..view.points.len())
                    .filter(|&i| view.points[i].visible() && view.points[i].pixel.is_some())
                    .collect();
                let r = half_spacing(view, &visible);
                let a = read_png_raw(&root.join(&view.image)).unwrap();
                let b = read_png_raw(&pair.join(&view.image)).unwrap();
                for &i in &visible {
                    let p = &view.points[i];
                    if glare.get(&p.point) != Some(&false) {
                        continue;
                    }
                    let [d2, sum, n] = paper_noise(&a, &b, p.pixel.unwrap(), r);
                    noise[c][0] += d2;
                    noise[c][1] += sum;
                    noise[c][2] += n;
                }
            }
            let detail = detection_detail(
                &spec,
                &root,
                c,
                Path::new(&view.image),
                Detection::Cached(&cache),
            )
            .unwrap();
            let truth: HashMap<usize, [f64; 2]> = view
                .points
                .iter()
                .filter_map(|p| Some((p.point, p.pixel.filter(|_| p.visible())?)))
                .collect();
            // The gross detections' mean offset and its spread: a ring grid assigned one lattice
            // step off moves every feature by about the same vector.
            let mut shift = [0.0f64; 4];
            for f in &detail.features {
                let [x, y, z] = f.world_xyz;
                let Some(point) =
                    lookup.find(&(target.etendue_se3_calibration * Point3::new(x, y, z)))
                else {
                    continue;
                };
                let (Some(p), Some(&g)) = (truth.get(&point), glare.get(&point)) else {
                    continue;
                };
                let k = usize::from(g);
                let e = (f.image_xy[0] - p[0]).hypot(f.image_xy[1] - p[1]);
                t.detected[k] += 1;
                t.sq[k] += e * e;
                t.gross[k] += usize::from(e > GROSS_PX);
                if e > GROSS_PX {
                    let d = [f.image_xy[0] - p[0], f.image_xy[1] - p[1]];
                    shift[0] += d[0];
                    shift[1] += d[1];
                    shift[2] += d[0] * d[0] + d[1] * d[1];
                    shift[3] += 1.0;
                }
            }
            let n = t.expected[0] + t.expected[1];
            if per_view {
                let g = shift[3].max(1.0);
                let mean = [shift[0] / g, shift[1] / g];
                let spread = (shift[2] / g - mean[0] * mean[0] - mean[1] * mean[1])
                    .max(0.0)
                    .sqrt();
                println!(
                    "view {} {}: glare {:.2}, found {}/{}, >1px {} (mean offset {:.1}, {:.1} px, \
                     spread {:.1} px)",
                    capture.id,
                    view.camera,
                    t.expected[1] as f64 / n.max(1) as f64,
                    t.detected[0] + t.detected[1],
                    n,
                    t.gross[0] + t.gross[1],
                    mean[0],
                    mean[1],
                    spread
                );
            }
            views.push((
                t.expected[1] as f64 / n.max(1) as f64,
                t.detected[0] + t.detected[1],
                n,
                t.gross[0] + t.gross[1],
            ));
            per_camera[c].add(&t);
        }
    }
    heights.sort_by(f64::total_cmp);
    println!(
        "station: target {:.3} / {:.3} / {:.3} m above the table (min / median / max), tilted up to {:.1}°",
        heights[0],
        heights[heights.len() / 2],
        heights[heights.len() - 1],
        max_tilt.to_degrees()
    );
    println!(
        "glare: table {:.3}–{:.3} m, cover {lift} m, lobe half-angle {:.1}°",
        table[0],
        table[1],
        lobe.to_degrees()
    );
    println!(
        "{:>8} {:>7} {:>7} | {:>13} {:>7} {:>5} | {:>13} {:>7} {:>5}",
        "camera", "visible", "glare", "out: found", "RMS px", ">1px", "in: found", "RMS px", ">1px"
    );
    let mut all = Tally::default();
    for (c, t) in per_camera.iter().enumerate() {
        println!("{}", t.line(&gt.cameras[c].id));
        all.add(t);
    }
    println!("{}", all.line("all"));
    if pair.is_some() {
        let line = |[d2, sum, n]: [f64; 3]| (d2 / (2.0 * n)).sqrt() / (sum / n);
        let mut total = [0.0; 3];
        for (c, z) in noise.iter().enumerate() {
            println!(
                "white-patch noise {}: {:.2}% ({} px)",
                gt.cameras[c].id,
                100.0 * line(*z),
                z[2]
            );
            for k in 0..3 {
                total[k] += z[k];
            }
        }
        println!("white-patch noise, all: {:.2}%", 100.0 * line(total));
    }
    // Views by their share of features in the glare.
    let bins = [0.0, 1e-9, 0.1, 0.25, 0.5, 0.75, 1.0 + 1e-9];
    println!("views (camera × capture) by glare share: share | views | found/visible | >1px");
    for w in bins.windows(2) {
        let sel: Vec<_> = views.iter().filter(|v| v.0 >= w[0] && v.0 < w[1]).collect();
        let (found, visible, gross) = sel
            .iter()
            .fold((0, 0, 0), |a, v| (a.0 + v.1, a.1 + v.2, a.2 + v.3));
        println!(
            "  [{:>4.2}, {:>4.2}) | {:>3} | {:>6}/{:<6} | {:>5}",
            w[0],
            w[1].min(1.0),
            sel.len(),
            found,
            visible,
            gross
        );
    }
}

/// Over the paper of the window of half-width `r` about `pixel` (its pixels at or above the
/// window's 75th percentile of the two images' mean), `[Σ(a − b)², Σa, n]`.
fn paper_noise(a: &RawImage, b: &RawImage, pixel: [f64; 2], r: f64) -> [f64; 3] {
    let (w, h) = (f64::from(a.width), f64::from(a.height));
    let (x0, x1) = ((pixel[0] - r).round(), (pixel[0] + r).round());
    let (y0, y1) = ((pixel[1] - r).round(), (pixel[1] + r).round());
    if x0 < 0.0 || y0 < 0.0 || x1 >= w || y1 >= h {
        return [0.0; 3];
    }
    let mut px = Vec::new();
    for y in y0 as u32..=y1 as u32 {
        for x in x0 as u32..=x1 as u32 {
            let k = (y * a.width + x) as usize;
            px.push((f64::from(a.dn[k]), f64::from(b.dn[k])));
        }
    }
    let mut mean: Vec<f64> = px.iter().map(|(p, q)| p + q).collect();
    mean.sort_by(f64::total_cmp);
    let cut = mean[(mean.len() - 1) * 3 / 4];
    px.iter()
        .filter(|(p, q)| p + q >= cut)
        .fold([0.0; 3], |acc, (p, q)| {
            [acc[0] + (p - q) * (p - q), acc[1] + p, acc[2] + 1.0]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_target_mirrors_the_table_at_half_its_radius() {
        // Eye on the table's plane under the target's centre, target level at h: the mirror image
        // of the table's radius ρ lies at ρ/2 (the closed form of the record).
        let eye = Point3::origin();
        let n = -Vector3::z();
        let h = 0.13;
        for (rho, inside) in [(0.06, false), (0.065, true), (0.17, true), (0.18, false)] {
            let p = Point3::new(rho, 0.0, h);
            assert_eq!(
                mirrors_table(&eye, &p, &n, [0.125, 0.35], 0.0),
                inside,
                "ρ = {rho}"
            );
        }
    }
}
