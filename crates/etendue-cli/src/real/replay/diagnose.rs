//! Diagnostics of a replay's closure (G24.4, note 2 of its record), on a replay
//! `etendue real replay` wrote with its images: `ETENDUE_REPLAY_OUT` names its output folder,
//! `ETENDUE_REPLAY_RUN` the real run it replays. Both tests are `#[ignore]`d and print their
//! aggregate numbers (`cargo test -p etendue-cli replay::diagnose -- --ignored --nocapture`).
//!
//! - [`gt_pixel_closure`] (check A): the replay calibrated exactly as [`super::replay`] does it
//!   (the run's configuration and device spec, the replay's detection cache), but each feature the
//!   detector found carries its ground-truth pixel instead of the detector's, optionally with
//!   Gaussian noise (`ETENDUE_REPLAY_NOISE_PX` per axis, `ETENDUE_REPLAY_SEEDS` seeds, 16 by
//!   default): same views, same features, same geometry. `ETENDUE_REPLAY_NOISE_PX=repeat` takes
//!   the replay's random detection error, its repeatability against a second render
//!   (`ETENDUE_REPLAY_PAIR`, [`super::repeatability`]); the seeds' RMS hand-eye errors are then
//!   the pose set's noise-driven σ_t, σ_r of gate G24.4 (ii). `auto` takes the replay's whole
//!   detection error instead (its report's detections against true pixels, pooled over the
//!   cameras, /√2 per axis): an upper bound, as if all of it were noise. `ETENDUE_REPLAY_PIXELS=detector` keeps the detector's pixels, which
//!   must give the replay's own closure.
//! - [`centre_bias`] (check B): each detected ring's error (detection − ground truth, the
//!   projection of the ring's centre) against what the ring's projection predicts: the centre of
//!   the ellipse fitted to its projected outer and inner edges (360 points each through the
//!   calibrated model) minus the projected centre, and the projective centre of those two conics
//!   (exact for a pinhole; off only through distortion) minus the projected centre.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, observe};
use nalgebra::{DMatrix, Isometry3, Matrix2, Matrix3, Point3, Vector2, Vector3};
use vision_calibration_core::CameraModel;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_detect::{
    CacheError, CacheKey, CachedFeatures, DetectionCache, FsDetectionCache,
};
use vision_calibration_pipeline::dataset_runner::{Detection, detection_detail};

use super::images::Lookup;
use super::target::{ReplayTarget, replay_target};
use super::{DETECTIONS, DatasetSource, RealRun, compare_replay, read_run, replay_patch};
use crate::load::read_json;
use crate::progress::Control;
use crate::real::run::calibrate_cached;

/// A replay on disk.
pub(super) struct Replay {
    real: RealRun,
    out: PathBuf,
    pub(super) data: PathBuf,
    source: DatasetSource,
    pub(super) spec: DatasetSpec,
    pub(super) gt: GroundTruth,
    pub(super) target: ReplayTarget,
    pub(super) detections: PathBuf,
}

pub(super) fn open() -> Option<Replay> {
    let (Ok(out), Ok(run)) = (
        std::env::var("ETENDUE_REPLAY_OUT"),
        std::env::var("ETENDUE_REPLAY_RUN"),
    ) else {
        eprintln!("ETENDUE_REPLAY_OUT and ETENDUE_REPLAY_RUN not set: skipped");
        return None;
    };
    let out = PathBuf::from(out);
    let data = out.join("dataset");
    let manifest = data.join("dataset.toml");
    let spec = DatasetSpec::from_path(&manifest).unwrap();
    let target = replay_target(&spec.target).unwrap();
    Some(Replay {
        real: read_run(Path::new(&run)).unwrap(),
        source: DatasetSource {
            id: None,
            manifest: manifest.to_string_lossy().into_owned(),
        },
        gt: read_json(&out.join("gt.json"), "ground truth").unwrap(),
        detections: out.join("run").join(DETECTIONS),
        out,
        data,
        spec,
        target,
    })
}

/// The ground-truth (or observed) pixel of each target point, by image content hash.
type Pixels = HashMap<u64, HashMap<usize, [f64; 2]>>;

fn image_hash(path: &Path) -> u64 {
    let bytes = std::fs::read(path).unwrap();
    CacheKey::from_inputs(&bytes, "image", &()).image_hash
}

fn pixels(r: &Replay, noise: Option<ObservationNoise>) -> Pixels {
    let observed = noise.map(|n| observe(&r.gt, &n));
    let mut out = Pixels::new();
    for (c, capture) in r.gt.captures.iter().enumerate() {
        for (k, view) in capture.views.iter().enumerate() {
            let by_point: HashMap<usize, [f64; 2]> = match &observed {
                Some(o) => o.captures[c].views[k]
                    .points
                    .iter()
                    .map(|p| (p.point, p.pixel))
                    .collect(),
                None => view
                    .points
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| Some((i, p.pixel.filter(|_| p.visible())?)))
                    .collect(),
            };
            out.insert(image_hash(&r.data.join(&view.image)), by_point);
        }
    }
    out
}

/// The replay's detections, each feature's pixel replaced by its point's in `pixels` (`None`:
/// the detector's own).
struct Substituted<'a> {
    inner: FsDetectionCache,
    pixels: Option<Pixels>,
    lookup: Lookup,
    target: &'a ReplayTarget,
    counts: std::sync::Mutex<[usize; 2]>,
}

impl DetectionCache for Substituted<'_> {
    fn get(&self, key: &CacheKey) -> Result<Option<CachedFeatures>, CacheError> {
        let cached = self
            .inner
            .get(key)?
            .expect("the replay's detection cache holds every image");
        let Some(pixels) = &self.pixels else {
            return Ok(Some(cached));
        };
        let by_point = pixels.get(&key.image_hash).expect("an image of the replay");
        let n = cached.features.len();
        let features: Vec<_> = cached
            .features
            .into_iter()
            .filter_map(|mut f| {
                let [x, y, z] = f.world_xyz;
                let p = self.target.etendue_se3_calibration * Point3::new(x, y, z);
                f.image_xy = *by_point.get(&self.lookup.find(&p)?)?;
                Some(f)
            })
            .collect();
        let mut counts = self.counts.lock().unwrap();
        counts[0] += features.len();
        counts[1] += n - features.len();
        Ok(Some(CachedFeatures::new(features)))
    }

    fn put(&self, _: &CacheKey, _: &CachedFeatures) -> Result<(), CacheError> {
        panic!("a substituted cache detects nothing")
    }
}

/// Calibrates as the replay does with `pixels`, prints the errors against the truth and returns
/// the hand-eye's `[mm, °]` and the rig position's mm (`None`: the calibration failed).
fn calibrate(r: &Replay, pixels: Option<Pixels>, label: &str) -> Option<[f64; 3]> {
    let cache = Substituted {
        inner: FsDetectionCache::new(&r.detections),
        pixels,
        lookup: Lookup::new(&r.target),
        target: &r.target,
        counts: std::sync::Mutex::new([0, 0]),
    };
    let patch = replay_patch(r.real.spec.topology, r.real.config.as_ref()).patch;
    let report = |_| {};
    let ctl = Control::new(&report, None);
    let scratch = tempdir();
    let run = calibrate_cached(
        &r.source,
        patch.as_ref(),
        r.real.device_spec.as_deref(),
        &scratch,
        &cache,
        &ctl,
    );
    let [used, dropped] = *cache.counts.lock().unwrap();
    match run.and_then(|run| compare_replay(&r.real, &run, r.real.spec.topology, true, None)) {
        Ok(c) => {
            let focal = c
                .cameras
                .iter()
                .map(|e| e.intrinsics_px[0].abs().max(e.intrinsics_px[1].abs()))
                .fold(0.0, f64::max);
            println!(
                "{label}: {used} features ({dropped} unmatched); reprojection RMS {:.3e} px; \
                 hand-eye {:.3e} mm {:.3e}° (rig position {:.3e} mm); worst focal error {:.3e} px",
                c.residuals.rms_px, c.handeye[1], c.handeye[0], c.handeye_position_mm, focal
            );
            Some([c.handeye[1], c.handeye[0], c.handeye_position_mm])
        }
        Err(e) => {
            println!("{label}: {used} features; calibration failed: {e:#}");
            None
        }
    }
}

/// The replay's detection error per axis: its report's per-camera RMS of the detections
/// against their true pixels, pooled by feature count, over √2.
fn detection_sigma(r: &Replay) -> f64 {
    let report: serde_json::Value = read_json(&r.out.join("replay_report.json"), "report").unwrap();
    let (mut ss, mut n) = (0.0, 0.0);
    for c in report["cameras"].as_array().unwrap() {
        if let (Some(rms), Some(k)) = (
            c["detection_rms_px"].as_f64(),
            c["features_detected"].as_f64(),
        ) {
            ss += rms * rms * k;
            n += k;
        }
    }
    (ss / n / 2.0).sqrt()
}

fn tempdir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("etendue-diagnose-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
#[ignore = "needs a replay on disk (ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN)"]
fn gt_pixel_closure() {
    let Some(r) = open() else { return };
    if std::env::var("ETENDUE_REPLAY_PIXELS").as_deref() == Ok("detector") {
        calibrate(&r, None, "detector pixels");
        return;
    }
    let sigma: f64 = match std::env::var("ETENDUE_REPLAY_NOISE_PX").as_deref() {
        Err(_) => 0.0,
        Ok("auto") => detection_sigma(&r),
        Ok("repeat") => {
            let pair = std::env::var("ETENDUE_REPLAY_PAIR").expect("ETENDUE_REPLAY_PAIR");
            super::repeatability::repeatability(&r, Path::new(&pair))[0]
        }
        Ok(s) => s.parse().unwrap(),
    };
    if sigma == 0.0 {
        calibrate(&r, Some(pixels(&r, None)), "ground-truth pixels");
        return;
    }
    let seeds: u64 = std::env::var("ETENDUE_REPLAY_SEEDS").map_or(16, |s| s.parse().unwrap());
    let mut errors = Vec::new();
    for seed in 0..seeds {
        let noise = ObservationNoise {
            pixel_sigma_px: sigma,
            seed,
            ..ObservationNoise::default()
        };
        errors.extend(calibrate(
            &r,
            Some(pixels(&r, Some(noise))),
            &format!("ground truth + {sigma:.4} px/axis, seed {seed}"),
        ));
    }
    let rms = |i: usize| {
        (errors.iter().map(|e: &[f64; 3]| e[i] * e[i]).sum::<f64>() / errors.len() as f64).sqrt()
    };
    println!(
        "σ {sigma:.4} px/axis, {} of {seeds} seeds calibrated: RMS hand-eye σ_t {:.4} mm, σ_r \
         {:.5}°, rig position {:.4} mm",
        errors.len(),
        rms(0),
        rms(1),
        rms(2)
    );
}

/// The conic through `points` (least squares, Hartley-normalised).
fn fit_conic(points: &[Vector2<f64>]) -> Matrix3<f64> {
    let n = points.len() as f64;
    let mean = points.iter().sum::<Vector2<f64>>() / n;
    let s = (points
        .iter()
        .map(|p| (p - mean).norm_squared())
        .sum::<f64>()
        / n)
        .sqrt();
    let rows: Vec<f64> = points
        .iter()
        .flat_map(|p| {
            let q = (p - mean) / s;
            [q.x * q.x, q.x * q.y, q.y * q.y, q.x, q.y, 1.0]
        })
        .collect();
    let a = DMatrix::from_row_slice(points.len(), 6, &rows);
    let v = a.svd(false, true).v_t.unwrap();
    let c = v.row(v.nrows() - 1);
    let qn = Matrix3::new(
        c[0],
        c[1] / 2.0,
        c[3] / 2.0,
        c[1] / 2.0,
        c[2],
        c[4] / 2.0,
        c[3] / 2.0,
        c[4] / 2.0,
        c[5],
    );
    let t = Matrix3::new(
        1.0 / s,
        0.0,
        -mean.x / s,
        0.0,
        1.0 / s,
        -mean.y / s,
        0.0,
        0.0,
        1.0,
    );
    t.transpose() * qn * t
}

/// An ellipse's centre.
fn conic_centre(q: &Matrix3<f64>) -> Vector2<f64> {
    let a = Matrix2::new(q[(0, 0)], q[(0, 1)], q[(1, 0)], q[(1, 1)]);
    -a.try_inverse().unwrap() * Vector2::new(q[(0, 2)], q[(1, 2)])
}

/// The image of the common centre of two concentric circles from their image conics: the
/// eigenvector of `inner⁻¹ · outer` of its simple eigenvalue.
fn projective_centre(outer: &Matrix3<f64>, inner: &Matrix3<f64>) -> Vector2<f64> {
    let m = inner.try_inverse().unwrap() * outer;
    let l = m.eigenvalues().expect("real eigenvalues");
    let simple = (0..3)
        .max_by(|&i, &j| {
            let gap = |k: usize| {
                (0..3)
                    .filter(|&o| o != k)
                    .map(|o| (l[k] - l[o]).abs())
                    .fold(f64::MAX, f64::min)
            };
            gap(i).total_cmp(&gap(j))
        })
        .unwrap();
    let v = (m - Matrix3::identity() * l[simple])
        .svd(false, true)
        .v_t
        .unwrap();
    let c: Vector3<f64> = v.row(2).transpose();
    Vector2::new(c.x / c.z, c.y / c.z)
}

/// The projected circle of radius `r` about `centre` (target frame, in its plane).
fn edge(
    model: &CameraModel,
    c_se3_t: &Isometry3<f64>,
    centre: &Point3<f64>,
    r: f64,
) -> Vec<Vector2<f64>> {
    (0..360)
        .filter_map(|k| {
            let a = f64::from(k).to_radians();
            let p = centre + Vector3::new(r * a.cos(), r * a.sin(), 0.0);
            model
                .project_point_c(&(c_se3_t * p).coords)
                .map(|q| q.coords)
        })
        .collect()
}

/// Detection errors against one prediction.
#[derive(Default)]
struct Fit {
    dd: f64,
    pp: f64,
    dp: f64,
    rr: f64,
    sum_d: Vector2<f64>,
    sum_p: Vector2<f64>,
    n: usize,
}

impl Fit {
    fn add(&mut self, d: Vector2<f64>, p: Vector2<f64>) {
        self.dd += d.norm_squared();
        self.pp += p.norm_squared();
        self.dp += d.dot(&p);
        self.rr += (d - p).norm_squared();
        self.sum_d += d;
        self.sum_p += p;
        self.n += 1;
    }

    fn line(&self, what: &str) -> String {
        let n = self.n as f64;
        // Pearson over the stacked components.
        let (md, mp) = (self.sum_d.sum() / (2.0 * n), self.sum_p.sum() / (2.0 * n));
        let cov = self.dp / (2.0 * n) - md * mp;
        let sd = (self.dd / (2.0 * n) - md * md).sqrt();
        let sp = (self.pp / (2.0 * n) - mp * mp).sqrt();
        let slope = self.dp / self.pp;
        let after_slope = (self.dd - self.dp * self.dp / self.pp) / n;
        format!(
            "{what}: prediction RMS {:.4} px, corr {:.3}, slope {:.3}, \
             RMS left {:.4} px (− prediction) {:.4} px (− slope·prediction)",
            (self.pp / n).sqrt(),
            cov / (sd * sp),
            slope,
            (self.rr / n).sqrt(),
            after_slope.max(0.0).sqrt()
        )
    }
}

#[test]
#[ignore = "needs a replay on disk (ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN)"]
fn centre_bias() {
    let Some(r) = open() else { return };
    let print = r.target.print.as_ref().expect("a ring grid");
    let [r0, _, _, r3] = print.ink_radii_mm.map(|v| v * 1e-3);
    let cache = FsDetectionCache::new(&r.detections);
    let lookup = Lookup::new(&r.target);
    let (mut outer, mut inner, mut projective) = (Fit::default(), Fit::default(), Fit::default());
    let (mut mean_d, mut diameter, mut worst_gt) = (Vector2::zeros(), 0.0, 0.0f64);
    for (k, camera) in r.gt.cameras.iter().enumerate() {
        let model = camera.params.build().unwrap();
        let (mut o, mut i, mut p) = (Fit::default(), Fit::default(), Fit::default());
        for capture in &r.gt.captures {
            let view = &capture.views[k];
            let c_se3_t = view.world_se3_camera.inverse() * capture.world_se3_target;
            let detail = detection_detail(
                &r.spec,
                &r.data,
                k,
                Path::new(&view.image),
                Detection::Cached(&cache),
            )
            .unwrap();
            for f in &detail.features {
                let [x, y, z] = f.world_xyz;
                let Some(point) =
                    lookup.find(&(r.target.etendue_se3_calibration * Point3::new(x, y, z)))
                else {
                    continue;
                };
                let Some(gt) = view.points[point].pixel else {
                    continue;
                };
                let gt = Vector2::from(gt);
                let centre = r.target.points[point].xyz();
                let projected = model
                    .project_point_c(&(c_se3_t * centre).coords)
                    .unwrap()
                    .coords;
                worst_gt = worst_gt.max((projected - gt).norm());
                let (eo, ei) = (
                    edge(&model, &c_se3_t, &centre, r3),
                    edge(&model, &c_se3_t, &centre, r0),
                );
                let (qo, qi) = (fit_conic(&eo), fit_conic(&ei));
                let d = Vector2::from(f.image_xy) - gt;
                o.add(d, conic_centre(&qo) - gt);
                i.add(d, conic_centre(&qi) - gt);
                p.add(d, projective_centre(&qo, &qi) - gt);
                mean_d += d;
                let (lo, hi) = eo.iter().fold(
                    (Vector2::repeat(f64::MAX), Vector2::repeat(f64::MIN)),
                    |(lo, hi), q| (lo.inf(q), hi.sup(q)),
                );
                diameter += 0.5 * ((hi - lo).x + (hi - lo).y);
            }
        }
        println!("{} ({} rings)", camera.id, o.n);
        println!("  {}", o.line("outer ellipse"));
        println!("  {}", i.line("inner ellipse"));
        println!("  {}", p.line("projective centre"));
        for (all, one) in [(&mut outer, o), (&mut inner, i), (&mut projective, p)] {
            all.dd += one.dd;
            all.pp += one.pp;
            all.dp += one.dp;
            all.rr += one.rr;
            all.sum_d += one.sum_d;
            all.sum_p += one.sum_p;
            all.n += one.n;
        }
    }
    let n = outer.n as f64;
    println!(
        "all ({} rings, outer diameter {:.1} px mean): detection − gt RMS {:.4} px, mean ({:.4}, {:.4}) px; \
         projected centre vs gt ≤ {worst_gt:.1e} px",
        outer.n,
        diameter / n,
        (outer.dd / n).sqrt(),
        mean_d.x / n,
        mean_d.y / n
    );
    println!("  {}", outer.line("outer ellipse"));
    println!("  {}", inner.line("inner ellipse"));
    println!("  {}", projective.line("projective centre"));
}
