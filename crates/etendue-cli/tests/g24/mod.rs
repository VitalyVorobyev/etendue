//! Shared by the P24c gates (`g24_1_light_table.rs`, `g24_3_cover.rs`) and G29.1: rendering a
//! job with Blender into `target/g24/<name>`, and reading the result.

#![allow(dead_code)]

pub mod ring_cell;

use std::path::{Path, PathBuf};

use std::sync::Mutex;
use std::time::Instant;

use etendue_cli::progress::{Control, Progress};
use etendue_cli::render::{Blender, run_blender};
use etendue_core::radiometry::annulus::annulus_radiance;
use etendue_scene::LightShape;
use etendue_synth::CanonicalCamera;
use etendue_synth::images::LinearImage;
use etendue_synth::job::{
    JOB_VERSION, JobCamera, JobLight, JobShot, JobTarget, RenderJob, RenderSettings,
};
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn out_dir(name: &str) -> PathBuf {
    root().join("target/g24").join(name)
}

pub fn samples(default: u32) -> u32 {
    std::env::var("ETENDUE_G24_SAMPLES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

pub fn reuse(dir: &Path) -> bool {
    std::env::var("ETENDUE_G24_REUSE").is_ok() && dir.join("exr").is_dir()
}

pub fn render(job: &RenderJob, dir: &Path) {
    if reuse(dir) {
        return;
    }
    let blender = Blender::find(None, &[&root()]).unwrap();
    if let Some(w) = blender.check(false).unwrap() {
        println!("{w}");
    }
    let quiet = |_: etendue_cli::progress::Progress| {};
    run_blender(&blender.exe, job, dir, &Control::new(&quiet, None)).unwrap();
}

/// Renders `job` into `dir` (or reuses an earlier run, `ETENDUE_G24_REUSE`) and times its frames:
/// the interval between two frames' completion in one Blender run, by capture (outputs at
/// `exr/<capture>.exr`), kept in `times.json`. The first interval holds Blender's start and the
/// scene's build, so a job timed this way starts with a warm-up frame.
pub fn render_timed(job: &RenderJob, dir: &Path) -> Vec<(String, f64)> {
    let times_path = dir.join("times.json");
    if reuse(dir) && times_path.is_file() {
        return serde_json::from_str(&std::fs::read_to_string(&times_path).unwrap()).unwrap();
    }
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
    run_blender(&blender.exe, job, dir, &Control::new(&report, None)).unwrap();
    let marks = marks.into_inner().unwrap();
    let times: Vec<(String, f64)> = marks
        .windows(2)
        .map(|w| (w[1].1.clone(), (w[1].0 - w[0].0).as_secs_f64()))
        .collect();
    std::fs::write(&times_path, serde_json::to_string(&times).unwrap()).unwrap();
    times
}

/// A frame's time from [`render_timed`]'s list (NaN when absent).
pub fn frame_time(times: &[(String, f64)], capture: &str) -> f64 {
    times
        .iter()
        .find(|(c, _)| c == capture)
        .map_or(f64::NAN, |t| t.1)
}

/// A light entry at frame `frame`.
pub fn table_light(id: &str, inner: f64, outer: f64, power_w: f64) -> JobLight {
    JobLight {
        id: id.into(),
        frame: id.into(),
        power_w,
        color: [1.0; 3],
        shape: LightShape::Annulus {
            inner_radius_m: inner,
            outer_radius_m: outer,
            edge_taper: None,
        },
        radiance: Some(annulus_radiance(power_w, inner, outer)),
    }
}

pub fn camera(id: &str, canonical: &CanonicalCamera) -> JobCamera {
    JobCamera {
        id: id.into(),
        frame: id.into(),
        width: canonical.resolution[0],
        height: canonical.resolution[1],
        focal_px: canonical.focal_px(),
        frame_se3_self: None,
    }
}

/// A target frame at `translation`, facing down (its +Z along world −Z).
pub fn facing_down(translation: Vector3<f64>) -> Isometry3<f64> {
    Isometry3::from_parts(
        Translation3::from(translation),
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
    )
}

pub fn job(
    render: RenderSettings,
    targets: Vec<JobTarget>,
    lights: Vec<JobLight>,
    cameras: Vec<JobCamera>,
    shots: Vec<JobShot>,
) -> RenderJob {
    RenderJob {
        version: JOB_VERSION,
        render,
        meshes: vec![],
        targets,
        lights,
        enclosures: vec![],
        spheres: vec![],
        cameras,
        shots,
        laser_passes: false,
    }
}

pub fn luminance(img: &LinearImage, i: i64, j: i64) -> f64 {
    let k = 3 * (j as usize * img.width as usize + i as usize);
    // Grey scenes: the channels are equal up to noise; their mean.
    (f64::from(img.rgb[k]) + f64::from(img.rgb[k + 1]) + f64::from(img.rgb[k + 2])) / 3.0
}

/// Mean and standard error of `values`.
pub fn mean_se(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}
