//! The Real workspace's commands, without the webview: where runs are kept, which datasets are
//! read, and (gate G20e, on local data) that the studio's twin report is the CLI's bit for bit.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

fn repo() -> PathBuf {
    dunce::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")).unwrap()
}

fn nothing(_: Progress) {}

fn quiet() -> Control<'static> {
    Control::new(&nothing, None)
}

#[test]
fn a_dataset_is_kept_under_its_id_or_its_folders_name() {
    let datasets = Path::new("/data");
    let by_id = DatasetSource {
        id: Some("kuka_1".into()),
        manifest: "/x/kuka_1/dataset.toml".into(),
    };
    assert_eq!(folder_of(datasets, &by_id), Path::new("/data/real/kuka_1"));
    let by_path = DatasetSource {
        id: None,
        manifest: "/x/my cell/dataset.toml".into(),
    };
    assert_eq!(
        folder_of(datasets, &by_path),
        Path::new("/data/real/my_cell")
    );
}

#[test]
fn a_folder_is_read_only_where_the_studio_may() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("mine");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("dataset.toml"), "").unwrap();
    let path = data.to_string_lossy().into_owned();
    let refuse = |p: &Path| Err::<PathBuf, _>(format!("{}: outside", p.display()));
    assert!(
        source_of(&path, None, refuse)
            .unwrap_err()
            .contains("outside")
    );
    let allow = |p: &Path| Ok::<_, String>(p.to_owned());
    let source = source_of(&path, None, allow).unwrap();
    assert_eq!(source.id, None);
    assert_eq!(source.manifest(), data.join("dataset.toml"));
    // An id needs the data root's local/datasets.toml.
    assert!(
        source_of("kuka_1", None, allow)
            .unwrap_err()
            .contains("no data root")
    );
    std::fs::create_dir_all(dir.path().join("local")).unwrap();
    std::fs::write(
        dir.path().join(real::LOCAL_DATASETS),
        "mine = \"../mine/dataset.toml\"\n",
    )
    .unwrap();
    let by_id = source_of("mine", Some(dir.path()), refuse).unwrap();
    assert_eq!(by_id.id.as_deref(), Some("mine"));
}

#[test]
fn kept_runs_are_the_folders_with_a_real_run() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join(REAL);
    for (name, files) in [
        ("b", &["real/config.json", "twin/twin_report.json"][..]),
        ("a", &["real/config.json", "split_half.json"][..]),
        ("empty", &[][..]),
    ] {
        std::fs::create_dir_all(real.join(name)).unwrap();
        for f in files {
            let path = real.join(name).join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "{}").unwrap();
        }
    }
    let kept = kept(dir.path());
    let summary: Vec<(&str, bool, bool)> = kept
        .iter()
        .map(|k| (k.name.as_str(), k.twin, k.split_half))
        .collect();
    assert_eq!(summary, [("a", false, true), ("b", true, false)]);
    assert!(super::kept(&dir.path().join("none")).is_empty());
}

#[test]
fn a_cancelled_run_is_not_a_failure() {
    let cancelled: RealOutcome<()> =
        Err(anyhow::Error::from(etendue_cli::progress::Cancelled).context("twinning")).into();
    assert!(matches!(cancelled, RealOutcome::Cancelled));
    let failed: RealOutcome<()> = Err(anyhow::anyhow!("no")).into();
    assert!(matches!(failed, RealOutcome::Failed { message } if message == "no"));
    let json = serde_json::to_value(RealOutcome::Ok {
        value: KeptReal {
            name: "a".into(),
            folder: "/a".into(),
            real: true,
            twin: false,
            split_half: false,
            replays: vec![],
        },
    })
    .unwrap();
    assert_eq!(json["kind"], "ok");
    assert_eq!(json["name"], "a");
}

/// `etendue` (the CLI) with `args`, from the checkout, in release.
fn etendue(args: &[&str]) {
    let status = Command::new(env!("CARGO"))
        .current_dir(repo())
        .args(["run", "--release", "-q", "-p", "etendue-cli", "--"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "etendue {args:?}");
}

/// Gate G20e: on `kuka_1` and `DS8` (local data, `local/datasets.toml`), the real run and the twin
/// report the studio's commands keep are the CLI's, byte for byte: `etendue real calibrate` and
/// `etendue real twin --trials 20 --seed 0` against [`calibrate_real`] and [`twin_real`], which the
/// Real workspace's `real_calibrate` and `real_twin` run. The report the command returns is the
/// one it writes. A calibration read from calibration-rs's export ([`calibrate_real`] with an
/// export: the CLI's own `result.json`, and with `VCAL=<vcal>` set, `vcal run`'s
/// `calibration.json`) is the calibration etendue ran, byte for byte.
///
/// With `ETENDUE_WRITE_FIXTURES=1` it writes the studio e2e's fixtures (`e2e/fixtures/`): each
/// dataset's twin report as the CLI wrote it, and `kuka_1`'s split-half check as the studio's
/// `real_split_half` returns it.
///
/// `cargo test --manifest-path web/apps/studio/src-tauri/Cargo.toml g20e -- --ignored --nocapture`
#[test]
#[ignore = "local data: kuka_1 and DS8 through local/datasets.toml"]
fn g20e_the_studio_twin_report_is_the_clis() {
    let root = repo();
    for id in ["kuka_1", "DS8"] {
        let dir = root.join("target/g20e").join(id);
        let _ = std::fs::remove_dir_all(&dir);
        let cli = dir.join("cli");
        let (cli_real, cli_twin) = (cli.join("real"), cli.join("twin"));
        etendue(&["real", "calibrate", id, "-o", cli_real.to_str().unwrap()]);
        etendue(&[
            "real",
            "twin",
            cli_real.to_str().unwrap(),
            "--trials",
            "20",
            "--seed",
            "0",
            "-o",
            cli_twin.to_str().unwrap(),
        ]);

        let source = real::resolve(id, &root).unwrap();
        let studio = folder_of(&dir.join("studio"), &source);
        let calibrated = calibrate_real(&source, None, &studio.join(REAL_RUN), &quiet()).unwrap();
        let report = twin_real(&calibrated.run, 20, 0, &quiet()).unwrap();

        let read =
            |p: PathBuf| std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let studio_report = studio.join(TWIN_RUN).join(real::TWIN_REPORT);
        assert!(
            read(cli_real.join("report.json")) == read(studio.join(REAL_RUN).join("report.json")),
            "{id}: the real runs differ"
        );
        let cli_report = read(cli_twin.join(real::TWIN_REPORT));
        assert!(
            cli_report == read(studio_report),
            "{id}: the twin reports differ"
        );
        let returned = serde_json::to_string_pretty(&report).unwrap() + "\n";
        assert!(
            cli_report == returned.as_bytes(),
            "{id}: the report returned differs from the CLI's"
        );
        // calibration-rs's export of the calibration, read instead of calibrating.
        let imported = studio.join("imported");
        let export = cli_real.join("result.json");
        let read_back = calibrate_real(&source, Some(&export), &imported, &quiet()).unwrap();
        assert!(read_back.imported);
        assert!(
            read(cli_real.join("report.json")) == read(imported.join("report.json")),
            "{id}: the export read back differs from the calibration"
        );
        if let Some(vcal) = std::env::var_os("VCAL") {
            let out = dir.join("vcal");
            let status = Command::new(vcal)
                .arg("run")
                .arg(source.manifest())
                .arg("-o")
                .arg(&out)
                .status()
                .unwrap();
            assert!(status.success(), "vcal run {id}");
            let from_vcal = studio.join("from_vcal");
            calibrate_real(
                &source,
                Some(&out.join("calibration.json")),
                &from_vcal,
                &quiet(),
            )
            .unwrap();
            assert!(
                read(cli_real.join("report.json")) == read(from_vcal.join("report.json")),
                "{id}: vcal's calibration differs from etendue's"
            );
            println!("{id}: vcal run's calibration.json reads as etendue's calibration");
        }
        println!(
            "{id}: real run and twin report identical ({} bytes; {} views, {} parameters, {} \
             cameras); the export reads back as the calibration",
            cli_report.len(),
            report.views.len(),
            report.estimate.len(),
            report.versus.cameras.len()
        );
        if std::env::var_os("ETENDUE_WRITE_FIXTURES").is_some() {
            let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../e2e/fixtures");
            std::fs::write(fixtures.join(format!("real_twin_{id}.json")), &cli_report).unwrap();
            if id == "kuka_1" {
                let view = split_half_real(&calibrated.run, 8, 0, &quiet()).unwrap();
                std::fs::write(
                    fixtures.join("real_split_half_kuka_1.json"),
                    serde_json::to_string_pretty(&view).unwrap() + "\n",
                )
                .unwrap();
            }
        }
    }
}
