//! A replay's images calibrated again with another cover model (the cover study, P24f;
//! `docs/measurements/g24_5_cover_study.md`) or other detector settings (calibration-rs 1.2.0's
//! distortion-aware ring-grid pass, `docs/measurements/g24_4_replay_closure.md`), so that one
//! render serves every setting. On a replay `etendue real replay` wrote: `ETENDUE_REPLAY_OUT`
//! names its output folder, `ETENDUE_REPLAY_RUN` the real run it replays;
//! `ETENDUE_REPLAY_COVER_MODEL` the cover model (`none`, `stated`, `estimate`; default `none`),
//! `ETENDUE_REPLAY_DETECTOR` changes to the detector settings (JSON, as a configuration's
//! `detector` part, e.g. `{"ringgrid": {"distortion_aware": {}}}`), `ETENDUE_REPLAY_TAG` the
//! outputs' name (default: the cover model's), `ETENDUE_REPLAY_FRESH=1` detects afresh instead of
//! starting from the replay's detection cache (for run times). `#[ignore]`d (`cargo test -p
//! etendue-cli replay::recalibrate -- --ignored --nocapture`).
//!
//! The replay's dataset gets a sibling manifest (`dataset_<tag>.toml`) with that cover, and is
//! calibrated exactly as [`super::replay`] calibrates it (the run's configuration changes, with
//! the detector changes laid over, and device spec), into `run_<tag>/`. Written to
//! `recalibrated_<tag>.json` and printed: the calibration against the truth (or its error), its
//! run time, a distortion-aware run's first pass, and per camera the detections the result used
//! against their true pixels: RMS, and the mean radial offset from the truth's principal point
//! (negative: towards it) and the tangential RMS.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use etendue_synth::dataset::GroundTruth;
use nalgebra::Point3;
use serde_json::{Value, json};
use vision_calibration_core::CameraParams;
use vision_calibration_dataset::{DatasetSpec, ProblemKind, TargetCoverSpec};
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::dataset_runner::{
    Detection, detection_detail, detection_detail_through,
};

use super::images::Lookup;
use super::report::{CoverModel, ReplayReport};
use super::target::{ReplayTarget, replay_target};
use super::{DETECTIONS, DatasetSource, calibrate_replay, read_run, replay_patch};
use crate::calibrate::{RUN_REPORT, Run};
use crate::load::read_json;
use crate::progress::Control;
use crate::real::{DETECTOR, detector_spec};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Camera `camera`'s detections in the images of `gt` (through `lens` when given) against their
/// true pixels.
fn detections(
    data: &Path,
    spec: &DatasetSpec,
    gt: &GroundTruth,
    target: &ReplayTarget,
    camera: usize,
    cache: &FsDetectionCache,
    lens: Option<&CameraParams>,
) -> Value {
    let lookup = Lookup::new(target);
    let k = &gt.cameras[camera].params.intrinsics;
    let (cx, cy) = (k.cx, k.cy);
    let (mut detected, mut expected, mut matched) = (0usize, 0usize, 0usize);
    let (mut sq, mut radial, mut tangential) = (0.0, 0.0, 0.0);
    for capture in &gt.captures {
        let view = &capture.views[camera];
        let truth: HashMap<usize, [f64; 2]> = view
            .points
            .iter()
            .filter(|p| p.visible())
            .filter_map(|p| Some((p.point, p.pixel?)))
            .collect();
        expected += truth.len();
        let image = Path::new(&view.image);
        let detection = Detection::Cached(cache);
        let detail = match lens {
            Some(l) => detection_detail_through(spec, data, camera, image, detection, l),
            None => detection_detail(spec, data, camera, image, detection),
        }
        .unwrap();
        detected += detail.features.len();
        for f in &detail.features {
            let [x, y, z] = f.world_xyz;
            let at = target.etendue_se3_calibration * Point3::new(x, y, z);
            let Some(p) = lookup.find(&at).and_then(|i| truth.get(&i)) else {
                continue;
            };
            let (dx, dy) = (f.image_xy[0] - p[0], f.image_xy[1] - p[1]);
            let (ux, uy) = (p[0] - cx, p[1] - cy);
            let n = ux.hypot(uy).max(1e-9);
            let t = (-dx * uy + dy * ux) / n;
            sq += dx * dx + dy * dy;
            radial += (dx * ux + dy * uy) / n;
            tangential += t * t;
            matched += 1;
        }
    }
    let m = matched.max(1) as f64;
    json!({
        "camera": gt.cameras[camera].id,
        "detected": detected,
        "expected": expected,
        "matched": matched,
        "rms_px": (sq / m).sqrt(),
        "radial_mean_px": radial / m,
        "tangential_rms_px": (tangential / m).sqrt(),
    })
}

#[test]
#[ignore = "needs a replay on disk (ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN)"]
#[allow(clippy::too_many_lines)]
fn recalibrate_with_cover_model() {
    let (Ok(out), Ok(run)) = (
        std::env::var("ETENDUE_REPLAY_OUT"),
        std::env::var("ETENDUE_REPLAY_RUN"),
    ) else {
        eprintln!("ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN not set");
        return;
    };
    let out = PathBuf::from(out);
    let model: CoverModel = std::env::var("ETENDUE_REPLAY_COVER_MODEL")
        .map_or(CoverModel::None, |m| {
            serde_json::from_value(json!(m)).unwrap()
        });
    let detector: Option<Value> = std::env::var("ETENDUE_REPLAY_DETECTOR")
        .ok()
        .map(|d| serde_json::from_str(&d).unwrap());
    let report: ReplayReport = read_json(&out.join(super::REPLAY_REPORT), "replay report").unwrap();
    let real = read_run(Path::new(&run)).unwrap();
    let thickness = report.cover.cell_thickness_m;
    let index = match &report.cell.surface {
        super::CellSurface::Surface(s) => s.cover.as_ref().map(|c| c.refractive_index),
        super::CellSurface::File(_) => None,
    };
    let cover = match (model, thickness, index) {
        (CoverModel::None, ..) => None,
        (CoverModel::Stated, Some(t), Some(n)) => {
            Some(TargetCoverSpec::stated(t).with_refractive_index(n))
        }
        (CoverModel::Estimate, Some(t), Some(n)) => {
            Some(TargetCoverSpec::estimated(t).with_refractive_index(n))
        }
        _ => panic!("the cell has no inline cover to model"),
    };
    let data = out.join("dataset");
    let mut spec = DatasetSpec::from_path(data.join("dataset.toml")).unwrap();
    spec.target_cover = cover;
    let name =
        std::env::var("ETENDUE_REPLAY_TAG").unwrap_or_else(|_| format!("{model:?}").to_lowercase());
    let manifest = data.join(format!("dataset_{name}.toml"));
    std::fs::write(&manifest, toml::to_string(&spec).unwrap()).unwrap();
    let run_dir = out.join(format!("run_{name}"));
    let cached = out.join("run").join(DETECTIONS);
    let fresh = std::env::var("ETENDUE_REPLAY_FRESH").as_deref() == Ok("1");
    if !fresh && cached.is_dir() && !run_dir.join(DETECTIONS).is_dir() {
        copy_dir(&cached, &run_dir.join(DETECTIONS));
    }
    let source = DatasetSource {
        id: None,
        manifest: manifest.to_string_lossy().into_owned(),
    };
    let mut patch = replay_patch(real.spec.topology, real.config.as_ref()).patch;
    if let Some(d) = &detector {
        let p = patch.get_or_insert_with(|| json!({}));
        let mut merged = p.get(DETECTOR).cloned().unwrap_or_else(|| json!({}));
        crate::calibrate::merge(&mut merged, d);
        p[DETECTOR] = merged;
    }
    let quiet = Control::new(&|_| {}, None);
    let start = Instant::now();
    let result = calibrate_replay(
        &real,
        &source,
        patch.as_ref(),
        &run_dir,
        ProblemKind::RigHandeye,
        true,
        match model {
            CoverModel::Estimate => thickness,
            _ => None,
        },
        &quiet,
    );
    let seconds = start.elapsed().as_secs_f64();
    let first_pass = result
        .as_ref()
        .ok()
        .and_then(|_| read_json::<Run>(&run_dir.join(RUN_REPORT), "run report").ok())
        .and_then(|r| r.reports.into_iter().next())
        .and_then(|r| r.real)
        .and_then(|s| s.first_pass);
    let gt: GroundTruth = read_json(&out.join("gt.json"), "ground truth").unwrap();
    let spec = detector_spec(&spec, patch.as_ref()).unwrap();
    let target = replay_target(&spec.target).unwrap();
    let cache = FsDetectionCache::new(run_dir.join(DETECTIONS));
    let cameras: Vec<Value> = (0..gt.cameras.len())
        .map(|c| {
            let lens = first_pass
                .as_ref()
                .and_then(|f| f.detection_lens(c).unwrap());
            detections(&data, &spec, &gt, &target, c, &cache, lens.as_ref())
        })
        .collect();
    let value = json!({
        "tag": name,
        "detector": detector,
        "seconds": seconds,
        "calibration": match &result {
            Ok(c) => serde_json::to_value(c).unwrap(),
            Err(e) => json!({ "error": format!("{e:#}") }),
        },
        "first_pass": first_pass,
        "detections": cameras,
    });
    let path = out.join(format!("recalibrated_{name}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
    println!("{}", serde_json::to_string_pretty(&value).unwrap());
}
