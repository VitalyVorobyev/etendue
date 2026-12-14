//! Which manifest a dataset argument names: a path, or an id of `local/datasets.toml`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// The git-ignored file naming the datasets on this machine, under the root etendue runs from:
/// `id = "path/to/dataset.toml"` per line, a relative path read from the file's folder.
pub const LOCAL_DATASETS: &str = "local/datasets.toml";

/// calibration-rs's public datasets (in its repository's `data/<id>`). etendue does not look for
/// them anywhere: like any dataset, `local/datasets.toml` names where this machine has them.
pub const PUBLIC: &[&str] = &["kuka_1", "DS8"];

/// Where calibration-rs's public datasets are published.
const PUBLIC_DATA: &str = "https://github.com/VitalyVorobyev/calibration-rs/tree/main/data";

/// A real dataset: its manifest (calibration-rs's `dataset.toml`), and the id that named it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DatasetSource {
    /// The id it was named by, if any (a private dataset is known by it alone in anything
    /// committed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The manifest's path.
    pub manifest: String,
}

impl DatasetSource {
    /// The manifest's path.
    #[must_use]
    pub fn manifest(&self) -> &Path {
        Path::new(&self.manifest)
    }

    /// The folder the manifest's relative paths are read from.
    #[must_use]
    pub fn base_dir(&self) -> PathBuf {
        self.manifest()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// The id, or the manifest's path.
    #[must_use]
    pub fn name(&self) -> String {
        self.id.clone().unwrap_or_else(|| self.manifest.clone())
    }
}

/// The dataset `arg` names, from `root` (the folder etendue runs from):
/// - an existing manifest file, or a folder holding `dataset.toml`;
/// - else an id of [`LOCAL_DATASETS`] under `root`. A public id ([`PUBLIC`]) it does not name
///   is an error that says where to get the dataset.
///
/// # Errors
///
/// When `arg` names nothing, `local/datasets.toml` does not read, or the manifest it names does
/// not exist.
pub fn resolve(arg: &str, root: &Path) -> Result<DatasetSource> {
    let path = Path::new(arg);
    if path.is_file() {
        return Ok(source(None, path.to_path_buf()));
    }
    if path.is_dir() {
        for name in ["dataset.toml", "dataset.json"] {
            let manifest = path.join(name);
            if manifest.is_file() {
                return Ok(source(None, manifest));
            }
        }
        bail!("{} holds no dataset.toml or dataset.json", path.display());
    }
    let local = root.join(LOCAL_DATASETS);
    if let Some(manifest) = local_entry(&local, arg)? {
        if !manifest.is_file() {
            bail!(
                "{} names `{arg}` as {}, which does not exist",
                local.display(),
                manifest.display()
            );
        }
        return Ok(source(Some(arg), manifest));
    }
    if PUBLIC.contains(&arg) {
        bail!(
            "the public dataset `{arg}` is not named in {}: download it ({PUBLIC_DATA}/{arg}) \
             and add `{arg} = \"<path>/dataset.toml\"` there",
            local.display()
        );
    }
    bail!(
        "`{arg}` is not a manifest, a folder with dataset.toml, or an id of {}",
        local.display()
    )
}

/// A dataset `local/datasets.toml` names, or a public one it does not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LocalDataset {
    pub id: String,
    /// Whether its manifest is there (a public id the file does not name is not).
    pub found: bool,
}

/// The ids [`LOCAL_DATASETS`] under `root` names, sorted, with whether each manifest
/// exists; then the [`PUBLIC`] ids it does not name. No file, no local ids.
///
/// # Errors
///
/// A [`LOCAL_DATASETS`] that does not read.
pub fn local_datasets(root: &Path) -> Result<Vec<LocalDataset>> {
    let local = root.join(LOCAL_DATASETS);
    let mut out = Vec::new();
    if local.is_file() {
        let text = std::fs::read_to_string(&local)
            .with_context(|| format!("reading {}", local.display()))?;
        let ids: toml::Table =
            toml::from_str(&text).with_context(|| format!("reading {}", local.display()))?;
        for id in ids.keys() {
            let found = local_entry(&local, id)?.is_some_and(|m| m.is_file());
            out.push(LocalDataset {
                id: id.clone(),
                found,
            });
        }
    }
    for id in PUBLIC {
        if !out.iter().any(|d| d.id == *id) {
            out.push(LocalDataset {
                id: (*id).to_owned(),
                found: false,
            });
        }
    }
    Ok(out)
}

fn source(id: Option<&str>, manifest: PathBuf) -> DatasetSource {
    DatasetSource {
        id: id.map(str::to_owned),
        manifest: manifest.to_string_lossy().into_owned(),
    }
}

/// The manifest `local` gives `id`, read from `local`'s folder; `None` without the file or the id.
fn local_entry(local: &Path, id: &str) -> Result<Option<PathBuf>> {
    if !local.is_file() {
        return Ok(None);
    }
    let text =
        std::fs::read_to_string(local).with_context(|| format!("reading {}", local.display()))?;
    let ids: BTreeMap<String, String> =
        toml::from_str(&text).with_context(|| format!("reading {}", local.display()))?;
    Ok(ids.get(id).map(|p| {
        local
            .parent()
            .map_or_else(|| PathBuf::from(p), |dir| dir.join(p))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("etendue-real-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_path_or_an_id() {
        let root = scratch("resolve").join("etendue");
        std::fs::create_dir_all(root.join("local")).unwrap();
        let data = root.join("../data/mine");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("dataset.toml"), "").unwrap();
        // A manifest by path, and its folder.
        let manifest = data.join("dataset.toml");
        let by_path = resolve(manifest.to_str().unwrap(), &root).unwrap();
        assert_eq!(by_path.id, None);
        assert_eq!(by_path.manifest(), manifest);
        assert_eq!(by_path.base_dir(), data);
        let by_dir = resolve(data.to_str().unwrap(), &root).unwrap();
        assert_eq!(by_dir.manifest(), manifest);
        // An id, read from local/.
        std::fs::write(
            root.join(LOCAL_DATASETS),
            "mine = \"../../data/mine/dataset.toml\"\n",
        )
        .unwrap();
        let by_id = resolve("mine", &root).unwrap();
        assert_eq!(by_id.id.as_deref(), Some("mine"));
        assert_eq!(
            by_id.manifest(),
            root.join("local/../../data/mine/dataset.toml")
        );
        assert_eq!(by_id.name(), "mine");
        // A public id is not looked for beside etendue, even where a checkout has it.
        let kuka = root.join("../calibration-rs/data/kuka_1");
        std::fs::create_dir_all(&kuka).unwrap();
        std::fs::write(kuka.join("dataset.toml"), "").unwrap();
        let e = resolve("kuka_1", &root).unwrap_err().to_string();
        assert!(e.contains("public dataset `kuka_1`"), "{e}");
        assert!(e.contains("data/kuka_1"), "{e}");
        // An unknown id is nothing.
        let e = resolve("theirs", &root).unwrap_err().to_string();
        assert!(e.contains("is not a manifest"), "{e}");
    }

    #[test]
    fn local_datasets_list_the_file_then_the_public_ids_it_lacks() {
        let root = scratch("list");
        assert_eq!(
            local_datasets(&root).unwrap(),
            PUBLIC
                .iter()
                .map(|id| LocalDataset {
                    id: (*id).into(),
                    found: false
                })
                .collect::<Vec<_>>()
        );
        std::fs::create_dir_all(root.join("local/data")).unwrap();
        std::fs::write(root.join("local/data/dataset.toml"), "").unwrap();
        std::fs::write(
            root.join(LOCAL_DATASETS),
            "mine = \"data/dataset.toml\"\nkuka_1 = \"/no/such/dataset.toml\"\n",
        )
        .unwrap();
        let ids: Vec<(String, bool)> = local_datasets(&root)
            .unwrap()
            .into_iter()
            .map(|d| (d.id, d.found))
            .collect();
        assert_eq!(
            ids,
            [("kuka_1", false), ("mine", true), ("DS8", false)].map(|(i, f)| (i.to_owned(), f))
        );
    }

    #[test]
    fn a_local_id_whose_manifest_is_missing_is_an_error() {
        let root = scratch("missing");
        std::fs::create_dir_all(root.join("local")).unwrap();
        std::fs::write(
            root.join(LOCAL_DATASETS),
            "gone = \"/no/such/dataset.toml\"\n",
        )
        .unwrap();
        let e = resolve("gone", &root).unwrap_err().to_string();
        assert!(e.contains("does not exist"), "{e}");
    }
}
