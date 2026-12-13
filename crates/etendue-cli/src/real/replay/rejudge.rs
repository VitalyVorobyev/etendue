//! A kept replay calibration judged again by the closure check as it stands, without rendering or
//! calibrating: the kept calibration-rs export of a replay's calibration against its truth, the
//! real run's (gate G24.4's restated rotation criterion, `docs/measurements/g24_4_replay_closure.md`).
//! `ETENDUE_REPLAY_OUT` names the replay's output folder (its `gt.json` gives the cameras),
//! `ETENDUE_REPLAY_TRUTH` the real run (`result.json`, `report.json`), `ETENDUE_REPLAY_TAGS` the
//! replay's run folders in it, comma-separated (default `run`). `#[ignore]`d; prints one JSON
//! line per run (`cargo test -p etendue-cli --lib replay::rejudge -- --ignored --nocapture`).

use std::path::PathBuf;

use etendue_synth::dataset::GroundTruth;
use serde_json::{Value, json};
use vision_calibration_dataset::ProblemKind;

use super::report::{Closure, compare};
use crate::calibrate::{RUN_REPORT, RUN_RESULT, Run, Workflow};
use crate::load::read_json;
use crate::real::twin;

fn topology(w: Workflow) -> ProblemKind {
    match w {
        Workflow::SingleCamHandeye => ProblemKind::SingleCamHandeye,
        Workflow::RigHandeye => ProblemKind::RigHandeye,
        Workflow::RigHandeyeLaserline => ProblemKind::RigHandeyeLaserline,
        Workflow::RigLaserlineDevice => ProblemKind::RigLaserlineDevice,
        other => panic!("a {other} run has no hand-eye to judge"),
    }
}

/// A run folder's workflow, residuals and export.
fn kept(dir: &std::path::Path) -> (Workflow, crate::calibrate::Residuals, Value) {
    let run: Run = read_json(&dir.join(RUN_REPORT), "run report").unwrap();
    let report = run.reports.into_iter().next().expect("a report");
    let export = read_json(&dir.join(RUN_RESULT), "calibration result").unwrap();
    (report.workflow, report.residuals, export)
}

#[test]
#[ignore = "needs a kept replay (ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_TRUTH)"]
fn rejudge_kept_replay() {
    let (Ok(out), Ok(truth)) = (
        std::env::var("ETENDUE_REPLAY_OUT"),
        std::env::var("ETENDUE_REPLAY_TRUTH"),
    ) else {
        eprintln!("ETENDUE_REPLAY_OUT, ETENDUE_REPLAY_TRUTH not set: skipped");
        return;
    };
    let out = PathBuf::from(out);
    let gt: GroundTruth = read_json(&out.join("gt.json"), "ground truth").unwrap();
    let ids: Vec<String> = gt.cameras.iter().map(|c| c.id.clone()).collect();
    let sizes: Vec<[u32; 2]> = gt.cameras.iter().map(|c| c.resolution).collect();
    let (workflow, _, export) = kept(&PathBuf::from(truth));
    let truth = twin::calibrated(topology(workflow), &ids, &sizes, &export).unwrap();
    let tags = std::env::var("ETENDUE_REPLAY_TAGS").unwrap_or_else(|_| "run".into());
    for tag in tags.split(',') {
        let (workflow, residuals, export) = kept(&out.join(tag));
        let estimate = twin::calibrated(topology(workflow), &ids, &sizes, &export).unwrap();
        let c = compare(&estimate, &truth, true, (&residuals).into(), None).unwrap();
        let reference = c.reference_camera.as_ref().and_then(|r| {
            c.cameras
                .iter()
                .find(|e| &e.camera == r)
                .map(|e| [e.intrinsics_px[2], e.intrinsics_px[3]])
        });
        let closure = Closure::of(&c);
        println!(
            "REJUDGE {}",
            json!({
                "tag": tag,
                "reprojection_rms_px": c.residuals.rms_px,
                "handeye": c.handeye,
                "handeye_position_mm": c.handeye_position_mm,
                "handeye_lever_m": c.handeye_lever_m,
                "reference_camera": c.reference_camera,
                "reference_delta_c_px": reference,
                "principal_point_rotation_deg": c.principal_point_rotation_deg,
                "handeye_invariant": c.handeye_invariant,
                "closure": closure,
            })
        );
    }
}
