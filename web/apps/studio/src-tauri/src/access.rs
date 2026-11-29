//! What the webview may read and write: the data root, the folders the user
//! picked or saved to, and the robot manifests a picked scene names
//! ([`Access`]).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// `path` made absolute and free of `.`/`..` and links: its longest existing
/// ancestor canonicalised (without Windows' `\\?\` prefix, which `/`-joined
/// paths from the webview would break), the rest appended.
pub(crate) fn resolve(path: &Path) -> Option<PathBuf> {
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(p) = dunce::canonicalize(existing) {
            let mut out = p;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return Some(out);
        }
        let name = existing.file_name()?;
        if name == ".." || name == "." {
            return None;
        }
        rest.push(name.to_owned());
        existing = existing.parent()?;
    }
}

/// A list of folders, and whether a path is under one of them.
#[derive(Default)]
pub(crate) struct Folders(Mutex<Vec<PathBuf>>);

impl Folders {
    /// Add `dir` (resolved); its resolved form, if it resolves.
    pub(crate) fn add(&self, dir: &Path) -> Option<PathBuf> {
        let dir = resolve(dir)?;
        self.0.lock().expect("folders lock").push(dir.clone());
        Some(dir)
    }

    /// `path` resolved, if it is under one of the folders.
    pub(crate) fn check(&self, path: &Path, outside: &str) -> Result<PathBuf, String> {
        let resolved = resolve(path).ok_or_else(|| format!("{}: no such path", path.display()))?;
        if self
            .0
            .lock()
            .expect("folders lock")
            .iter()
            .any(|dir| resolved.starts_with(dir))
        {
            Ok(resolved)
        } else {
            Err(format!("{}: {outside}", path.display()))
        }
    }
}

/// The folders the webview may use. It reads under, and loads through the
/// asset protocol from, the data root, the folders of the files and folders
/// the user picked or saved to, and the robot manifests a picked scene names.
/// It writes only under the folders the user chose in a dialog and the
/// datasets folder — never into the data root.
#[derive(Default)]
pub(crate) struct Access {
    pub(crate) read: Folders,
    pub(crate) write: Folders,
}

impl Access {
    /// Let the webview read under `dir`.
    pub(crate) fn allow_read(&self, app: &AppHandle, dir: &Path) {
        let Some(dir) = self.read.add(dir) else {
            return;
        };
        if let Err(e) = app.asset_protocol_scope().allow_directory(&dir, true) {
            eprintln!("asset scope: {}: {e}", dir.display());
        }
    }

    /// Let the webview read and write under `dir`.
    pub(crate) fn allow_write(&self, app: &AppHandle, dir: &Path) {
        self.allow_read(app, dir);
        self.write.add(dir);
    }

    /// `path` resolved, if the webview may read it.
    pub(crate) fn readable(&self, path: &Path) -> Result<PathBuf, String> {
        self.read
            .check(path, "outside the folders opened in the studio")
    }

    /// `path` resolved, if the webview may write it.
    pub(crate) fn writable(&self, path: &Path) -> Result<PathBuf, String> {
        self.write.check(
            path,
            "not in a folder chosen in the studio (use Save As… to choose one)",
        )
    }
}

/// The robot manifest folders a scene file names (relative to it), so a
/// picked scene can load robots kept elsewhere.
pub(crate) fn manifest_dirs(scene: &Path) -> Vec<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Robot {
        manifest: PathBuf,
    }
    #[derive(serde::Deserialize)]
    struct Scene {
        #[serde(default)]
        robots: Vec<Robot>,
    }
    let Some(dir) = scene.parent() else {
        return vec![];
    };
    std::fs::read_to_string(scene)
        .ok()
        .and_then(|t| serde_json::from_str::<Scene>(&t).ok())
        .map(|s| {
            s.robots
                .iter()
                .filter_map(|r| dir.join(&r.manifest).parent().map(Path::to_owned))
                .collect()
        })
        .unwrap_or_default()
}
