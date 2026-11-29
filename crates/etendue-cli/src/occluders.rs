//! The scene's occluding meshes, read from disk (P22a): what `etendue render` draws — every robot
//! link's visual GLB and every scene part's GLB — as `etendue_synth::occlusion` occluders.
//!
//! Occlusion is on by default. A mesh that is not on disk (robot meshes are built by
//! `tools/robot-assets/build.py`, and are git-ignored) is left out and named in
//! [`SceneOccluders::missing`]; `etendue gt` warns about it, and `gt.json`'s `occluders` lists
//! the frames that were tested.

use std::path::Path;

use anyhow::{Context, Result};
use etendue_synth::occlusion::{Occluder, Occluders};

use crate::load::Loaded;

/// The meshes found, and those that were not.
#[derive(Debug, Default)]
pub struct SceneOccluders {
    /// Every mesh found, attached to its frame.
    pub occluders: Occluders,
    /// The frames whose mesh file is missing.
    pub missing: Vec<String>,
}

/// Read every robot visual and part mesh of `loaded`.
///
/// # Errors
///
/// If a mesh file exists but does not read or parse.
pub fn read(loaded: &Loaded) -> Result<SceneOccluders> {
    let mut out = SceneOccluders::default();
    let mut add = |frame: String, path: &Path| -> Result<()> {
        if !path.is_file() {
            out.missing.push(frame);
            return Ok(());
        }
        let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
        let occluder = Occluder::from_glb(frame, &bytes)
            .with_context(|| format!("mesh {}", path.display()))?;
        out.occluders.push(occluder);
        Ok(())
    };
    for (robot, (manifest, dir)) in loaded.scene.robots.iter().zip(&loaded.manifests) {
        for v in &manifest.visuals {
            add(format!("{}/{}", robot.id, v.link), &dir.join(&v.mesh))?;
        }
    }
    for part in &loaded.scene.parts {
        add(part.id.clone(), &loaded.dir.join(&part.mesh))?;
    }
    Ok(out)
}

/// [`read`] when `on`, its warning on stderr; no occluder when not.
///
/// # Errors
///
/// As [`read`].
pub fn read_if(loaded: &Loaded, on: bool) -> Result<Occluders> {
    if !on {
        return Ok(Occluders::none());
    }
    let found = read(loaded)?;
    if let Some(w) = found.warning() {
        eprintln!("warning: {w}");
    }
    Ok(found.occluders)
}

impl SceneOccluders {
    /// A warning for the meshes that are missing, if any.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        missing_warning(&self.missing)
    }
}

/// The warning for meshes of `frames` that are missing, if any.
#[must_use]
pub fn missing_warning(frames: &[String]) -> Option<String> {
    (!frames.is_empty()).then(|| {
        format!(
            "occlusion: {} mesh(es) missing, not tested ({}); build the robot assets \
             (tools/robot-assets/build.py)",
            frames.len(),
            frames.join(", ")
        )
    })
}
