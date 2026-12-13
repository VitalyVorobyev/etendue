//! Does a replay's geometry match the real images? (the cover study, P24f;
//! `docs/measurements/g24_5_cover_study.md`). A replay poses the robot at its recorded poses and
//! the cell by the calibration's truth, so each view's camera-to-target pose is the truth's only
//! when the truth explains the recorded poses. Here the real run's detected pixels are set
//! against the truth's projection of the same points at the recorded poses (the twin's ground
//! truth, as the twin builds it): per camera the RMS distance, and how many views lie how far
//! off. `ETENDUE_REPLAY_RUN` names the real run; with `ETENDUE_GEOMETRY_VIEWS` each view's count
//! of real detections is printed too (`real view <capture> <camera>: <n>`, the replay's capture
//! numbering), to set against a replay's. `#[ignore]`d (`cargo test -p etendue-cli
//! replay::geometry -- --ignored --nocapture`).

use std::path::PathBuf;

use serde_json::Value;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_pipeline::dataset_runner::camera_image_sizes;

use etendue_synth::twin::TwinView;

use super::twin;
use crate::calibrate::{RUN_CONFIG, RUN_REPORT, RUN_RESULT, Run, RunConfig};
use crate::load::read_json;

#[test]
#[ignore = "needs a real run on disk (ETENDUE_REPLAY_RUN)"]
fn real_pixels_against_the_truth_at_the_recorded_poses() {
    let Ok(run) = std::env::var("ETENDUE_REPLAY_RUN") else {
        panic!("set ETENDUE_REPLAY_RUN");
    };
    let run = PathBuf::from(run);
    let config: RunConfig = read_json(&run.join(RUN_CONFIG), "run config").unwrap();
    let source = config.real.expect("a real run");
    let kept: Run = read_json(&run.join(RUN_REPORT), "run report").unwrap();
    let report = kept.reports.into_iter().next().unwrap();
    let usable = report.real.as_ref().unwrap().usable_views;
    let spec = DatasetSpec::from_path(source.manifest()).unwrap();
    let base = source.base_dir();
    let sizes = camera_image_sizes(&spec, &base).unwrap();
    let made_by = report
        .real
        .as_ref()
        .and_then(|r| r.calibration_rs.as_deref());
    let spec = crate::real::detector_spec(&spec, config.config.as_ref()).unwrap();
    let views = twin::run_views(&run, &spec, &base, made_by).unwrap();
    let export: Value = read_json(&run.join(RUN_RESULT), "calibration result").unwrap();
    let distortion_aware = crate::real::distortion_aware(&spec);
    twin::check_views(&run, &views, usable, &export, distortion_aware).unwrap();
    let views = views.views;
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let truth = twin::calibrated(spec.topology, &ids, &sizes, &export).unwrap();
    let twin_views: Vec<TwinView> = views
        .iter()
        .map(|v| TwinView {
            base_se3_tcp: v.base_se3_tcp,
            rig_se3_target: None,
            points: v
                .cameras
                .iter()
                .map(|c| {
                    c.as_ref()
                        .map(|c| c.points_3d.iter().map(|p| [p.x, p.y, p.z]).collect())
                })
                .collect(),
            laser: Vec::new(),
        })
        .collect();
    let gt = etendue_synth::twin::twin(spec.topology, &truth.cameras, truth.handeye, &twin_views)
        .unwrap();

    // Per camera Σd², n; per view (camera × capture) the RMS.
    let mut cams = vec![[0.0_f64, 0.0]; ids.len()];
    let mut per_view = Vec::new();
    let print_views = std::env::var("ETENDUE_GEOMETRY_VIEWS").is_ok();
    for (c, (capture, taken)) in gt.captures.iter().zip(&views).enumerate() {
        for (i, g) in capture.views.iter().enumerate() {
            let Some(real) = taken.cameras[i].as_ref() else {
                continue;
            };
            if print_views {
                println!("real view {c:04} {}: {}", ids[i], real.points_2d.len());
            }
            let mut s = [0.0_f64, 0.0];
            for (p, o) in g.points.iter().zip(&real.points_2d) {
                let Some(px) = p.pixel else { continue };
                let d2 = (px[0] - o.x).powi(2) + (px[1] - o.y).powi(2);
                s[0] += d2;
                s[1] += 1.0;
            }
            if s[1] > 0.0 {
                cams[i][0] += s[0];
                cams[i][1] += s[1];
                per_view.push((s[0] / s[1]).sqrt());
            }
        }
    }
    println!("real detections against the truth at the recorded robot poses");
    for (id, c) in ids.iter().zip(&cams) {
        println!(
            "  {id:>6}  {:>6} points  RMS {:>9.3} px",
            c[1],
            (c[0] / c[1]).sqrt()
        );
    }
    let all = cams
        .iter()
        .fold([0.0, 0.0], |a, c| [a[0] + c[0], a[1] + c[1]]);
    println!(
        "     all  {:>6} points  RMS {:>9.3} px",
        all[1],
        (all[0] / all[1]).sqrt()
    );
    per_view.sort_by(f64::total_cmp);
    let q = |f: f64| per_view[((per_view.len() - 1) as f64 * f).round() as usize];
    println!(
        "  per view (camera × capture, {}): median {:.3} px, 90th {:.3} px, max {:.3} px; over 1 px {}, over 10 px {}",
        per_view.len(),
        q(0.5),
        q(0.9),
        q(1.0),
        per_view.iter().filter(|&&r| r > 1.0).count(),
        per_view.iter().filter(|&&r| r > 10.0).count()
    );
}

/// The station's pose in the rig (`rig_se3_station`) of the run in `ETENDUE_REPLAY_RUN`: the
/// cameras' entrance-pupil centroid at its origin, their mean optical axis along +Z, as
/// `placement: auto` puts the light table. Printed as a cell's `{"frame": "rig", "pose": …}`, the
/// same table fixed to the rig whatever the hand-eye mode.
#[test]
#[ignore = "needs a real run on disk (ETENDUE_REPLAY_RUN)"]
fn the_station_in_the_rig() {
    let Ok(run) = std::env::var("ETENDUE_REPLAY_RUN") else {
        panic!("set ETENDUE_REPLAY_RUN");
    };
    let run = PathBuf::from(run);
    let config: RunConfig = read_json(&run.join(RUN_CONFIG), "run config").unwrap();
    let source = config.real.expect("a real run");
    let spec = DatasetSpec::from_path(source.manifest()).unwrap();
    let sizes = camera_image_sizes(&spec, &source.base_dir()).unwrap();
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let export: Value = read_json(&run.join(RUN_RESULT), "calibration result").unwrap();
    let truth = twin::calibrated(spec.topology, &ids, &sizes, &export).unwrap();
    let rig_se3_station = super::station_se3_rig(&truth.cameras).inverse();
    println!(
        "{}",
        serde_json::json!({"frame": "rig", "pose": rig_se3_station})
    );
}
