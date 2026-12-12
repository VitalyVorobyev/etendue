//! The Real workspace's replay (P24e), on `etendue real replay`'s library code: a kept real run
//! replayed under a light table (the cell the studio edited), and a kept replay read back.
//!
//! A replay is kept beside the run it replays, as its twin is: `real/<dataset>/replays/<name>/`,
//! the folder `etendue real replay -o` writes, with the cell it ran (`cell.json`). Replaying under
//! a name kept before replaces that replay. The cell's library files (`sensor`, `surface` given
//! as paths) are relative to the file the cell was read from, or for a cell the studio made, to
//! the data root's `examples/` (where the example cells are); the studio's `cell.json` names them
//! by their absolute paths, and each must be readable.

use std::path::{Path, PathBuf};

use anyhow::Result;
use etendue_cli::progress::{Control, Progress};
use etendue_cli::real::{self, CoverModel, ReplayImage, ReplayOptions, ReplayReport};
use etendue_cli::render::Blender;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::access::Access;
use crate::real::RealOutcome;
use crate::{DataRoot, Runs};

/// In a dataset's folder: its replays, one folder each.
pub(crate) const REPLAYS: &str = "replays";
/// In a replay's folder: the cell it ran.
const CELL: &str = "cell.json";
/// Under the data root: the example cells, which a cell the studio made is relative to.
const EXAMPLES: &str = "examples";
/// The fields of a cell that may name a library file.
const FILE_FIELDS: [&str; 2] = ["sensor", "surface"];

/// What the studio asks to replay.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReplayRequest {
    /// The real run's folder (`real/<dataset>/real`).
    pub(crate) run: PathBuf,
    /// The replay's name: its folder under `replays/`.
    pub(crate) name: String,
    /// The cell, as edited (`PhotometricCell`; the library reads and checks it).
    pub(crate) cell: Value,
    /// The file the cell was read from, if any.
    pub(crate) origin: Option<PathBuf>,
    /// Render on the CPU.
    pub(crate) cpu: bool,
    /// The cover the calibration models (the CLI's `--cover-model`; its default when absent).
    pub(crate) cover_model: Option<CoverModel>,
}

/// A replay, done.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Replayed {
    /// Its folder.
    pub(crate) folder: PathBuf,
    pub(crate) report: ReplayReport,
}

/// The folder of the replay `name` of the run in `run`: `../replays/<name>`. A name is a folder
/// name of letters, digits, `-`, `_` and `.`, not starting with a dot.
pub(crate) fn replay_folder(run: &Path, name: &str) -> Result<PathBuf, String> {
    let ok = !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if !ok {
        return Err(format!(
            "`{name}`: a replay's name is up to 64 letters, digits, `-`, `_` or `.`, not starting \
             with a dot"
        ));
    }
    let dataset = run
        .parent()
        .ok_or_else(|| format!("{}: no folder", run.display()))?;
    Ok(dataset.join(REPLAYS).join(name))
}

/// `cell` with its library files (`sensor`, `surface` given as paths) named by absolute paths:
/// a relative one is taken from `base`. Each must be `readable`.
pub(crate) fn rebase_cell(
    cell: &mut Value,
    base: &Path,
    readable: impl Fn(&Path) -> Result<PathBuf, String>,
) -> Result<(), String> {
    let object = cell
        .as_object_mut()
        .ok_or("a photometric cell is a JSON object")?;
    for field in FILE_FIELDS {
        if let Some(Value::String(file)) = object.get_mut(field) {
            let path = base.join(&*file);
            let path = readable(&path)?;
            if !path.is_file() {
                return Err(format!("{field}: {}: no such file", path.display()));
            }
            *file = path.to_string_lossy().into_owned();
        }
    }
    Ok(())
}

/// The library's options for `request`, written to `out`: the samples are the cell's own
/// (`render.samples`), the CPU switch and the cover model the request's.
pub(crate) fn replay_options(request: &ReplayRequest, out: PathBuf) -> ReplayOptions {
    ReplayOptions {
        output: out,
        samples: None,
        cpu: request.cpu,
        cover_model: request.cover_model,
    }
}

/// Write `cell` into `out` (`cell.json`, replacing a replay kept there) and replay the run in
/// `run` under it, rendering with `blender`.
pub(crate) fn replay_real(
    run: &Path,
    cell: &Value,
    out: &Path,
    options: &ReplayOptions,
    blender: &Blender,
    ctl: &Control,
) -> Result<Replayed> {
    // A replay kept under this name is replaced whole: a calibration that fails now must not
    // leave the last one's run beside its report.
    if out.join(real::REPLAY_REPORT).is_file() || out.join(CELL).is_file() {
        std::fs::remove_dir_all(out)?;
    }
    std::fs::create_dir_all(out)?;
    let cell_path = out.join(CELL);
    std::fs::write(&cell_path, serde_json::to_string_pretty(cell)? + "\n")?;
    let report = real::replay(run, &cell_path, options, blender, ctl)?;
    Ok(Replayed {
        folder: out.to_owned(),
        report,
    })
}

/// What `real_replay` runs on its worker thread: Blender found and checked (as the pipeline
/// does, with the pin read from `search`), then [`replay_real`].
pub(crate) fn find_and_replay(
    run: &Path,
    cell: &Value,
    out: &Path,
    options: &ReplayOptions,
    search: &[&Path],
    ctl: &Control,
) -> Result<Replayed> {
    let blender = Blender::checked(None, false, search, |w| ctl.log(w))?;
    replay_real(run, cell, out, options, &blender, ctl)
}

/// The replays kept in a dataset's folder, by name: the folders under `replays/` with a report.
pub(crate) fn kept_replays(dataset: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dataset.join(REPLAYS)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| {
            let folder = e.ok()?.path();
            if !folder.join(real::REPLAY_REPORT).is_file() {
                return None;
            }
            Some(folder.file_name()?.to_string_lossy().into_owned())
        })
        .collect();
    names.sort();
    names
}

/// Replay the kept real run `request.run` under `request.cell` on a worker thread, with progress
/// per image rendered and detected and a log line per calibration stage. The replay is kept
/// beside the run (`replays/<name>/`).
#[tauri::command]
pub(crate) async fn real_replay(
    app: AppHandle,
    run_id: String,
    request: ReplayRequest,
    on_progress: Channel<Progress>,
    runs: State<'_, Runs>,
    access: State<'_, Access>,
    root: State<'_, Option<DataRoot>>,
) -> Result<RealOutcome<Replayed>, String> {
    let run = access.readable(&request.run)?;
    let out = access.writable(&replay_folder(&run, &request.name)?)?;
    let base = match &request.origin {
        Some(origin) => {
            let origin = access.readable(origin)?;
            origin.parent().map(Path::to_owned).unwrap_or(origin)
        }
        None => root
            .inner()
            .as_ref()
            .ok_or("no data root: a cell made in the studio names its library files from there")?
            .root
            .join(EXAMPLES),
    };
    let options = replay_options(&request, out.clone());
    let mut cell = request.cell;
    rebase_cell(&mut cell, &base, |p| access.readable(p))?;
    let pin_dir = root.inner().as_ref().map(|r| r.root.clone());
    access.allow_write(&app, out.parent().unwrap_or(&out));
    let cancel = runs.start(&run_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let report = move |p: Progress| {
            let _ = on_progress.send(p);
        };
        let ctl = Control::new(&report, Some(&cancel));
        let search: Vec<&Path> = pin_dir.iter().map(PathBuf::as_path).collect();
        RealOutcome::from(find_and_replay(&run, &cell, &out, &options, &search, &ctl))
    })
    .await;
    runs.finish(&run_id);
    result.map_err(|e| format!("replay panicked: {e}"))
}

/// The images of the replay kept in `folder` (readable), with their detections and, when its
/// calibration ran, the estimate's projections; on a worker thread (a detection the cache does
/// not hold runs again).
#[tauri::command]
pub(crate) async fn real_replay_images(
    folder: PathBuf,
    access: State<'_, Access>,
) -> Result<Vec<ReplayImage>, String> {
    let folder = access.readable(&folder)?;
    tauri::async_runtime::spawn_blocking(move || {
        real::replay_images(&folder).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| format!("reading the replay's images panicked: {e}"))?
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
