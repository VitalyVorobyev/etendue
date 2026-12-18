//! Writing scene documents somewhere else than where they were read.
//!
//! A scene names files by paths relative to the scene file: its robots'
//! manifests (`robots[].manifest`) and its parts' meshes (`parts[].mesh`);
//! nothing else in a scene is a path. Saved to another folder, those paths
//! must be rewritten, or the scene no longer finds them. [`rebase_paths`] does
//! that: it resolves each against the folder the scene came from (a manifest
//! also in the robot library) and rewrites it relative to the new folder, or
//! as an absolute path when there is none (another Windows drive).

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use serde_json::Value;

/// `target` relative to the directory `base`, with `/` separators; `None`
/// when no relative path exists (different Windows drives). Both must be
/// absolute and free of `.`/`..`.
pub fn relative(target: &Path, base: &Path) -> Option<String> {
    let t: Vec<Component> = target.components().collect();
    let b: Vec<Component> = base.components().collect();
    if t.first() != b.first() {
        return None;
    }
    let common = t.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = vec!["..".to_owned(); b.len() - common];
    parts.extend(
        t[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    Some(if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    })
}

/// Where a scene robot's manifest is: `manifest` relative to `from` (the
/// folder the scene came from) if that file exists, else the robot library's
/// copy (`<library>/assets/robots/<folder>/<file>`, or the local-only
/// `assets/robots-local/`, by the manifest path's last two components).
fn find_manifest(manifest: &str, from: Option<&Path>, library: Option<&Path>) -> Option<PathBuf> {
    if let Some(found) = from.map(|d| d.join(manifest)).filter(|p| p.is_file()) {
        return dunce::canonicalize(found).ok();
    }
    let path = Path::new(manifest);
    let file = path.file_name()?;
    let folder = path.parent()?.file_name()?;
    let library = library?;
    ["assets/robots", "assets/robots-local"]
        .iter()
        .map(|dir| library.join(dir).join(folder).join(file))
        .find(|candidate| candidate.is_file())
        .and_then(|candidate| dunce::canonicalize(candidate).ok())
}

/// `found` as a scene in the directory `to` names it: relative to `to`, or
/// absolute when no relative path exists.
fn rebased(found: &Path, to: &Path) -> String {
    relative(found, to).unwrap_or_else(|| found.to_string_lossy().into_owned())
}

/// Rewrite the paths of a scene document (as JSON) for a scene file saved in
/// the directory `to`:
/// - `robots[].manifest`, found relative to `from` (where the scene was read,
///   if anywhere), then in `library`;
/// - `parts[].mesh`, found relative to `from`. A mesh found nowhere is left as
///   written: ground truth goes on without it (it hides nothing), and a render
///   names it as missing.
///
/// A file on another Windows drive than `to` is written as an absolute path,
/// which the scene loader joins onto the scene's folder unchanged.
///
/// # Errors
///
/// If a manifest is found nowhere, or `to` does not exist.
pub fn rebase_paths(
    scene: &mut Value,
    from: Option<&Path>,
    to: &Path,
    library: Option<&Path>,
) -> Result<()> {
    let to = dunce::canonicalize(to).with_context(|| format!("{}", to.display()))?;
    rebase_manifests(scene, from, &to, library)?;
    rebase_meshes(scene, from, &to);
    Ok(())
}

/// `scene.robots[].manifest` for [`rebase_paths`]; `to` is canonical.
fn rebase_manifests(
    scene: &mut Value,
    from: Option<&Path>,
    to: &Path,
    library: Option<&Path>,
) -> Result<()> {
    let Some(robots) = scene.get_mut("robots").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    for robot in robots {
        let id = robot
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_owned();
        let Some(manifest) = robot.get("manifest").and_then(Value::as_str) else {
            continue;
        };
        let found = find_manifest(manifest, from, library)
            .ok_or_else(|| anyhow!("robot `{id}`: manifest {manifest} not found"))?;
        robot["manifest"] = Value::String(rebased(&found, to));
    }
    Ok(())
}

/// `scene.parts[].mesh` for [`rebase_paths`]; `to` is canonical.
fn rebase_meshes(scene: &mut Value, from: Option<&Path>, to: &Path) {
    let Some(parts) = scene.get_mut("parts").and_then(Value::as_array_mut) else {
        return;
    };
    for part in parts {
        let found = part
            .get("mesh")
            .and_then(Value::as_str)
            .zip(from)
            .map(|(mesh, from)| from.join(mesh))
            .filter(|p| p.is_file())
            .and_then(|p| dunce::canonicalize(p).ok());
        if let Some(found) = found {
            part["mesh"] = Value::String(rebased(&found, to));
        }
    }
}

/// Write `doc` as pretty JSON (with a final newline) to `path`.
///
/// # Errors
///
/// If the file cannot be written.
pub fn write_json(path: &Path, doc: &Value) -> Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(doc)? + "\n")
        .with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
    }

    #[test]
    fn relative_paths_climb_and_descend() {
        let r = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(r("/a/b/c.json", "/a/d").as_deref(), Some("../b/c.json"));
        assert_eq!(r("/a/b/c.json", "/a/b").as_deref(), Some("c.json"));
        assert_eq!(r("/a", "/a").as_deref(), Some("."));
        assert_eq!(r("/x/y", "/a/b/c").as_deref(), Some("../../../x/y"));
    }

    #[test]
    fn manifests_follow_the_scene_to_its_new_folder() {
        let root = repo();
        let example = root.join("examples/eye_in_hand_ur5e");
        let mut scene: Value =
            serde_json::from_str(&std::fs::read_to_string(example.join("scene.json")).unwrap())
                .unwrap();
        // On Windows the temporary folder may be on another drive than the checkout: the
        // manifest is then absolute.
        let out = tempfile::tempdir().unwrap();
        rebase_paths(&mut scene, Some(&example), out.path(), Some(&root)).unwrap();
        let manifest = scene["robots"][0]["manifest"].as_str().unwrap();
        let manifest = out.path().join(manifest);
        assert!(
            manifest.parent().unwrap().join("robot.urdf").is_file(),
            "{}",
            manifest.display()
        );

        // A scene from nowhere (dropped files) finds its robots in the library.
        let mut dropped: Value = serde_json::json!({
            "robots": [{"id": "ur5e", "manifest": "whatever/ur5e/robot.json"}]
        });
        rebase_paths(&mut dropped, None, out.path(), Some(&root)).unwrap();
        let m = dropped["robots"][0]["manifest"].as_str().unwrap();
        assert!(out.path().join(m).is_file(), "{m}");

        let mut missing: Value =
            serde_json::json!({"robots": [{"id": "x", "manifest": "nope/robot.json"}]});
        assert!(rebase_paths(&mut missing, None, out.path(), Some(&root)).is_err());
    }

    #[test]
    fn part_meshes_follow_the_scene_to_its_new_folder() {
        // A cell whose part mesh sits in the project's `meshes/`, beside the cell's folder.
        let project = tempfile::tempdir().unwrap();
        let cell = project.path().join("cell");
        std::fs::create_dir_all(cell.join("local")).unwrap();
        std::fs::create_dir_all(project.path().join("meshes")).unwrap();
        std::fs::write(project.path().join("meshes/block.glb"), b"glTF").unwrap();
        std::fs::write(cell.join("local/fixture.glb"), b"glTF").unwrap();
        let mut scene = serde_json::json!({"parts": [
            {"id": "block", "mesh": "../meshes/block.glb"},
            {"id": "fixture", "mesh": "local/fixture.glb"},
            {"id": "gone", "mesh": "../meshes/gone.glb"}
        ]});
        // Written two folders further down, as a preview dataset is (`datasets/_preview/<cell>`).
        let out = project.path().join("datasets/_preview/cell");
        std::fs::create_dir_all(&out).unwrap();
        rebase_paths(&mut scene, Some(&cell), &out, None).unwrap();
        assert_eq!(scene["parts"][0]["mesh"], "../../../meshes/block.glb");
        assert_eq!(scene["parts"][1]["mesh"], "../../../cell/local/fixture.glb");
        for i in 0..2 {
            let mesh = out.join(scene["parts"][i]["mesh"].as_str().unwrap());
            assert!(mesh.is_file(), "{}", mesh.display());
        }
        // A mesh found nowhere is left as written, and so is every mesh of a scene from nowhere.
        assert_eq!(scene["parts"][2]["mesh"], "../meshes/gone.glb");
        let mut dropped =
            serde_json::json!({"parts": [{"id": "block", "mesh": "../meshes/block.glb"}]});
        rebase_paths(&mut dropped, None, &out, None).unwrap();
        assert_eq!(dropped["parts"][0]["mesh"], "../meshes/block.glb");
    }
}
