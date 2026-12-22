//! What the open cell's light lets the detector find, predicted without a render, and lights that
//! would let it find more (`etendue light`, on the cell as edited).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use etendue_kinematics::BakeOptions;
use etendue_light::{Progress, Request, Score, Station, Suggestions};
use etendue_scene::ScenarioSpec;
use serde::Deserialize;
use serde_json::Value;
use tauri::State;
use tauri::ipc::Channel;

use crate::access::Access;
use crate::photometric::PhotometricRequest;
use crate::{DataRoot, Runs, docs};

/// The open cell as edited.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CellRequest {
    /// The scene.
    pub scene: Value,
    /// The scene file it was read from, if any: its paths resolve relative to it.
    pub origin: Option<PathBuf>,
    /// The scenario, whose captures are predicted.
    pub scenario: ScenarioSpec,
    /// The photometric document and the studio's changes to it; none: a typical camera.
    pub photometric: PhotometricRequest,
}

/// `request` as the predictor takes it, its files found in its own folder or in `library`.
fn station(request: &CellRequest, library: Option<&Path>) -> Result<Station> {
    let scratch = crate::tools::Scratch::new("etendue-light")?;
    let dir = dunce::canonicalize(&scratch.0)?;
    let mut scene = request.scene.clone();
    let from = request.origin.as_deref().and_then(Path::parent);
    docs::rebase_paths(&mut scene, from, &dir, library)?;
    let path = dir.join("scene.json");
    docs::write_json(&path, &scene)?;
    let loaded = etendue_cli::load(&path)?;
    let baked = etendue_kinematics::bake_with(
        &loaded.scene,
        &request.scenario,
        &loaded.models,
        BakeOptions::default(),
    )?;
    let settings = match request.photometric.resolve()? {
        Some(settings) => settings,
        None => request
            .photometric
            .resolve_typical(&loaded, &[])?
            .context("the cell has no light, or a camera has no lens")?,
    };
    etendue_cli::light::station(&loaded, &baked, &settings)
}

/// `request` with every path checked against what the studio opened.
fn allowed(mut request: CellRequest, access: &Access) -> Result<CellRequest, String> {
    if let Some(origin) = &request.origin {
        request.origin = Some(access.readable(origin)?);
    }
    if let Some(document) = &mut request.photometric.document {
        *document = access.readable(document)?;
    }
    Ok(request)
}

/// Predict the open cell's score.
#[tauri::command]
pub(crate) async fn light_score(
    request: CellRequest,
    access: State<'_, Access>,
    root: State<'_, Option<DataRoot>>,
) -> Result<Score, String> {
    let request = allowed(request, &access)?;
    let library = root.inner().as_ref().map(|r| r.root.clone());
    tauri::async_runtime::spawn_blocking(move || {
        Ok(etendue_light::score(&station(
            &request,
            library.as_deref(),
        )?)?)
    })
    .await
    .map_err(|e| format!("the prediction panicked: {e}"))?
    .map_err(|e: anyhow::Error| format!("{e:#}"))
}

fn suggest(
    request: &CellRequest,
    options: &Request,
    library: Option<&Path>,
    progress: &(dyn Fn(Progress) + Sync),
    cancel: &Arc<AtomicBool>,
) -> Result<Suggestions> {
    let station = station(request, library)?;
    let stop = || cancel.load(Ordering::Relaxed);
    Ok(etendue_light::suggest(&station, options, progress, &stop)?)
}

/// Search lights for the open cell as run `run_id`; cancelled, it answers with what it has.
#[tauri::command]
pub(crate) async fn light_suggest(
    run_id: String,
    request: CellRequest,
    options: Request,
    on_progress: Channel<Progress>,
    runs: State<'_, Runs>,
    access: State<'_, Access>,
    root: State<'_, Option<DataRoot>>,
) -> Result<Suggestions, String> {
    let request = allowed(request, &access)?;
    let library = root.inner().as_ref().map(|r| r.root.clone());
    let cancel = runs.start(&run_id);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let progress = |p: Progress| {
            let _ = on_progress.send(p);
        };
        suggest(&request, &options, library.as_deref(), &progress, &cancel)
    })
    .await;
    runs.finish(&run_id);
    result
        .map_err(|e| format!("the search panicked: {e}"))?
        .map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
    }

    /// The ring-grid example, its camera given a lens.
    fn request() -> CellRequest {
        let read = |p: PathBuf| -> Value {
            serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
        };
        let dir = repo().join("examples/ringgrid_cover_ur5e");
        let mut scene = read(dir.join("scene.json"));
        let camera = read(repo().join("examples/library/cameras/imx174_lm25hc.json"));
        for key in ["params", "resolution", "optics"] {
            scene["cameras"][0][key] = camera["camera"][key].clone();
        }
        CellRequest {
            scene,
            origin: Some(dir.join("scene.json")),
            scenario: serde_json::from_value(read(dir.join("scenario.json"))).unwrap(),
            photometric: serde_json::from_str("{}").unwrap(),
        }
    }

    #[test]
    fn an_edited_cell_is_predicted_with_a_typical_camera() {
        let request = request();
        let station = station(&request, Some(&repo())).unwrap();
        let score = etendue_light::score(&station).unwrap();
        assert!(score.whole > 0);
        assert!((0.0..=1.0).contains(&score.share));
        // Its light turned off, there is nothing to predict.
        let mut dark = request;
        for l in dark.scene["lights"].as_array_mut().unwrap() {
            l["power_w"] = 0.0.into();
        }
        dark.scene.as_object_mut().unwrap().remove("ambient");
        let e = super::station(&dark, Some(&repo())).unwrap_err();
        assert!(e.to_string().contains("no light"), "{e:#}");
    }

    #[test]
    fn a_cancelled_search_answers() {
        let options = Request {
            samples: 8,
            ..Request::default()
        };
        let cancel = Arc::new(AtomicBool::new(true));
        let found = suggest(&request(), &options, Some(&repo()), &|_| {}, &cancel).unwrap();
        assert!(found.suggestions.is_empty());
        assert!(found.present.whole > 0);
    }
}
