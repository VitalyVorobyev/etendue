//! What a project's cells have to show for themselves on the Projects page: for each cell with a
//! dataset (`<project>/datasets/<cell>`), one of its images, how many it has, what the detector
//! found in them and how well the kept calibration reprojects. Read from the files `etendue render
//! | detect | calibrate` wrote; a cell without them, or a file that does not read, says nothing.

use std::path::{Path, PathBuf};

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::access::Access;

/// A cell's kept results.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CellResult {
    pub(crate) cell: String,
    /// One of its images of the target.
    pub(crate) image: Option<PathBuf>,
    /// How many images of the target it has, over all cameras.
    pub(crate) images: usize,
    /// Features the detector found in them.
    pub(crate) features: Option<usize>,
    /// The kept calibration's mean reprojection error, px.
    pub(crate) reprojection_px: Option<f64>,
}

#[derive(Deserialize)]
struct Features {
    captures: Vec<Capture>,
}

#[derive(Deserialize)]
struct Capture {
    views: Vec<View>,
}

#[derive(Deserialize)]
struct View {
    #[serde(default)]
    points: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct Calibration {
    reports: Vec<Report>,
}

#[derive(Deserialize)]
struct Report {
    residuals: Residuals,
}

#[derive(Deserialize)]
struct Residuals {
    mean_px: f64,
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// The entries of `dir`, in name order; none when it is not a folder.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| Some(e.ok()?.path())).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// What the dataset of `cell` in `project` holds; `None` without images.
fn result(project: &Path, cell: &str) -> Option<CellResult> {
    let dir = project.join("datasets").join(cell);
    let images: Vec<PathBuf> = entries(&dir.join("images"))
        .iter()
        .flat_map(|camera| entries(camera))
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy());
            name.is_some_and(|n| n.ends_with(".png") && !n.ends_with("_laser.png"))
        })
        .collect();
    Some(CellResult {
        cell: cell.to_owned(),
        image: Some(images.first()?.clone()),
        images: images.len(),
        features: read::<Features>(&dir.join("features.json")).map(|f| {
            let views = f.captures.iter().flat_map(|c| &c.views);
            views.map(|v| v.points.len()).sum()
        }),
        reprojection_px: read::<Calibration>(&dir.join("calibration.json"))
            .and_then(|c| Some(c.reports.first()?.residuals.mean_px)),
    })
}

/// The kept results of `cells` in the project folder `project` (readable): those that have any.
#[tauri::command]
pub(crate) async fn cell_results(
    project: PathBuf,
    cells: Vec<String>,
    access: State<'_, Access>,
) -> Result<Vec<CellResult>, String> {
    let project = access.readable(&project)?;
    tauri::async_runtime::spawn_blocking(move || {
        cells
            .iter()
            .filter(|c| etendue_scene::project::is_project_path(c))
            .filter_map(|c| result(&project, c))
            .collect()
    })
    .await
    .map_err(|e| format!("reading the results panicked: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_shows_what_its_dataset_holds() {
        let project = tempfile::tempdir().unwrap();
        let dir = project.path().join("datasets/ring");
        for camera in ["a", "b"] {
            let images = dir.join("images").join(camera);
            std::fs::create_dir_all(&images).unwrap();
            for name in ["cap_000.png", "cap_000_laser.png", "cap_001.png"] {
                std::fs::write(images.join(name), "").unwrap();
            }
        }
        let seen = result(project.path(), "ring").unwrap();
        assert_eq!(seen.image, Some(dir.join("images/a/cap_000.png")));
        assert_eq!(
            (seen.images, seen.features, seen.reprojection_px),
            (4, None, None)
        );

        std::fs::write(
            dir.join("features.json"),
            r#"{"captures": [{"views": [{"points": [1, 2]}, {"points": [3]}, {}]}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("calibration.json"),
            r#"{"reports": [{"residuals": {"mean_px": 0.05}}]}"#,
        )
        .unwrap();
        let seen = result(project.path(), "ring").unwrap();
        assert_eq!((seen.features, seen.reprojection_px), (Some(3), Some(0.05)));
        assert_eq!(result(project.path(), "other"), None);
    }
}
