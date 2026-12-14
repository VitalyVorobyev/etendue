//! Persistent user imports for the desktop app (private datasets, calibration-rs projects,
//! exports, and standalone scenes), stored in `<app_config_dir>/imports.json` and registered
//! with [`Access`] on startup and import.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::access::{Access, manifest_dirs, resolve};

const IMPORTS_FILE: &str = "imports.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ImportKind {
    Dataset,
    Scene,
    CalibrationExport,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ImportedItem {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: ImportKind,
    pub(crate) path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) export_path: Option<String>,
}

fn store_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join(IMPORTS_FILE))
}

fn load_store(app: &AppHandle) -> Vec<ImportedItem> {
    let Some(file) = store_path(app) else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_store(app: &AppHandle, items: &[ImportedItem]) -> Result<(), String> {
    let file = store_path(app).ok_or("could not resolve app config directory")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(items).map_err(|e| e.to_string())?;
    std::fs::write(&file, format!("{text}\n")).map_err(|e| format!("{}: {e}", file.display()))
}

fn grant_access(app: &AppHandle, access: &Access, item: &ImportedItem) {
    let p = Path::new(&item.path);
    if let Some(dir) = p.parent() {
        access.allow_read(app, dir);
    }
    if item.kind == ImportKind::Scene {
        for dir in manifest_dirs(p) {
            access.allow_read(app, &dir);
        }
    }
    if let Some(exp) = &item.export_path
        && let Some(dir) = Path::new(exp).parent()
    {
        access.allow_read(app, dir);
    }
}

/// Register persisted imports with [`Access`] on app startup.
pub(crate) fn init_access(app: &AppHandle, access: &Access) {
    for item in load_store(app) {
        if Path::new(&item.path).exists() {
            grant_access(app, access, &item);
        }
    }
}

fn latest_export_in(dir: &Path) -> Option<PathBuf> {
    let runs = dir.join("runs");
    let entries = std::fs::read_dir(runs).ok()?;
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for run in dirs.into_iter().rev() {
        for candidate in ["export.json", "calibration.json"] {
            let f = run.join(candidate);
            if f.is_file() {
                return Some(f);
            }
        }
    }
    None
}

fn classify(raw: &Path) -> Result<ImportedItem, String> {
    let path = resolve(raw).ok_or_else(|| format!("{}: path not found", raw.display()))?;
    if !path.exists() {
        return Err(format!("{}: does not exist", path.display()));
    }
    if path.is_dir() {
        for manifest in ["dataset.toml", "dataset.json"] {
            let m = path.join(manifest);
            if m.is_file() {
                let name = path
                    .file_name()
                    .map_or_else(|| "dataset".into(), |n| n.to_string_lossy().into_owned());
                return Ok(ImportedItem {
                    id: m.to_string_lossy().into_owned(),
                    name,
                    kind: ImportKind::Dataset,
                    path: m.to_string_lossy().into_owned(),
                    export_path: latest_export_in(&path).map(|e| e.to_string_lossy().into_owned()),
                });
            }
        }
        if path.join("project.json").is_file() {
            let name = path
                .file_name()
                .map_or_else(|| "project".into(), |n| n.to_string_lossy().into_owned());
            if let Some(exp) = latest_export_in(&path) {
                return Ok(ImportedItem {
                    id: exp.to_string_lossy().into_owned(),
                    name,
                    kind: ImportKind::CalibrationExport,
                    path: exp.to_string_lossy().into_owned(),
                    export_path: Some(exp.to_string_lossy().into_owned()),
                });
            }
        }
        let scene = path.join("scene.json");
        if scene.is_file() {
            let name = path
                .file_name()
                .map_or_else(|| "scene".into(), |n| n.to_string_lossy().into_owned());
            return Ok(ImportedItem {
                id: scene.to_string_lossy().into_owned(),
                name,
                kind: ImportKind::Scene,
                path: scene.to_string_lossy().into_owned(),
                export_path: None,
            });
        }
        return Err(format!(
            "{}: folder contains no dataset.toml, dataset.json, scene.json, or runs/*/export.json",
            path.display()
        ));
    }

    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let parent_name = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.clone());

    if file_name == "dataset.toml" || file_name == "dataset.json" {
        return Ok(ImportedItem {
            id: path.to_string_lossy().into_owned(),
            name: parent_name,
            kind: ImportKind::Dataset,
            path: path.to_string_lossy().into_owned(),
            export_path: None,
        });
    }
    if file_name == "export.json" || file_name == "calibration.json" {
        return Ok(ImportedItem {
            id: path.to_string_lossy().into_owned(),
            name: parent_name,
            kind: ImportKind::CalibrationExport,
            path: path.to_string_lossy().into_owned(),
            export_path: Some(path.to_string_lossy().into_owned()),
        });
    }
    if file_name.ends_with(".json") {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if doc.get("topology").is_some() && doc.get("cameras").is_some() {
            return Ok(ImportedItem {
                id: path.to_string_lossy().into_owned(),
                name: parent_name,
                kind: ImportKind::Dataset,
                path: path.to_string_lossy().into_owned(),
                export_path: None,
            });
        }
        if doc.get("camera_calibrations").is_some() || doc.get("handeye").is_some() {
            return Ok(ImportedItem {
                id: path.to_string_lossy().into_owned(),
                name: parent_name,
                kind: ImportKind::CalibrationExport,
                path: path.to_string_lossy().into_owned(),
                export_path: Some(path.to_string_lossy().into_owned()),
            });
        }
        return Ok(ImportedItem {
            id: path.to_string_lossy().into_owned(),
            name: file_name.trim_end_matches(".json").to_owned(),
            kind: ImportKind::Scene,
            path: path.to_string_lossy().into_owned(),
            export_path: None,
        });
    }
    Err(format!("{}: unsupported import file type", path.display()))
}

#[tauri::command]
pub(crate) fn imported_items(app: AppHandle) -> Vec<ImportedItem> {
    load_store(&app)
        .into_iter()
        .filter(|i| Path::new(&i.path).exists())
        .collect()
}

#[tauri::command]
pub(crate) fn import_path(
    app: AppHandle,
    path: PathBuf,
    access: State<'_, Access>,
) -> Result<ImportedItem, String> {
    let item = classify(&path)?;
    grant_access(&app, &access, &item);
    let mut items = load_store(&app);
    items.retain(|existing| existing.path != item.path);
    items.insert(0, item.clone());
    save_store(&app, &items)?;
    Ok(item)
}

#[tauri::command]
pub(crate) fn remove_imported(app: AppHandle, path: String) -> Result<(), String> {
    let mut items = load_store(&app);
    items.retain(|i| i.path != path);
    save_store(&app, &items)
}

#[tauri::command]
pub(crate) async fn pick_any_import(
    app: AppHandle,
    title: String,
    directory: bool,
    access: State<'_, Access>,
) -> Result<Option<ImportedItem>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file().set_title(title);
    let picked = if directory {
        dialog.blocking_pick_folder()
    } else {
        dialog
            .add_filter("Dataset / Scene", &["toml", "json"])
            .blocking_pick_file()
    };
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    let item = import_path(app, path, access)?;
    Ok(Some(item))
}
