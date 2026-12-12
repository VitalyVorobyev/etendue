//! A replay's images calibrated again with another cover model (the cover study, P24f;
//! `docs/measurements/g24_5_cover_study.md`), so that one render serves every model. On a replay
//! `etendue real replay` wrote: `ETENDUE_REPLAY_OUT` names its output folder,
//! `ETENDUE_REPLAY_RUN` the real run it replays, `ETENDUE_REPLAY_COVER_MODEL` the model (`none`,
//! `stated`, `estimate`). `#[ignore]`d (`cargo test -p etendue-cli replay::recalibrate --
//! --ignored --nocapture`).
//!
//! The replay's dataset gets a sibling manifest (`dataset_<model>.toml`) with that cover, and is
//! calibrated exactly as [`super::replay`] calibrates it (the run's configuration changes and
//! device spec), into `run_<model>/`, starting from the replay's detection cache (the images are
//! the same). The calibration against the truth, or its error, is written to
//! `recalibrated_<model>.json` and printed.

use std::path::{Path, PathBuf};

use vision_calibration_dataset::{DatasetSpec, ProblemKind, TargetCoverSpec};

use super::report::{CoverModel, ReplayReport};
use super::{DETECTIONS, DatasetSource, calibrate_replay, read_run, replay_patch};
use crate::load::read_json;
use crate::progress::Control;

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

#[test]
#[ignore = "needs a replay on disk (ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN, ETENDUE_REPLAY_COVER_MODEL)"]
fn recalibrate_with_cover_model() {
    let (Ok(out), Ok(run), Ok(model)) = (
        std::env::var("ETENDUE_REPLAY_OUT"),
        std::env::var("ETENDUE_REPLAY_RUN"),
        std::env::var("ETENDUE_REPLAY_COVER_MODEL"),
    ) else {
        eprintln!("ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_RUN, ETENDUE_REPLAY_COVER_MODEL not set");
        return;
    };
    let out = PathBuf::from(out);
    let model: CoverModel = serde_json::from_value(serde_json::json!(model)).unwrap();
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
    let name = format!("{model:?}").to_lowercase();
    let manifest = data.join(format!("dataset_{name}.toml"));
    std::fs::write(&manifest, toml::to_string(&spec).unwrap()).unwrap();
    let run_dir = out.join(format!("run_{name}"));
    let cached = out.join("run").join(DETECTIONS);
    if cached.is_dir() && !run_dir.join(DETECTIONS).is_dir() {
        copy_dir(&cached, &run_dir.join(DETECTIONS));
    }
    let source = DatasetSource {
        id: None,
        manifest: manifest.to_string_lossy().into_owned(),
    };
    let patch = replay_patch(real.spec.topology, real.config.as_ref()).patch;
    let quiet = Control::new(&|_| {}, None);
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
    let value = match result {
        Ok(c) => serde_json::to_value(&c).unwrap(),
        Err(e) => serde_json::json!({ "error": format!("{e:#}") }),
    };
    let path = out.join(format!("recalibrated_{name}.json"));
    std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
    println!("{}", serde_json::to_string_pretty(&value).unwrap());
}
