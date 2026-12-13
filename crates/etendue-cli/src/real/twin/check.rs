//! Are the views rebuilt from a kept run's detections ([`super::run_views`]) the views its result
//! used? Checked by the images the export names, and refused for a distortion-aware run whose
//! result took others ([`DistortionAwareViews`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::views::RunViews;

/// Refuse `views` rebuilt from a run's detections unless they are the views its result (`export`)
/// used: as many as the `usable` views it calibrated and, where the export names its images
/// (`diagnostics.image_manifest`) as the dataset's folder does, the same images in the same
/// views. A view counts as the same
/// when it shares an image with the export's view of that index and no image of it lies in another
/// view of the export. A camera's images may differ within a view: a distortion-aware result
/// detects through each camera's lens, which can keep a camera the plain detections left out.
///
/// # Errors
///
/// [`DistortionAwareViews`] when `distortion_aware` (the views are rebuilt from the plain
/// detections, the result took others); otherwise when they differ: the images changed since.
pub(crate) fn check_views(
    run: &Path,
    views: &RunViews,
    usable: usize,
    export: &serde_json::Value,
    distortion_aware: bool,
) -> Result<()> {
    let differ = |detail: String| -> anyhow::Error {
        if distortion_aware {
            DistortionAwareViews {
                run: run.to_path_buf(),
                detail,
            }
            .into()
        } else {
            anyhow::anyhow!("{detail}: the images changed since")
        }
    };
    if views.views.len() != usable {
        return Err(differ(format!(
            "the detection cache gives {} views, the run calibrated {usable}",
            views.views.len()
        )));
    }
    let Some(frames) = export
        .pointer("/diagnostics/image_manifest/frames")
        .and_then(serde_json::Value::as_array)
    else {
        return if distortion_aware {
            Err(differ("the result names no images".to_owned()))
        } else {
            Ok(())
        };
    };
    let mut exported: HashMap<PathBuf, usize> = HashMap::new();
    for frame in frames {
        let kind = frame.get("kind").and_then(serde_json::Value::as_str);
        if kind.is_some_and(|k| k != "target") {
            continue;
        }
        let (Some(view), Some(path)) = (
            frame.get("view").and_then(serde_json::Value::as_u64),
            frame.get("path").and_then(serde_json::Value::as_str),
        ) else {
            continue;
        };
        exported.insert(PathBuf::from(path), usize::try_from(view)?);
    }
    // An export that names none of the images as the dataset's folder spells them (one imported
    // from elsewhere, say) is checked by the count alone; a distortion-aware run's export is
    // always etendue's own.
    let named = views.paths.iter().flatten().flatten();
    if !distortion_aware && !named.clone().any(|p| exported.contains_key(p)) {
        return Ok(());
    }
    let mut shared = vec![false; usable];
    for (view, cameras) in views.paths.iter().enumerate() {
        for path in cameras.iter().flatten() {
            match exported.get(path) {
                Some(&v) if v == view => shared[view] = true,
                Some(&v) => {
                    return Err(differ(format!(
                        "{} is in view {view} of the detections and in view {v} of the result",
                        path.display()
                    )));
                }
                None => {}
            }
        }
    }
    if let Some(view) = shared.iter().position(|s| !s) {
        return Err(differ(format!(
            "view {view} of the detections shares no image with the result's view {view}"
        )));
    }
    Ok(())
}

/// A distortion-aware run (`detector.ringgrid.distortion_aware`) whose views, rebuilt from its
/// plain detections (its first pass), are not the views its result used: the result detected
/// through each camera's lens, which kept other views. A replay or twin of it would pose other
/// views than the calibration's, so it is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DistortionAwareViews {
    /// The run's folder.
    pub run: PathBuf,
    /// How the views differ.
    pub detail: String,
}

impl std::fmt::Display for DistortionAwareViews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} is a distortion-aware run whose result took other views than its plain \
             detections give ({}): its views cannot be rebuilt, so it cannot be replayed; replay \
             a run calibrated without `detector.ringgrid.distortion_aware`",
            self.run.display(),
            self.detail
        )
    }
}

impl std::error::Error for DistortionAwareViews {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real::twin::TakenView;

    fn views(paths: &[&[Option<&str>]]) -> RunViews {
        RunViews {
            views: paths
                .iter()
                .map(|_| TakenView {
                    base_se3_tcp: None,
                    cameras: Vec::new(),
                    laser: Vec::new(),
                })
                .collect(),
            paths: paths
                .iter()
                .map(|v| v.iter().map(|p| p.map(PathBuf::from)).collect())
                .collect(),
        }
    }

    fn export(frames: &[(usize, usize, &str)]) -> serde_json::Value {
        let frames: Vec<_> = frames
            .iter()
            .map(|(view, camera, path)| serde_json::json!({"view": view, "camera": camera, "path": path}))
            .chain(std::iter::once(
                serde_json::json!({"view": 0, "camera": 0, "path": "laser/0.png", "kind": "laser"}),
            ))
            .collect();
        serde_json::json!({"diagnostics": {"image_manifest": {"root": ".", "frames": frames}}})
    }

    /// The views rebuilt from the detections are the result's when they share each view's
    /// images; a camera may differ within a view (a distortion-aware result can keep a camera the
    /// plain detections left out), a view may not.
    #[test]
    fn the_views_are_the_results_by_their_images() {
        let run = Path::new("run");
        let rebuilt = views(&[
            &[Some("a/0.png"), None],
            &[Some("a/1.png"), Some("b/1.png")],
        ]);
        let same = export(&[(0, 0, "a/0.png"), (0, 1, "b/0.png"), (1, 0, "a/1.png")]);
        check_views(run, &rebuilt, 2, &same, true).unwrap();
        check_views(run, &rebuilt, 2, &same, false).unwrap();
        // No image manifest (an older export), or one that spells no image as the dataset's
        // folder does (an imported export): the count alone, unless distortion-aware.
        check_views(run, &rebuilt, 2, &serde_json::json!({}), false).unwrap();
        assert!(check_views(run, &rebuilt, 2, &serde_json::json!({}), true).is_err());
        let elsewhere = export(&[(0, 0, "/data/a/0.png"), (1, 0, "/data/a/1.png")]);
        check_views(run, &rebuilt, 2, &elsewhere, false).unwrap();
        assert!(check_views(run, &rebuilt, 2, &elsewhere, true).is_err());

        // As many views, but another set: the plain detections kept view 2, the result view 1.
        let other = export(&[(0, 0, "a/0.png"), (1, 0, "a/2.png"), (1, 1, "b/2.png")]);
        let error = check_views(run, &rebuilt, 2, &other, true).unwrap_err();
        let typed = error.downcast_ref::<DistortionAwareViews>().expect("typed");
        assert!(typed.detail.contains("view 1"), "{error}");
        assert!(error.to_string().contains("cannot be replayed"), "{error}");
        let error = check_views(run, &rebuilt, 2, &other, false).unwrap_err();
        assert!(error.downcast_ref::<DistortionAwareViews>().is_none());
        assert!(error.to_string().contains("images changed"), "{error}");

        // An image in another view, and another count.
        let moved = export(&[(0, 0, "a/1.png"), (1, 0, "a/0.png")]);
        assert!(check_views(run, &rebuilt, 2, &moved, false).is_err());
        let error = check_views(run, &rebuilt, 3, &same, true).unwrap_err();
        assert!(
            error.downcast_ref::<DistortionAwareViews>().is_some(),
            "{error}"
        );
    }
}
