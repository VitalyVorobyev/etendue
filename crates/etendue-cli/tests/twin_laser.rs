//! P20d2: the twin of a laser calibration, and gate T1-laser, without real data
//! (`docs/measurements/p20d2_twin_laser.md`).
//!
//! A synthetic laser calibration stands in for a real run: a calibration of an in-tree scene's
//! noisy observations, its export (calibration-rs's own) and the views it took. It is twinned as
//! a real run is ([`real::twin_of`]): its result as the truth, its views' points and laser
//! pixels, the noise its residuals imply. Three stand-ins, the laser topologies a real run has:
//! - `laser_ur5e`: two cameras imaging one laser, the joint rig hand-eye laserline;
//! - `rig3_laser`: three cameras, a laser each, the joint rig hand-eye laserline;
//! - `rig3_frozen`: the same rig's planes on a frozen rig calibration (`rig_laserline_device`,
//!   the private rigs' laser stage), its truth as the frozen calibration.
//!
//! **T1-laser (a), exact** (CI): the twin's exact observations recover its planes within 1e-6°
//! and 5e-6 mm (four orders inside G5.3), and the rest of its truth within G5.1. The joint solve
//! stops short of that bar (its convergence tolerance, [`exact`]): there CI holds the planes to
//! G5.3, and the twin's stripes to their planes within 1e-12 m.
//! **T1-laser (b), noisy** (local, `--ignored`): over `ETENDUE_T1_TRIALS` trials (default 200,
//! seeds 100, 101, …) at the noise the twin infers, each plane's std over the trials is within
//! 15 % of calibration-rs's predicted σ (T1's band): its distance `d`, and the two components of
//! its normal across it (the two of the true normal's smallest magnitude; the third moves only to
//! second order). Run with
//! `cargo test --release -p etendue-cli --test twin_laser -- --ignored --nocapture`.

use std::path::{Path, PathBuf};

use etendue_cli::calibrate::{
    Options, ParamStats, Report, RunOptions, Workflow, calibrate, run_trials,
};
use etendue_cli::progress::Control;
use etendue_cli::{bake_file, gt, load, real};
use etendue_kinematics::BakeOptions;
use etendue_scene::SceneSpec;
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, observe};
use vision_calibration_dataset::ProblemKind;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// T1-laser (a): four orders of magnitude inside G5.3.
const NORMAL_DEG: f64 = 1e-6;
const DISTANCE_MM: f64 = 5e-6;
/// T1-laser (b): T1's band.
const SCATTER: f64 = 0.15;

/// The stand-in's noise: the detector's, the extractor's.
const NOISE: ObservationNoise = ObservationNoise {
    pixel_sigma_px: 0.2,
    outlier_fraction: 0.0,
    outlier_sigma_px: 0.0,
    dropout_fraction: 0.0,
    laser_sigma_px: 0.5,
    robot_rot_sigma_rad: 0.0,
    robot_trans_sigma_m: 0.0,
    seed: 7,
};

/// An example's ground truth, made in `target/twin_laser/<dir>`.
fn truth(example: &str, dir: &str) -> GroundTruth {
    let text =
        std::fs::read_to_string(root().join(format!("examples/{example}/scene.json"))).unwrap();
    let mut scene: SceneSpec = serde_json::from_str(&text).unwrap();
    for r in &mut scene.robots {
        r.manifest = root()
            .join(format!("examples/{example}"))
            .join(&r.manifest)
            .to_string_lossy()
            .into_owned();
    }
    let dir = root().join("target/twin_laser").join(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.json");
    std::fs::write(&path, serde_json::to_string_pretty(&scene).unwrap()).unwrap();
    let loaded = load(&path).unwrap();
    let scenario = root().join(format!("examples/{example}/scenario.json"));
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    gt::write(&loaded, &baked, &dir.join("gt")).unwrap();
    serde_json::from_str(&std::fs::read_to_string(dir.join("gt/gt.json")).unwrap()).unwrap()
}

/// A stand-in for a real laser run and its twin: `example`'s truth calibrated from noisy
/// observations (as `topology`: the truth's own workflow, or its planes on the frozen truth),
/// then twinned from its export and the views it took.
fn stand_in(example: &str, name: &str, topology: Option<ProblemKind>) -> (Report, real::Twin) {
    let mut gt = truth(example, name);
    if let Some(t) = topology {
        gt.topology = t;
    }
    let obs = observe(&gt, &NOISE);
    let report = calibrate(&gt, &obs, &Options::default()).unwrap();
    let ids: Vec<String> = gt.cameras.iter().map(|c| c.id.clone()).collect();
    let sizes: Vec<[u32; 2]> = gt.cameras.iter().map(|c| c.resolution).collect();
    let source = real::DatasetSource {
        id: Some(name.into()),
        manifest: format!("target/twin_laser/{name}/gt/dataset.toml"),
    };
    let twin = real::twin_of(
        source,
        report.clone(),
        gt.topology,
        &ids,
        &sizes,
        &report.export,
        real::taken_views(&obs),
    )
    .unwrap();
    (report, twin)
}

/// The rows of a plane in a report: (normal deg, distance mm) per camera with one.
fn plane_rows(r: &Report) -> Vec<(String, f64)> {
    r.rows
        .iter()
        .filter(|row| row.label.contains(" laser "))
        .map(|row| (row.label.clone(), row.value))
        .collect()
}

/// T1-laser (a) on one stand-in: the twin's exact observations recover its truth. Its planes are
/// held to T1-laser (a)'s bar where `machine_precision`; the joint solve stops at its convergence
/// tolerance (a mean reprojection of about 1e-6 px, as T1's real twins), which its planes inherit
/// from its cameras, so there they are held to G5.3 and their values are recorded
/// (`docs/measurements/p20d2_twin_laser.md`).
fn exact(
    example: &str,
    name: &str,
    topology: Option<ProblemKind>,
    workflow: Workflow,
    machine_precision: bool,
) {
    let (report, twin) = stand_in(example, name, topology);
    assert_eq!(report.workflow, workflow);
    let planes = twin.gt.lasers.len();
    assert_eq!(planes, twin.gt.cameras.len(), "a laser per camera");
    // The twin's stripes are exact: on its planes, where the target is.
    let mut off_plane: f64 = 0.0;
    for c in &twin.gt.captures {
        for (v, camera) in c.views.iter().zip(&twin.gt.cameras) {
            let plane = twin
                .gt
                .lasers
                .iter()
                .find(|l| l.camera.as_ref() == Some(&camera.id));
            let plane = plane
                .unwrap()
                .camera_planes
                .iter()
                .find(|p| p.frame == camera.id)
                .unwrap();
            let camera_se3_target = v.world_se3_camera.inverse() * c.world_se3_target;
            for s in c
                .laser_stripes
                .iter()
                .filter(|s| v.laser_points.iter().any(|l| l.laser == s.laser))
            {
                for b in &s.points {
                    let p = camera_se3_target * b.xyz();
                    let n = nalgebra::Vector3::from(plane.normal);
                    off_plane = off_plane.max((n.dot(&p.coords) + plane.distance).abs());
                }
            }
        }
    }
    assert!(
        off_plane < 1e-12,
        "a stripe point {off_plane:e} m off its plane"
    );
    // The twin sees each stripe where the stand-in's extractor did: within its noise.
    let worst = twin
        .gt
        .captures
        .iter()
        .zip(&twin.observed.captures)
        .flat_map(|(c, o)| c.views.iter().zip(&o.views))
        .flat_map(|(v, o)| {
            v.laser_points
                .iter()
                .flat_map(|s| &s.points)
                .zip(&o.laser)
                .map(|(p, px)| {
                    let q = p.pixel.unwrap();
                    (q[0] - px[0]).hypot(q[1] - px[1])
                })
        })
        .fold(0.0, f64::max);
    assert!(worst < 10.0 * NOISE.laser_sigma_px, "{worst} px");
    // Noise inferred from the residuals, near the stand-in's.
    let n = twin.noise;
    println!(
        "{name}: inferred σ {:.4} px, laser {:.4} px",
        n.pixel_sigma_px, n.laser_sigma_px
    );
    assert!(
        (n.laser_sigma_px / NOISE.laser_sigma_px - 1.0).abs() < 0.15,
        "{n:?}"
    );

    let ctl = Control::new(&|_| {}, None);
    let run = run_trials(&twin.gt, None, &RunOptions::default(), &ctl).unwrap();
    let r = &run.reports[0];
    println!("{name}: {}\n{}", r.workflow, r.table());
    assert_eq!(r.workflow, workflow);
    assert!(r.gated && r.pass, "{}", r.check_name());
    let rows = plane_rows(r);
    assert_eq!(rows.len(), 2 * planes, "{rows:?}");
    let worst = |unit: &str| {
        rows.iter()
            .filter(|(l, _)| l.ends_with(unit))
            .map(|(_, v)| *v)
            .fold(0.0, f64::max)
    };
    let (deg, mm) = (worst("deg"), worst("mm"));
    let verdict = deg <= NORMAL_DEG && mm <= DISTANCE_MM;
    println!(
        "T1-laser (a), {name}: normal {deg:.3e} deg, distance {mm:.3e} mm: {}",
        if verdict { "PASS" } else { "FAIL" }
    );
    if machine_precision {
        assert!(verdict, "T1-laser (a) fails on {name}");
    }

    // Against its twin at the inferred noise, the stand-in's stripe residuals have the twin's
    // level, and the planes are in the parameters set side by side.
    let noisy = RunOptions {
        noise: ObservationNoise {
            seed: 100,
            ..twin.noise
        },
        trials: 2,
        ..RunOptions::default()
    };
    let trials = run_trials(&twin.gt, None, &noisy, &ctl).unwrap();
    let v = real::versus(&twin.real, &twin.gt, &trials);
    for c in &v.cameras {
        let l = c.laser.as_ref().expect("laser residuals, real and twin");
        println!(
            "{}: laser rms {:.4} / {:.4} px",
            c.camera, l.real.rms_px, l.twin.rms_px
        );
        assert!((l.rms_ratio - 1.0).abs() < 0.1, "{l:?}");
        assert_eq!(l.real.views, l.twin.views);
    }
    assert!(v.params.iter().any(|p| p.label.ends_with(" laser d")));
}

#[test]
fn t1_laser_exact_two_cameras_one_laser() {
    exact(
        "laser_ur5e",
        "laser_ur5e",
        None,
        Workflow::RigHandeyeLaserline,
        false,
    );
}

#[test]
fn t1_laser_exact_a_laser_per_camera() {
    exact(
        "rig3_laser_ur5e",
        "rig3_laser",
        None,
        Workflow::RigHandeyeLaserline,
        false,
    );
}

#[test]
fn t1_laser_exact_planes_on_a_frozen_rig() {
    exact(
        "rig3_laser_ur5e",
        "rig3_frozen",
        Some(ProblemKind::RigLaserlineDevice),
        Workflow::RigLaserlineDevice,
        true,
    );
}

/// T1-laser (b)'s parameters of `stats`: per plane, `d` and the two normal components of the
/// true normal's smallest magnitude.
fn gated(stats: &[ParamStats]) -> Vec<&ParamStats> {
    let mut out = Vec::new();
    for d in stats.iter().filter(|p| p.label.ends_with(" laser d")) {
        let camera = d.label.trim_end_matches(" laser d");
        let mut normal: Vec<&ParamStats> = ["nx", "ny", "nz"]
            .iter()
            .filter_map(|n| {
                let label = format!("{camera} laser {n}");
                stats.iter().find(|p| p.label == label)
            })
            .collect();
        normal.sort_by(|a, b| a.truth.abs().total_cmp(&b.truth.abs()));
        out.extend(normal.into_iter().take(2));
        out.push(d);
    }
    out
}

/// T1-laser (b) on one stand-in; its failures, as messages.
fn scatter(example: &str, name: &str, topology: Option<ProblemKind>, trials: u32) -> Vec<String> {
    let (_, twin) = stand_in(example, name, topology);
    let ctl = Control::new(&|_| {}, None);
    let options = RunOptions {
        noise: ObservationNoise {
            seed: 100,
            ..twin.noise
        },
        trials,
        ..RunOptions::default()
    };
    let run = run_trials(&twin.gt, None, &options, &ctl).unwrap();
    let n = twin.noise;
    println!(
        "## {name} ({})\n\nInferred noise: {:.4} px, laser {:.4} px; {} views, {} points, {} laser \
         pixels, {trials} trials.\n",
        run.reports[0].workflow,
        n.pixel_sigma_px,
        n.laser_sigma_px,
        twin.gt.captures.len(),
        run.reports[0].points,
        run.reports[0].laser_pixels,
    );
    let stats = run.param_stats.as_ref().unwrap();
    let gate = gated(stats);
    println!(
        "| Parameter | Unit | std | predicted σ | std / σ | gated |\n|---|---|---|---|---|---|"
    );
    let mut failures = Vec::new();
    for p in stats.iter().filter(|p| p.std > 0.0) {
        let Some(sigma) = p.predicted_sigma else {
            continue;
        };
        let ratio = p.std / sigma;
        let g = gate.iter().any(|q| q.label == p.label);
        println!(
            "| {} | {} | {:.3e} | {sigma:.3e} | {ratio:.2} | {} |",
            p.label,
            p.unit,
            p.std,
            if g { "yes" } else { "" }
        );
        if g && (ratio - 1.0).abs() > SCATTER {
            failures.push(format!("{name}: {} std/σ = {ratio:.3}", p.label));
        }
    }
    if gate.len() != 3 * twin.gt.lasers.len() || gate.iter().any(|p| p.predicted_sigma.is_none()) {
        failures.push(format!("{name}: a plane without a predicted σ"));
    }
    let v = real::versus(&twin.real, &twin.gt, &run);
    println!("\n| Camera | laser RMS real (px) | twin (px) | ratio |\n|---|---|---|---|");
    for c in &v.cameras {
        if let Some(l) = &c.laser {
            println!(
                "| {} | {:.4} | {:.4} | {:.3} |",
                c.camera, l.real.rms_px, l.twin.rms_px, l.rms_ratio
            );
        }
    }
    println!("\n| Parameter | real σ / twin std | distance (σ) |\n|---|---|---|");
    for p in v.params.iter().filter(|p| p.label.contains(" laser ")) {
        println!(
            "| {} | {} | {:+.2} |",
            p.label,
            p.real_sigma
                .map_or("—".into(), |s| format!("{:.2}", s / p.twin_std)),
            p.distance_sigma
        );
    }
    println!();
    failures
}

#[test]
#[ignore = "local: 200 trials per stand-in, run in release"]
fn t1_laser_scatter_is_the_predicted_sigma() {
    let trials = std::env::var("ETENDUE_T1_TRIALS")
        .ok()
        .map_or(200, |t| t.parse().unwrap());
    let mut failures = scatter("laser_ur5e", "laser_ur5e_scatter", None, trials);
    failures.extend(scatter(
        "rig3_laser_ur5e",
        "rig3_laser_scatter",
        None,
        trials,
    ));
    failures.extend(scatter(
        "rig3_laser_ur5e",
        "rig3_frozen_scatter",
        Some(ProblemKind::RigLaserlineDevice),
        trials,
    ));
    assert!(failures.is_empty(), "T1-laser (b) fails: {failures:#?}");
}
