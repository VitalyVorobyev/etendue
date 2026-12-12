//! The replay's commands, without the webview or Blender: where a replay is kept, how the cell's
//! library files are named, which replays are listed, and that a replay under a kept name
//! replaces it.

use std::path::{Path, PathBuf};

use etendue_cli::progress::Progress;
use serde_json::json;

use super::*;

fn repo() -> PathBuf {
    dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
}

fn nothing(_: Progress) {}

fn allow(p: &Path) -> Result<PathBuf, String> {
    Ok(p.to_owned())
}

#[test]
fn a_replay_is_kept_beside_its_run_under_a_plain_name() {
    let run = Path::new("/data/real/kuka_1/real");
    assert_eq!(
        replay_folder(run, "table-125_350.b").unwrap(),
        Path::new("/data/real/kuka_1/replays/table-125_350.b")
    );
    for name in [
        "",
        ".hidden",
        "..",
        "a/b",
        "a\\b",
        "with space",
        &"x".repeat(65),
    ] {
        assert!(
            replay_folder(run, name)
                .unwrap_err()
                .contains("a replay's name"),
            "{name:?}"
        );
    }
}

#[test]
fn library_files_are_named_from_the_cells_folder_and_must_be_readable() {
    let examples = repo().join("examples");
    let text = std::fs::read_to_string(examples.join("cell_table.json")).unwrap();
    let mut cell: serde_json::Value = serde_json::from_str(&text).unwrap();
    let inline_sensor = cell["sensor"].clone();
    rebase_cell(&mut cell, &examples, allow).unwrap();
    // The surface file, now absolute; the sensor, given inline, untouched.
    assert_eq!(
        Path::new(cell["surface"].as_str().unwrap()),
        examples.join("library/targets/eink_ed103tc2_antiglare.json")
    );
    assert_eq!(cell["sensor"], inline_sensor);
    // Written anywhere, the cell reads as the example does.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(CELL);
    std::fs::write(&path, serde_json::to_string_pretty(&cell).unwrap()).unwrap();
    let read = real::read_cell(&path).unwrap();
    assert_eq!(read.surface.white_reflectance, 0.2);
    // An absolute path stays; a folder the studio may not read is refused, as is a missing file.
    let again = cell.clone();
    rebase_cell(&mut cell, Path::new("/elsewhere"), allow).unwrap();
    assert_eq!(cell, again);
    let refuse = |p: &Path| Err::<PathBuf, _>(format!("{}: outside", p.display()));
    let mut relative = json!({"sensor": "sensor.json", "surface": {"white_reflectance": 0.5}});
    assert!(
        rebase_cell(&mut relative, &examples, refuse)
            .unwrap_err()
            .contains("outside")
    );
    assert!(
        rebase_cell(&mut relative, &examples, allow)
            .unwrap_err()
            .contains("sensor:")
    );
    assert!(rebase_cell(&mut json!([1]), &examples, allow).is_err());
}

#[test]
fn kept_replays_are_the_folders_with_a_report() {
    let dir = tempfile::tempdir().unwrap();
    let replays = dir.path().join(REPLAYS);
    for (name, report) in [("b", true), ("a", true), ("cancelled", false)] {
        std::fs::create_dir_all(replays.join(name)).unwrap();
        if report {
            std::fs::write(replays.join(name).join(real::REPLAY_REPORT), "{}").unwrap();
        }
    }
    assert_eq!(kept_replays(dir.path()), ["a", "b"]);
    assert!(kept_replays(&dir.path().join("none")).is_empty());
}

#[test]
fn a_replay_under_a_kept_name_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join(REPLAYS).join("table");
    std::fs::create_dir_all(out.join("run")).unwrap();
    std::fs::write(out.join(real::REPLAY_REPORT), "{}").unwrap();
    std::fs::write(out.join("run/report.json"), "{}").unwrap();
    let examples = repo().join("examples");
    let mut cell: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(examples.join("cell_table.json")).unwrap())
            .unwrap();
    rebase_cell(&mut cell, &examples, allow).unwrap();
    let options = ReplayOptions {
        output: out.clone(),
        samples: None,
        cpu: true,
        cover_model: None,
    };
    let blender = Blender {
        exe: "blender".into(),
        version: "5.2.0".into(),
        pin: None,
    };
    // No real run there: the replay fails before rendering, the kept one already gone.
    let err = replay_real(
        &dir.path().join("real"),
        &cell,
        &out,
        &options,
        &blender,
        &Control::new(&nothing, None),
    )
    .unwrap_err();
    assert!(format!("{err:#}").contains("run config"), "{err:#}");
    assert!(!out.join(real::REPLAY_REPORT).exists());
    assert!(!out.join("run").exists());
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join(CELL)).unwrap()).unwrap();
    assert_eq!(written, cell);
}

#[test]
fn a_request_is_the_studios_shape() {
    let request: ReplayRequest = serde_json::from_value(json!({
        "run": "/data/real/kuka_1/real",
        "name": "table",
        "cell": {"version": 1},
        "origin": null,
        "cpu": false,
        "coverModel": "estimate"
    }))
    .unwrap();
    assert_eq!(request.cover_model, Some(CoverModel::Estimate));
    // The CPU switch and the cover model reach the library; the samples are the cell's.
    let options = replay_options(
        &ReplayRequest {
            cpu: true,
            ..request.clone()
        },
        "/out".into(),
    );
    assert_eq!(options.output, Path::new("/out"));
    assert_eq!(options.cover_model, Some(CoverModel::Estimate));
    assert!(options.cpu);
    assert_eq!(options.samples, None);
    assert!(
        serde_json::from_value::<ReplayRequest>(json!({
            "run": "/r", "name": "t", "cell": {}, "origin": null, "cpu": false,
            "coverModel": null, "samples": 4
        }))
        .is_err()
    );
}

/// A kept real run (`ETENDUE_REPLAY_RUN`: `<dataset>/real`, e.g. kuka_1's) replayed under
/// `examples/cell_closure.json` at `ETENDUE_REPLAY_SAMPLES` samples (default 16), through
/// `real_replay`'s own code path with a real Blender; then read back as `real_replay_images`
/// reads it. Writes `<dataset>/replays/shell-closure`.
#[test]
#[ignore = "needs Blender and a kept real run (ETENDUE_REPLAY_RUN)"]
fn a_kept_run_replays_through_the_shells_path() {
    let (run, cell) = blender_replay_setup();
    let out = replay_folder(&run, "shell-closure").unwrap();
    let request = ReplayRequest {
        run: run.clone(),
        name: "shell-closure".into(),
        cell: cell.clone(),
        origin: None,
        cpu: false,
        cover_model: None,
    };
    let started = std::time::Instant::now();
    let report = |p: Progress| log_progress(started, &p);
    let ctl = Control::new(&report, None);
    let replayed = find_and_replay(
        &run,
        &cell,
        &out,
        &replay_options(&request, out.clone()),
        &[repo().as_path()],
        &ctl,
    )
    .unwrap();
    eprintln!("replayed in {:.1} s", started.elapsed().as_secs_f64());
    assert_eq!(replayed.folder, out);
    let r = &replayed.report;
    assert!(r.views > 0 && !r.cameras.is_empty());
    eprintln!(
        "{} views; calibration {}; closure {}",
        r.views,
        match &r.calibration {
            Some(c) => format!("rms {:.4} px", c.residuals.rms_px),
            None => format!("failed: {}", r.calibration_error.as_deref().unwrap_or("?")),
        },
        r.closure
            .as_ref()
            .map_or("none".into(), |c| format!("pass {}", c.pass))
    );
    assert!(out.join(real::REPLAY_REPORT).is_file() && out.join(CELL).is_file());
    assert_eq!(
        kept_replays(run.parent().unwrap()),
        vec!["shell-closure".to_owned()]
    );
    let images = real::replay_images(&out).unwrap();
    assert_eq!(images.len(), r.views * r.cameras.len());
    assert!(images.iter().all(|i| out.join(&i.image).is_file()));
    let detected: usize = images.iter().map(|i| i.detected.len()).sum();
    let projected = images
        .iter()
        .flat_map(|i| &i.detected)
        .filter(|f| f.projected.is_some())
        .count();
    eprintln!(
        "{} images, {detected} detected, {projected} with a projection",
        images.len()
    );
    assert!(detected > 0);
    assert_eq!(r.calibration.is_some(), projected > 0);
}

/// As above, cancelled once the first image is rendered: the replay ends `Cancelled`, is not
/// listed as kept, and what it left on disk is printed. Writes `<dataset>/replays/shell-cancel`.
#[test]
#[ignore = "needs Blender and a kept real run (ETENDUE_REPLAY_RUN)"]
fn a_replay_cancelled_after_its_first_image() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let (run, cell) = blender_replay_setup();
    let out = replay_folder(&run, "shell-cancel").unwrap();
    let request = ReplayRequest {
        run: run.clone(),
        name: "shell-cancel".into(),
        cell: cell.clone(),
        origin: None,
        cpu: false,
        cover_model: None,
    };
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    let report = |p: Progress| {
        log_progress(started, &p);
        if matches!(p, Progress::Step { stage: etendue_cli::progress::Stage::Render, done, .. } if done >= 1)
        {
            cancel.store(true, Ordering::SeqCst);
        }
    };
    let ctl = Control::new(&report, Some(&cancel));
    let outcome = RealOutcome::from(find_and_replay(
        &run,
        &cell,
        &out,
        &replay_options(&request, out.clone()),
        &[repo().as_path()],
        &ctl,
    ));
    eprintln!("ended in {:.1} s", started.elapsed().as_secs_f64());
    assert!(matches!(outcome, RealOutcome::Cancelled));
    assert!(!out.join(real::REPLAY_REPORT).exists());
    assert!(!kept_replays(run.parent().unwrap()).contains(&"shell-cancel".to_owned()));
    for entry in walk(&out) {
        eprintln!("left: {}", entry.strip_prefix(&out).unwrap().display());
    }
}

/// `ETENDUE_REPLAY_RUN` and `examples/cell_closure.json` at `ETENDUE_REPLAY_SAMPLES` samples.
fn blender_replay_setup() -> (PathBuf, serde_json::Value) {
    let run = PathBuf::from(std::env::var("ETENDUE_REPLAY_RUN").expect("ETENDUE_REPLAY_RUN"));
    let samples: u32 = std::env::var("ETENDUE_REPLAY_SAMPLES")
        .map_or(16, |s| s.parse().expect("ETENDUE_REPLAY_SAMPLES"));
    let examples = repo().join("examples");
    let mut cell: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(examples.join("cell_closure.json")).unwrap())
            .unwrap();
    cell["render"]["samples"] = json!(samples);
    rebase_cell(&mut cell, &examples, allow).unwrap();
    (run, cell)
}

fn log_progress(started: std::time::Instant, p: &Progress) {
    let t = started.elapsed().as_secs_f64();
    match p {
        Progress::Step { stage, done, total } => eprintln!("{t:7.1} s {stage:?} {done}/{total}"),
        Progress::Log { line } if line.starts_with("calibration-rs") => {
            eprintln!("{t:7.1} s {line}")
        }
        Progress::Log { .. } => {}
    }
}

/// The files under `dir`, folders summarised by their file count past the second level.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    let mut entries: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            let inner = walk(&path);
            if inner.len() > 6 {
                out.push(path.join(format!("({} files)", inner.len())));
            } else {
                out.extend(inner);
            }
        } else {
            out.push(path);
        }
    }
    out
}
