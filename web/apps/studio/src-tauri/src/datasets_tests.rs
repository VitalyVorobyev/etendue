use std::path::{Path, PathBuf};

use etendue_cli::detect::{Check, Feature, FeatureCapture, FeatureView, Features, ViewStatus};
use etendue_cli::progress::Control;
use etendue_cli::read_json;

use super::*;
use crate::pipeline::{self, DatasetRequest, Outcome};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

/// The ground truth of `examples/closed_loop_ur5e` (24 captures, two cameras) in `dir`.
fn ground_truth(dir: &Path) {
    let example = repo().join("examples/closed_loop_ur5e");
    let request = DatasetRequest {
        scene: read_json(&example.join("scene.json"), "scene").unwrap(),
        origin: Some(example.join("scene.json")),
        scenario: read_json(&example.join("scenario.json"), "scenario").unwrap(),
        output: dir.to_owned(),
        render: false,
        samples: 16,
        supersample: 1.0,
        sensor: None,
        ringgrid_photometric: false,
        detector: None,
        scratch: false,
        reuse: None,
        photometric: None,
        cameras: vec![],
        cpu: false,
        blender: None,
        allow_blender_version: false,
        pin_dir: None,
    };
    let outcome = pipeline::generate(&request, &Control::new(&|_| {}, None));
    assert!(matches!(outcome, Outcome::Ok(_)), "{outcome:?}");
}

/// A detection of `cam_left` at the first capture: its visible truth, 0.25 px to the right.
fn features(dir: &Path) -> Features {
    let gt: serde_json::Value = read_json(&dir.join("gt.json"), "gt").unwrap();
    let capture = &gt["captures"][0];
    let points: Vec<Feature> = capture["views"][0]["points"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p.get("occluded").is_none() && p.get("pixel").is_some())
        .map(|p| Feature {
            point: p["point"].as_u64().unwrap() as usize,
            pixel: [
                p["pixel"][0].as_f64().unwrap() + 0.25,
                p["pixel"][1].as_f64().unwrap(),
            ],
        })
        .collect();
    let view = |camera: &str, points: Vec<Feature>| FeatureView {
        camera: camera.into(),
        image: format!("images/{camera}/{}.png", capture["id"].as_str().unwrap()),
        status: if points.is_empty() {
            ViewStatus::NoBoard
        } else {
            ViewStatus::Ok
        },
        reason: None,
        points,
        check: Check::default(),
    };
    Features {
        version: etendue_cli::detect::FEATURES_VERSION,
        kind: "chessboard".into(),
        detector: "test detector".into(),
        detector_settings: None,
        captures: vec![FeatureCapture {
            id: capture["id"].as_str().unwrap().into(),
            views: vec![view("cam_left", points), view("cam_right", vec![])],
        }],
    }
}

/// The first two capture ids of the ground truth in `dir`.
fn first_captures(dir: &Path) -> [String; 2] {
    let gt: serde_json::Value = read_json(&dir.join("gt.json"), "gt").unwrap();
    [0, 1].map(|i| gt["captures"][i]["id"].as_str().unwrap().to_owned())
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_rendered_dataset_reads_with_its_detections_render_and_calibration() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ground_truth(dir);
    let found = features(dir);
    write(
        &dir.join("features.json"),
        &serde_json::to_string(&found).unwrap(),
    );
    let [a, b] = first_captures(dir);
    for name in [
        format!("{a}.png"),
        format!("{a}_laser.png"),
        format!("{b}.png"),
        "notes.txt".to_owned(),
    ] {
        write(&dir.join("images/cam_left").join(name), "png");
    }
    write(
        &dir.join("job.json"),
        r#"{"version": 5, "render": {"samples": 64, "photometric": true},
            "lights": [{"id": "table", "frame": "table", "power_w": 6.5}], "shots": []}"#,
    );
    // Residuals of 3 and 4 px (cam_left) and 0 (cam_right): RMS √12.5 and 0.
    write(
        &dir.join("calibration.json"),
        r#"{"reports": [{"cameras": ["cam_left", "cam_right"], "residuals": {"features": [
            {"camera": "cam_left", "capture": "c", "point": 0, "observed_px": [3, 0], "projected_px": [0, 0]},
            {"camera": "cam_left", "capture": "c", "point": 1, "observed_px": [0, 4], "projected_px": [0, 0]},
            {"camera": "cam_right", "capture": "c", "point": 0, "observed_px": [1, 1], "projected_px": [1, 1]}
        ]}}]}"#,
    );

    let cache = DatasetCache::default();
    let index = index(&cache, dir).unwrap();
    assert!(index.problems.is_empty(), "{:?}", index.problems);
    assert_eq!(index.cameras, ["cam_left", "cam_right"]);
    // When the ground truth was written (Generate says so before it replaces the dataset).
    assert!(
        index.written_ms.is_some_and(|ms| ms > 1.7e12),
        "{:?}",
        index.written_ms
    );
    assert_eq!(index.captures.len(), 24);
    assert_eq!(index.captures[0].id, a);
    let mut both = vec![a.clone(), b.clone()];
    both.sort();
    assert_eq!(index.images[0].target, both);
    assert_eq!(index.images[0].laser, std::slice::from_ref(&a));
    assert!(index.images[1].target.is_empty());
    assert_eq!(index.detector.as_deref(), Some("test detector"));
    assert_eq!(index.detection.len(), 2);
    // What a camera is expected to find is the points in view, fewer than every point that projects.
    assert_eq!(index.in_view.len(), 2);
    assert_eq!(
        index.in_view.iter().map(|c| c.points).sum::<usize>(),
        index.visible
    );
    assert!(index.in_view[0].points > 0);
    let render = index.render.as_ref().unwrap();
    assert_eq!(render.samples, 64);
    assert_eq!(render.lights[0].id, "table");
    assert!(index.photometric.is_none());
    assert_eq!(index.calibration.len(), 2);
    assert!((index.calibration[0].rms_px - 12.5f64.sqrt()).abs() < 1e-12);
    assert_eq!(index.calibration[1].rms_px, 0.0);

    let marks = capture(&cache, dir, &a).unwrap();
    let left = &marks.views[0];
    assert_eq!(left.camera, "cam_left");
    assert_eq!(left.detected.len(), found.captures[0].views[0].points.len());
    assert_eq!(left.truth.len(), left.detected.len());
    assert_eq!(left.status, Some(ViewStatus::Ok));
    let right = &marks.views[1];
    assert!(right.detected.is_empty());
    assert_eq!(right.status, Some(ViewStatus::NoBoard));
    // A capture the detector has no entry for: the truth only.
    let later = capture(&cache, dir, &b).unwrap();
    assert!(later.views.iter().all(|v| v.status.is_none()));
    assert!(capture(&cache, dir, "cap_999").is_err());
}

#[test]
fn a_new_detection_is_read_again_and_a_bad_file_is_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    ground_truth(dir);
    let cache = DatasetCache::default();
    let first = index(&cache, dir).unwrap();
    assert!(first.detector.is_none());
    assert!(first.problems.is_empty());

    write(
        &dir.join("features.json"),
        &serde_json::to_string(&features(dir)).unwrap(),
    );
    // A later write, whatever the filesystem's clock resolution.
    let later = SystemTime::now() + std::time::Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(dir.join("features.json"))
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert_eq!(
        index(&cache, dir).unwrap().detector.as_deref(),
        Some("test detector")
    );

    write(&dir.join("photometric_report.json"), "{not json");
    let bad = index(&cache, dir).unwrap();
    assert_eq!(bad.problems.len(), 1);
    assert!(
        bad.problems[0].contains("photometric_report.json"),
        "{:?}",
        bad.problems
    );

    // A calibration written before the ground truth is another dataset's.
    write(&dir.join("calibration.json"), r#"{"reports": []}"#);
    let earlier = SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(dir.join("calibration.json"))
        .unwrap()
        .set_modified(earlier)
        .unwrap();
    let stale = index(&cache, dir).unwrap();
    assert!(stale.calibration.is_empty());
    assert!(
        stale
            .problems
            .iter()
            .any(|p| p.contains("older than the ground truth")),
        "{:?}",
        stale.problems
    );
}

#[test]
fn a_folder_without_ground_truth_is_not_a_dataset() {
    let dir = tempfile::tempdir().unwrap();
    let e = index(&DatasetCache::default(), dir.path()).unwrap_err();
    assert!(format!("{e:#}").contains("not a dataset"), "{e:#}");
}
