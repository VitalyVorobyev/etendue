//! A cell's predicted light (`etendue-light`), from its files: the scene as loaded, its scenario
//! baked, its photometric document, and the meshes of its parts and robots.

use std::path::Path;

use anyhow::{Context, Result};
use etendue_light::station::Inputs;
use etendue_light::{MeshPiece, Meshes, Station, mesh_pieces};
use etendue_scene::BakedScenario;
use etendue_synth::occlusion::glb;
use etendue_synth::photometry::Photometric;

use crate::load::Loaded;

fn pieces(path: &Path) -> Result<Option<Vec<MeshPiece>>> {
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let bodies = glb::primitives(&bytes).with_context(|| format!("mesh {}", path.display()))?;
    Ok(Some(bodies.iter().flat_map(|b| mesh_pieces(b)).collect()))
}

/// What the light model takes of `loaded`'s meshes. Only an enclosure's walls meet them, so
/// without one nothing is read. A robot counts only when every link's mesh is there.
///
/// # Errors
///
/// If a mesh file exists but does not read or parse.
pub fn meshes(loaded: &Loaded) -> Result<Meshes> {
    let mut out = Meshes::default();
    if loaded.scene.enclosures.is_empty() {
        return Ok(out);
    }
    for part in &loaded.scene.parts {
        if let Some(p) = pieces(&loaded.dir.join(&part.mesh))? {
            out.parts.insert(part.id.clone(), p);
        }
    }
    for (robot, (manifest, dir)) in loaded.scene.robots.iter().zip(&loaded.manifests) {
        if robot.reflectance.is_none() {
            continue;
        }
        let links = manifest
            .visuals
            .iter()
            .map(|v| pieces(&dir.join(&v.mesh)))
            .collect::<Result<Option<Vec<_>>>>()?;
        if let Some(links) = links {
            let area = links.iter().flatten().map(|p| p.area_m2).sum();
            out.robots.insert(robot.id.clone(), area);
        }
    }
    Ok(out)
}

/// The station of `loaded` at the captures of `baked`, behind the sensor of `photometric`.
///
/// # Errors
///
/// A mesh that does not parse, or a cell the prediction does not cover.
pub fn station(
    loaded: &Loaded,
    baked: &BakedScenario,
    photometric: &Photometric,
) -> Result<Station> {
    Ok(Station::new(&Inputs {
        scene: &loaded.scene,
        baked,
        photometric,
        optics: &loaded.optics,
        prints: &loaded.prints,
        meshes: &meshes(loaded)?,
    })?)
}
