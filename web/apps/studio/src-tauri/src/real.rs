//! The Real workspace's commands (P20e), on `etendue real`'s library code: a real dataset (an id
//! of the data root's `local/datasets.toml`, or a folder the user picked) calibrated by etendue or
//! read from calibration-rs's export of it, its twin against it ([`TwinReport`], the document
//! `etendue real twin` writes), and the planner's split-half check on its poses.
//!
//! The runs are kept in the datasets folder, `real/<dataset>/`: the real run in `real/`, the twin
//! in `twin/` (with its report), the split-half check as `split_half.json`, and its replays under
//! a light table in `replays/<name>/` (the `replay` module). A dataset or an export
//! is read only when it is named by the data root's `local/datasets.toml` or was picked in
//! [`pick_real`].

use std::path::{Path, PathBuf};

use anyhow::Result;
use etendue_cli::progress::{Control, Progress};
use etendue_cli::real::{self, DatasetSource, GroupRow, LocalDataset, SplitHalf, TwinReport};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::access::Access;
use crate::{DataRoot, Runs};

/// The datasets folder's subfolder of the real runs.
const REAL: &str = "real";
/// In a dataset's folder: the real run, its twin, the split-half check.
const REAL_RUN: &str = "real";
const TWIN_RUN: &str = "twin";
const SPLIT_HALF: &str = "split_half.json";

/// How a run ended.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum RealOutcome<T> {
    Ok {
        #[serde(flatten)]
        value: T,
    },
    Cancelled,
    Failed {
        message: String,
    },
}

impl<T> From<Result<T>> for RealOutcome<T> {
    fn from(r: Result<T>) -> Self {
        match r {
            Ok(value) => Self::Ok { value },
            Err(e) if e.is::<etendue_cli::progress::Cancelled>() => Self::Cancelled,
            Err(e) => Self::Failed {
                message: format!("{e:#}"),
            },
        }
    }
}

/// A real dataset's calibration, kept.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct RealCalibrated {
    /// The real run's folder.
    pub(crate) run: PathBuf,
    /// The dataset's id, or its manifest's path.
    pub(crate) dataset: String,
    pub(crate) topology: String,
    pub(crate) usable_views: usize,
    pub(crate) total_views: usize,
    /// Whether it was read from calibration-rs's export rather than calibrated.
    pub(crate) imported: bool,
}

/// The split-half check (`etendue real split-half`'s report) with its parameter groups.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SplitHalfView {
    #[serde(flatten)]
    pub(crate) report: SplitHalf,
    pub(crate) groups: Vec<GroupRow>,
    /// The planner's system σ over the split-half σ.
    pub(crate) ratio: f64,
}

/// A dataset's kept real runs in the datasets folder.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct KeptReal {
    /// Its folder's name.
    pub(crate) name: String,
    /// The folder.
    pub(crate) folder: PathBuf,
    /// Whether a real run, a twin report and a split-half check are kept.
    pub(crate) real: bool,
    pub(crate) twin: bool,
    pub(crate) split_half: bool,
    /// The replays kept, by name.
    pub(crate) replays: Vec<String>,
}

/// The folder a dataset's runs are kept in, under `datasets`.
fn folder_of(datasets: &Path, source: &DatasetSource) -> PathBuf {
    let name = source.id.clone().unwrap_or_else(|| {
        source.base_dir().file_name().map_or_else(
            || "dataset".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    });
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    datasets.join(REAL).join(safe)
}

/// The dataset `arg` names: a folder or manifest (it must be `readable`), or an id of
/// `local/datasets.toml` under `root`.
fn source_of(
    arg: &str,
    root: Option<&Path>,
    readable: impl Fn(&Path) -> Result<PathBuf, String>,
) -> Result<DatasetSource, String> {
    let path = Path::new(arg);
    if path.is_absolute() {
        let path = readable(path)?;
        return real::resolve(&path.to_string_lossy(), Path::new("/"))
            .map_err(|e| format!("{e:#}"));
    }
    let root = root.ok_or("no data root: there is no local/datasets.toml")?;
    real::resolve(arg, root).map_err(|e| format!("{e:#}"))
}

/// Calibrate `source` (or read `export`, calibration-rs's export of it) into `out`.
pub(crate) fn calibrate_real(
    source: &DatasetSource,
    export: Option<&Path>,
    out: &Path,
    ctl: &Control,
) -> Result<RealCalibrated> {
    let run = match export {
        Some(export) => real::import(source, export, out, ctl)?,
        None => real::calibrate(source, out, ctl)?,
    };
    etendue_cli::calibrate::write_imported_run(out, source, export, &run)?;
    let summary = run.reports[0].real.as_ref();
    Ok(RealCalibrated {
        run: out.to_owned(),
        dataset: source.name(),
        topology: summary.map(|s| s.topology.clone()).unwrap_or_default(),
        usable_views: summary.map_or(0, |s| s.usable_views),
        total_views: summary.map_or(0, |s| s.total_views),
        imported: export.is_some(),
    })
}

/// The twin of the real run in `run`, kept beside it (`../twin`), with its report.
pub(crate) fn twin_real(run: &Path, trials: u32, seed: u64, ctl: &Control) -> Result<TwinReport> {
    let out = sibling(run, TWIN_RUN)?;
    let (_, _, report) = real::twin_report(run, trials, seed, &out, ctl)?;
    Ok(report)
}

/// The split-half check of the real run in `run`, kept beside it (`../split_half.json`, as
/// `etendue real split-half -o` writes it).
pub(crate) fn split_half_real(
    run: &Path,
    random: usize,
    seed: u64,
    ctl: &Control,
) -> Result<SplitHalfView> {
    let options = real::SplitHalfOptions {
        random,
        seed,
        procedure: None,
    };
    let (_, report) = real::split_half_run(run, &options, ctl)?;
    let path = sibling(run, SPLIT_HALF)?;
    std::fs::write(&path, serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(SplitHalfView {
        groups: report.groups(),
        ratio: report.ratio(),
        report,
    })
}

fn sibling(run: &Path, name: &str) -> Result<PathBuf> {
    Ok(run
        .parent()
        .ok_or_else(|| anyhow::anyhow!("{}: no folder", run.display()))?
        .join(name))
}

/// The kept real runs under `datasets`, by name.
fn kept(datasets: &Path) -> Vec<KeptReal> {
    let Ok(entries) = std::fs::read_dir(datasets.join(REAL)) else {
        return Vec::new();
    };
    let mut out: Vec<KeptReal> = entries
        .filter_map(|e| {
            let folder = e.ok()?.path();
            let name = folder.file_name()?.to_string_lossy().into_owned();
            folder.is_dir().then(|| KeptReal {
                name,
                real: folder.join(REAL_RUN).join("config.json").is_file(),
                twin: folder.join(TWIN_RUN).join(real::TWIN_REPORT).is_file(),
                split_half: folder.join(SPLIT_HALF).is_file(),
                replays: crate::replay::kept_replays(&folder),
                folder,
            })
        })
        .filter(|k| k.real)
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The datasets `local/datasets.toml` names (and the public ones it does not).
#[tauri::command]
pub(crate) fn real_datasets(
    root: State<'_, Option<DataRoot>>,
) -> Result<Vec<LocalDataset>, String> {
    match root.inner() {
        Some(r) => real::local_datasets(&r.root).map_err(|e| format!("{e:#}")),
        None => Ok(Vec::new()),
    }
}

/// Pick a dataset folder (with a `dataset.toml`), or calibration-rs's export (`export`, a JSON
/// file). What is picked becomes readable, and nothing else.
#[tauri::command]
pub(crate) async fn pick_real(
    app: AppHandle,
    title: String,
    export: bool,
    access: State<'_, Access>,
) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().set_title(title);
    let picked = if export {
        dialog.add_filter("JSON", &["json"]).blocking_pick_file()
    } else {
        dialog.blocking_pick_folder()
    };
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    access.allow_read(
        &app,
        if export {
            path.parent().unwrap_or(&path)
        } else {
            &path
        },
    );
    Ok(Some(path))
}

/// Calibrate a real dataset (`dataset`: an id or a picked folder), or read `export`, its
/// calibration-rs export, on a worker thread, one progress step per image detected. The run is
/// kept in the datasets folder.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn real_calibrate(
    app: AppHandle,
    run_id: String,
    dataset: String,
    export: Option<PathBuf>,
    on_progress: Channel<Progress>,
    runs: State<'_, Runs>,
    access: State<'_, Access>,
    root: State<'_, Option<DataRoot>>,
) -> Result<RealOutcome<RealCalibrated>, String> {
    let data = root
        .inner()
        .as_ref()
        .ok_or("no data root: no datasets folder")?;
    let source = source_of(&dataset, Some(&data.root), |p| access.readable(p))?;
    let export = export.map(|e| access.readable(&e)).transpose()?;
    let out = access.writable(&folder_of(&data.datasets, &source).join(REAL_RUN))?;
    access.allow_write(&app, out.parent().unwrap_or(&out));
    let cancel = runs.start(&run_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let report = move |p: Progress| {
            let _ = on_progress.send(p);
        };
        let ctl = Control::new(&report, Some(&cancel));
        RealOutcome::from(calibrate_real(&source, export.as_deref(), &out, &ctl))
    })
    .await;
    runs.finish(&run_id);
    result.map_err(|e| format!("real calibration panicked: {e}"))
}

/// The twin of the real run in `run` over `trials` trials (seeds `seed, seed + 1, …`), on a worker
/// thread, one progress step per trial: the report `etendue real twin` writes.
#[tauri::command]
pub(crate) async fn real_twin(
    run_id: String,
    run: PathBuf,
    trials: u32,
    seed: u64,
    on_progress: Channel<Progress>,
    runs: State<'_, Runs>,
    access: State<'_, Access>,
) -> Result<RealOutcome<TwinReport>, String> {
    let run = access.writable(&run)?;
    let cancel = runs.start(&run_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let report = move |p: Progress| {
            let _ = on_progress.send(p);
        };
        let ctl = Control::new(&report, Some(&cancel));
        RealOutcome::from(twin_real(&run, trials, seed, &ctl))
    })
    .await;
    runs.finish(&run_id);
    result.map_err(|e| format!("twin run panicked: {e}"))
}

/// The planner's split-half check of the real run in `run` (`random` random splits from `seed`),
/// on a worker thread, one progress step per calibration.
#[tauri::command]
pub(crate) async fn real_split_half(
    run_id: String,
    run: PathBuf,
    random: usize,
    seed: u64,
    on_progress: Channel<Progress>,
    runs: State<'_, Runs>,
    access: State<'_, Access>,
) -> Result<RealOutcome<SplitHalfView>, String> {
    let run = access.writable(&run)?;
    let cancel = runs.start(&run_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let report = move |p: Progress| {
            let _ = on_progress.send(p);
        };
        let ctl = Control::new(&report, Some(&cancel));
        RealOutcome::from(split_half_real(&run, random, seed, &ctl))
    })
    .await;
    runs.finish(&run_id);
    result.map_err(|e| format!("split-half run panicked: {e}"))
}

/// The real runs kept in the datasets folder.
#[tauri::command]
pub(crate) fn real_kept(root: State<'_, Option<DataRoot>>) -> Vec<KeptReal> {
    root.inner()
        .as_ref()
        .map_or_else(Vec::new, |r| kept(&r.datasets))
}

/// The split-half check kept in the dataset folder `folder` (readable), with its groups; `None`
/// if there is none.
#[tauri::command]
pub(crate) fn real_kept_split_half(
    folder: PathBuf,
    access: State<'_, Access>,
) -> Result<Option<SplitHalfView>, String> {
    let path = access.readable(&folder)?.join(SPLIT_HALF);
    if !path.is_file() {
        return Ok(None);
    }
    let report: SplitHalf =
        etendue_cli::read_json(&path, "split-half check").map_err(|e| format!("{e:#}"))?;
    Ok(Some(SplitHalfView {
        groups: report.groups(),
        ratio: report.ratio(),
        report,
    }))
}

/// Viewable 3D scene and baked scenario for a kept real calibration run or replay folder.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct RealScenePreview {
    pub(crate) label: String,
    pub(crate) scene: serde_json::Value,
    pub(crate) baked: serde_json::Value,
}

#[tauri::command]
pub(crate) fn real_scene_preview(
    run_or_replay: PathBuf,
    access: State<'_, Access>,
) -> Result<RealScenePreview, String> {
    let dir = access.readable(&run_or_replay)?;
    let scene_file = dir.join("scene.json");
    let baked_file = dir.join("baked.json");
    let label = dir
        .file_name()
        .map_or_else(|| "real".into(), |n| n.to_string_lossy().into_owned());
    if scene_file.is_file() && baked_file.is_file() {
        let scene: serde_json::Value =
            etendue_cli::read_json(&scene_file, "scene").map_err(|e| format!("{e:#}"))?;
        let baked: serde_json::Value =
            etendue_cli::read_json(&baked_file, "baked").map_err(|e| format!("{e:#}"))?;
        return Ok(RealScenePreview {
            label,
            scene,
            baked,
        });
    }
    let (scene, baked) =
        etendue_cli::real::preview_scene(&dir, None).map_err(|e| format!("{e:#}"))?;
    Ok(RealScenePreview {
        label,
        scene: serde_json::to_value(scene).map_err(|e| e.to_string())?,
        baked: serde_json::to_value(baked).map_err(|e| e.to_string())?,
    })
}

#[cfg(test)]
#[path = "real_tests.rs"]
mod tests;
