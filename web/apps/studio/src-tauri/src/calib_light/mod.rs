//! calib-light as a service (ADR 0014): the shell finds `calib-light-server`, checks its version
//! against `etendue.toml`'s range, starts it on a free loopback port and stops the process it
//! started (when asked, and when the app exits). It talks to it over HTTP only ([`http`]): no
//! calib-light crate is linked. The studio's Light workspace frames the server's own pages; two
//! hand-offs cross as documents: *score this cell* ([`score`]) and *use this design*
//! ([`station`]).

mod find;
mod http;
#[cfg(test)]
mod live_tests;
mod process;
mod range;
pub(crate) mod score;
pub(crate) mod station;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::DataRoot;
use crate::access::Access;
use process::Child;
use range::{Range, Version, show};

/// The server the shell started, if any.
#[derive(Default)]
pub(crate) struct Server(Mutex<Option<Child>>);

impl Server {
    /// Stop the server the shell started, if it did.
    pub(crate) fn shutdown(&self) {
        if let Some(mut child) = self.0.lock().expect("server lock").take() {
            child.stop();
        }
    }

    /// The running server's address.
    fn url(&self) -> Option<String> {
        let mut guard = self.0.lock().expect("server lock");
        let child = guard.as_mut()?;
        if child.exited().is_some() {
            *guard = None;
            return None;
        }
        child.ready.then(|| child.url.clone())
    }

    /// The status of the server the shell started, if it did (`range` as `etendue.toml` states
    /// it); one that exited is forgotten.
    fn started(&self, range: Option<&Range>) -> Option<Status> {
        let mut guard = self.0.lock().expect("server lock");
        let child = guard.as_mut()?;
        if let Some(message) = child.exited() {
            let exe = child.exe.clone();
            *guard = None;
            return Some(Status::Failed { exe, message });
        }
        let (exe, version, url) = (child.exe.clone(), show(child.version), child.url.clone());
        Some(if child.ready {
            Status::Running {
                exe,
                version,
                range: range.map(|r| r.text().to_owned()),
                url,
                pages: child.pages,
            }
        } else {
            Status::Starting { exe, version, url }
        })
    }
}

/// The server as the Light workspace shows it.
#[derive(Clone, Debug, Serialize)]
#[serde(
    tag = "state",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub(crate) enum Status {
    /// No executable found: where the shell looked, and why the last one failed.
    NotFound {
        tried: Vec<PathBuf>,
        message: String,
    },
    /// Found, but outside the range the studio speaks to.
    WrongVersion {
        exe: PathBuf,
        version: String,
        range: String,
    },
    /// Found and of a version the studio speaks to, not running.
    Stopped {
        exe: PathBuf,
        version: String,
        range: Option<String>,
    },
    /// Started, not answering yet.
    Starting {
        exe: PathBuf,
        version: String,
        url: String,
    },
    /// Running and answering.
    Running {
        exe: PathBuf,
        version: String,
        range: Option<String>,
        url: String,
        /// It serves calib-light's pages, not only the API.
        pages: bool,
    },
    /// It did not start, or stopped by itself.
    Failed { exe: PathBuf, message: String },
}

/// The range `etendue.toml` (above the data root) states, if any.
fn range_of(root: Option<&DataRoot>) -> Result<Option<Range>, String> {
    let Some(root) = root else {
        return Ok(None);
    };
    Ok(range::pinned(&root.root)?.map(|(r, _)| r))
}

/// The executable and its version, if it is one the studio speaks to.
fn located(setting: Option<&Path>, range: Option<&Range>) -> Result<(PathBuf, Version), Status> {
    let (exe, version) = find::find(&find::candidates_here(setting))
        .map_err(|(tried, message)| Status::NotFound { tried, message })?;
    if let Some(range) = range.filter(|r| !r.contains(version)) {
        return Err(Status::WrongVersion {
            exe,
            version: show(version),
            range: range.text().to_owned(),
        });
    }
    Ok((exe, version))
}

/// The server's status: the one the shell started, else what a start would find.
fn status(exe: Option<&Path>, server: &Server, root: Option<&DataRoot>) -> Status {
    let range = match range_of(root) {
        Ok(r) => r,
        Err(message) => {
            return Status::Failed {
                exe: exe.map(Path::to_owned).unwrap_or_default(),
                message,
            };
        }
    };
    if let Some(started) = server.started(range.as_ref()) {
        return started;
    }
    match located(exe, range.as_ref()) {
        Ok((exe, version)) => Status::Stopped {
            exe,
            version: show(version),
            range: range.map(|r| r.text().to_owned()),
        },
        Err(status) => status,
    }
}

/// The server's status (`exe`: the studio's setting, if any).
#[tauri::command]
pub(crate) fn calib_light_status(
    exe: Option<PathBuf>,
    server: State<'_, Server>,
    root: State<'_, Option<DataRoot>>,
) -> Status {
    status(exe.as_deref(), &server, root.inner().as_ref())
}

/// Start `exe` (else the server as found) on a free loopback port, serving `pages` (calib-light's
/// `web/dist`) if given, and wait until it answers or fails; the server the shell started if it
/// runs already.
pub(crate) async fn start(
    exe: Option<&Path>,
    pages: Option<&Path>,
    server: &Server,
    range: Option<&Range>,
) -> Status {
    if let Some(started) = server.started(range)
        && matches!(started, Status::Running { .. } | Status::Starting { .. })
    {
        return started;
    }
    let (exe, version) = match located(exe, range) {
        Ok(found) => found,
        Err(status) => return status,
    };
    let pages = pages.filter(|p| !p.as_os_str().is_empty());
    let child = match process::spawn(&exe, version, pages) {
        Ok(c) => c,
        Err(message) => return Status::Failed { exe, message },
    };
    let url = child.url.clone();
    *server.0.lock().expect("server lock") = Some(child);
    http::wait_ready(server, exe, url, range.map(|r| r.text().to_owned())).await
}

/// Start the server, or return the running one the shell started.
#[tauri::command]
pub(crate) async fn calib_light_start(
    exe: Option<PathBuf>,
    pages: Option<PathBuf>,
    server: State<'_, Server>,
    root: State<'_, Option<DataRoot>>,
) -> Result<Status, String> {
    let range = range_of(root.inner().as_ref())?;
    Ok(start(exe.as_deref(), pages.as_deref(), &server, range.as_ref()).await)
}

/// Stop the server the shell started (only that one); its status after.
#[tauri::command]
pub(crate) fn calib_light_stop(
    exe: Option<PathBuf>,
    server: State<'_, Server>,
    root: State<'_, Option<DataRoot>>,
) -> Status {
    server.shutdown();
    status(exe.as_deref(), &server, root.inner().as_ref())
}

/// Choose the server's executable (`directory`: its pages folder, `web/dist`).
#[tauri::command]
pub(crate) async fn calib_light_pick(app: AppHandle, directory: bool) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    let picked = if directory {
        dialog
            .set_title("calib-light's pages (web/dist)")
            .blocking_pick_folder()
    } else {
        dialog.set_title("calib-light-server").blocking_pick_file()
    };
    picked.and_then(|p| p.into_path().ok())
}

/// Score the open cell with the running server's `POST /api/cell/score`: the server's answer
/// as it gives it (the studio maps it), or why it could not.
#[tauri::command]
pub(crate) async fn calib_light_score(
    request: score::ScoreRequest,
    server: State<'_, Server>,
    access: State<'_, Access>,
    root: State<'_, Option<DataRoot>>,
) -> Result<serde_json::Value, String> {
    let url = server
        .url()
        .ok_or("calib-light is not running: start it in the Light workspace")?;
    let mut request = request;
    if let Some(origin) = &request.origin {
        request.origin = Some(access.readable(origin)?);
    }
    if let Some(document) = &mut request.photometric.document {
        *document = access.readable(document)?;
    }
    let library = root.inner().as_ref().map(|r| r.root.clone());
    let scratch = crate::tools::Scratch::new("etendue-score").map_err(|e| format!("{e:#}"))?;
    let dir = scratch.0.clone();
    let files = tauri::async_runtime::spawn_blocking(move || {
        score::station_files(&request, &dir, library.as_deref())
    })
    .await
    .map_err(|e| format!("preparing the cell panicked: {e}"))?
    .map_err(|e| format!("{e:#}"))?;
    // The server reads the files while it answers: the scratch folder goes after.
    let answer = http::post_score(&url, &files.body()).await;
    drop(scratch);
    answer
}

/// Import a station document (picked, so readable) into the open project's folder (writable);
/// files already there are replaced only with `replace`.
#[tauri::command]
pub(crate) async fn calib_light_import_station(
    document: PathBuf,
    project: PathBuf,
    replace: bool,
    access: State<'_, Access>,
) -> Result<station::ImportOutcome, String> {
    let document = access.readable(&document)?;
    let project = access.writable(&project)?;
    tauri::async_runtime::spawn_blocking(move || station::import(&document, &project, replace))
        .await
        .map_err(|e| format!("the import panicked: {e}"))?
        .map_err(|e| format!("{e:#}"))
}
