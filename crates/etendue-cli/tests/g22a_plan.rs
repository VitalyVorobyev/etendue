//! Gate G22a(3) (P22a): the planner with self-occlusion.
//!
//! G18.1 and G18.2 (`tests/g18_plan.rs`) run with occlusion on as they stand; their feasible
//! candidates are not blocked at all (the generator, occlusion on, asks every camera to see the
//! whole board). Here the planner meets blocked candidates: `rig3_laser_ur5e`'s generator run
//! **without** occlusion keeps 70 candidates, three of which the arm blocks for one camera
//! (with occlusion it keeps 67). From those 70, plan 16 poses (the smallest budget, of 8, 12
//! and 16, at which the planner without occlusion picks a blocked pose):
//! - **with occlusion** in the planner, the planned views' ground truth (occlusion on) hides at
//!   most [`MAX_BLOCKED`] of any view's in-image points, and the measured system error over noisy
//!   calibrations is within G18's band (0.85–1.15) of the prediction;
//! - **without** (the planner before P22a), the same is reported for contrast.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g22a_plan -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G18_TRIALS` sets the trials (default 100), `ETENDUE_G22A_BUDGET` the budget.

use std::path::{Path, PathBuf};

use etendue_cli::calibrate::{Options, calibrate, cell};
use etendue_cli::{bake_file, gt, load, occluders};
use etendue_kinematics::BakeOptions;
use etendue_scene::{GeneratorSpec, ProcedurePart, ScenarioSpec};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::gt::Occlusion;
use etendue_synth::observe::{ObservationNoise, observe};
use etendue_synth::occlusion::Occluders;
use etendue_synth::plan::{PlanSpec, plan, subset, system_error};
use etendue_synth::poses::{CandidateStatus, generate};

/// Most of a planned view's in-image points the robot may hide.
const MAX_BLOCKED: f64 = 0.10;
const EXAMPLE: &str = "rig3_laser_ur5e";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn trials() -> u64 {
    std::env::var("ETENDUE_G18_TRIALS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(100)
}

fn budget() -> usize {
    std::env::var("ETENDUE_G22A_BUDGET")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(16)
}

/// The largest share of a view's in-image points that is blocked, and the views with any.
fn blocked_share(gt: &GroundTruth) -> (f64, usize) {
    let mut worst = 0.0f64;
    let mut views = 0;
    for view in gt.captures.iter().flat_map(|c| &c.views) {
        let blocked = view
            .points
            .iter()
            .filter(|p| p.occluded == Some(Occlusion::Blocked))
            .count();
        let seen = view.points.iter().filter(|p| p.visible()).count();
        views += usize::from(blocked > 0);
        if blocked + seen > 0 {
            worst = worst.max(blocked as f64 / (blocked + seen) as f64);
        }
    }
    (worst, views)
}

#[test]
#[ignore = "a gate: hundreds of calibrations (run with --release --ignored)"]
fn g22a_3_the_planner_avoids_views_the_arm_blocks() {
    let dir = root().join("examples").join(EXAMPLE);
    let loaded = load(&dir.join("scene.json")).unwrap();
    let meshes = occluders::read(&loaded).unwrap();
    assert!(meshes.missing.is_empty(), "build the robot assets first");
    let scenario: ScenarioSpec =
        serde_json::from_str(&std::fs::read_to_string(dir.join("scenario.json")).unwrap()).unwrap();
    let Some(GeneratorSpec::Sphere(sphere)) = scenario.generator else {
        panic!("{EXAMPLE}'s scenario keeps its generator");
    };
    let generated = generate(
        &loaded.scene,
        &loaded.models,
        &sphere,
        0.01,
        &Occluders::none(),
    )
    .unwrap();
    let feasible = |g: &etendue_synth::poses::Generated| {
        g.candidates
            .iter()
            .filter(|c| c.status == CandidateStatus::Ok)
            .count()
    };
    let with = generate(
        &loaded.scene,
        &loaded.models,
        &sphere,
        0.01,
        &meshes.occluders,
    )
    .unwrap();
    println!(
        "{EXAMPLE}: {} feasible candidates without occlusion, {} with",
        feasible(&generated),
        feasible(&with)
    );
    let procedure: ProcedurePart = serde_json::from_value(serde_json::json!({
        "stages": [{ "id": "rig_handeye", "problem": "rig_handeye",
                     "free": { "refine_rig": true, "refine_robot_poses": false } }]
    }))
    .unwrap();
    let options = Options {
        procedure: Some(("planner_model".into(), procedure)),
        ..Options::default()
    };
    let mut on = None;
    for (name, planner_meshes) in [
        ("occlusion", &meshes.occluders),
        ("none", &Occluders::none()),
    ] {
        let planned = plan(
            &loaded.scene,
            &loaded.models,
            &generated,
            &sphere,
            &PlanSpec {
                budget: budget(),
                noise_px: 0.5,
            },
            planner_meshes,
        )
        .unwrap();
        let predicted = *planned.sigma_mm.last().unwrap();
        // The planned poses' ground truth, occlusion on: what a render shows.
        let out = root().join("target/g22a_plan").join(name);
        std::fs::create_dir_all(&out).unwrap();
        let path = out.join("scenario.json");
        let chosen = subset(&generated, &planned.chosen, name.into());
        std::fs::write(&path, serde_json::to_string_pretty(&chosen).unwrap()).unwrap();
        let baked = bake_file(&loaded, &path, BakeOptions::default()).unwrap();
        gt::write(&loaded, &baked, &out.join("gt")).unwrap();
        let gt: GroundTruth =
            serde_json::from_str(&std::fs::read_to_string(out.join("gt/gt.json")).unwrap())
                .unwrap();
        let (worst, views) = blocked_share(&gt);
        let mut sq = 0.0;
        let trials = trials();
        for k in 0..trials {
            let noise = ObservationNoise {
                pixel_sigma_px: 0.5,
                seed: 1000 + k,
                ..ObservationNoise::default()
            };
            let report = calibrate(&gt, &observe(&gt, &noise), &options).unwrap();
            // The system error over what the cell really sees: occlusion on.
            let e = system_error(
                &loaded.scene,
                &loaded.models,
                &generated,
                &sphere,
                &cell(&gt, &report).unwrap(),
                &meshes.occluders,
            )
            .unwrap();
            sq += e * e;
        }
        let measured = (sq / trials as f64).sqrt();
        let ratio = measured / predicted;
        println!(
            "planner, {name}: chosen {:?}; {views} view(s) with blocked points, worst {:.1} %; \
             predicted {predicted:.4} mm, measured {measured:.4} mm over {trials} trials, \
             ratio {ratio:.3}",
            planned.chosen,
            100.0 * worst
        );
        if name == "occlusion" {
            on = Some((ratio, worst));
        }
    }
    let (ratio, worst) = on.unwrap();
    assert!(worst <= MAX_BLOCKED, "{worst}");
    assert!((0.85..=1.15).contains(&ratio), "{ratio}");
}
