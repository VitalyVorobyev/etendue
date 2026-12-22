//! Gate G22a(2) (P22a): the ground truth's occlusion labels against Blender's renders.
//!
//! For each example, `etendue gt` (occlusion on) and `etendue render`; then every target point
//! that passes the geometric tests (in front, in the image, facing) is looked up in the render's
//! object-index pass at its canonical pixel: the target's index means the render sees it. The
//! ground truth says `blocked` or visible. Both draw the same triangles (the robot's visual GLBs),
//! so they can differ only where a pixel samples an edge.
//!
//! Thresholds, set before measuring:
//! - every disagreement lies within [`EDGE_PX`] canonical pixels of a silhouette (a pixel within
//!   that distance shows the other label): a point's pixel is sampled at its centre, ±0.5 px from
//!   the point, and Cycles' pixel filter (1.5 px wide) spreads a pixel's samples further;
//! - at least [`AGREEMENT`] of the tested sightings agree.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g22a_render -- --ignored --nocapture
//! ```
//!
//! `ETENDUE_G22A_REUSE=1` reads the EXRs of an earlier run instead of rendering again.

use std::path::{Path, PathBuf};

use etendue_cli::progress::Control;
use etendue_cli::render::{
    Blender, DEFAULT_AMBIENT, DEFAULT_EXPOSURE, DEFAULT_LASER_AMBIENT, PIXEL_CENTRE, RenderOptions,
};
use etendue_cli::{bake_file, gt, load, render};
use etendue_kinematics::BakeOptions;
use etendue_synth::dataset::GroundTruth;
use etendue_synth::gt::Occlusion;
use etendue_synth::images::read_exr_index;
use etendue_synth::job::TARGET_PASS_INDEX;
use etendue_synth::{CanonicalCamera, CanonicalSpec};

const EDGE_PX: i64 = 2;
const AGREEMENT: f64 = 0.99;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Default, Debug)]
struct Tally {
    tested: usize,
    blocked_gt: usize,
    hidden_render: usize,
    disagree: usize,
    disagree_off_edge: usize,
}

fn measure(example: &str, tally: &mut Tally) {
    let dir = root().join("examples").join(example);
    let out = root().join("target/g22a").join(example);
    let loaded = load(&dir.join("scene.json")).unwrap();
    let baked = bake_file(&loaded, &dir.join("scenario.json"), BakeOptions::default()).unwrap();
    let summary = gt::write(&loaded, &baked, &out).unwrap();
    assert!(
        summary.missing_meshes.is_empty(),
        "build the robot assets first"
    );
    let reuse = std::env::var("ETENDUE_G22A_REUSE").is_ok() && out.join("exr").is_dir();
    if !reuse {
        let blender = Blender::find(None, &[&root()]).unwrap();
        let options = RenderOptions {
            output: out.clone(),
            samples: 4,
            seed: 0,
            cpu: false,
            supersample: 1.0,
            exposure: DEFAULT_EXPOSURE,
            ambient: Some(DEFAULT_AMBIENT),
            cameras: Vec::new(),
            sensor: None,
            photometric: None,
            laser_ambient: DEFAULT_LASER_AMBIENT,
            enclosure_light: etendue_cli::render::EnclosureLight::FinalGather,
            reuse: None,
        };
        let quiet = |_: etendue_cli::progress::Progress| {};
        render::run(
            &loaded,
            &baked,
            &blender,
            &options,
            &Control::new(&quiet, None),
        )
        .unwrap();
    }
    let gt: GroundTruth =
        serde_json::from_str(&std::fs::read_to_string(out.join("gt.json")).unwrap()).unwrap();
    let spec = CanonicalSpec {
        supersample: 1.0,
        ..CanonicalSpec::default()
    };
    let target = f32::from(u16::try_from(TARGET_PASS_INDEX).unwrap());
    let before = (tally.tested, tally.disagree);
    for capture in &gt.captures {
        for view in &capture.views {
            let camera = gt.cameras.iter().find(|c| c.id == view.camera).unwrap();
            let canonical =
                CanonicalCamera::cover(&camera.params, camera.resolution, &spec, PIXEL_CENTRE)
                    .unwrap();
            let model = canonical.model().unwrap();
            let exr = out.join(format!("exr/{}/{}.exr", view.camera, capture.id));
            let (w, h, index) = read_exr_index(&exr).unwrap();
            let seen_at = |i: i64, j: i64| -> Option<bool> {
                (i >= 0 && j >= 0 && i < i64::from(w) && j < i64::from(h))
                    .then(|| index[j as usize * w as usize + i as usize] == target)
            };
            let camera_se3_target = view.world_se3_camera.inverse() * capture.world_se3_target;
            for p in &view.points {
                let blocked = match p.occluded {
                    None => false,
                    Some(Occlusion::Blocked) => true,
                    Some(_) => continue,
                };
                let xyz = camera_se3_target * gt.target.points[p.point].xyz();
                let px = model.project_point_c(&xyz.coords).unwrap();
                let offset = PIXEL_CENTRE.offset();
                let (i, j) = (
                    (px.x - offset).round() as i64,
                    (px.y - offset).round() as i64,
                );
                let Some(visible) = seen_at(i, j) else {
                    continue;
                };
                tally.tested += 1;
                tally.blocked_gt += usize::from(blocked);
                tally.hidden_render += usize::from(!visible);
                if visible == blocked {
                    tally.disagree += 1;
                    let edge = (-EDGE_PX..=EDGE_PX)
                        .flat_map(|di| (-EDGE_PX..=EDGE_PX).map(move |dj| (di, dj)))
                        .any(|(di, dj)| seen_at(i + di, j + dj) == Some(!visible));
                    if !edge {
                        tally.disagree_off_edge += 1;
                        println!(
                            "  {example} {} {}: point {} at ({:.1}, {:.1}): gt blocked {blocked}, \
                             render sees it {visible}, no edge within {EDGE_PX} px",
                            capture.id, view.camera, p.point, px.x, px.y
                        );
                    }
                }
            }
        }
    }
    println!(
        "{example}: {} sightings, {} disagree ({} blocked in the ground truth)",
        tally.tested - before.0,
        tally.disagree - before.1,
        summary.blocked
    );
}

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g22a_2_ground_truth_occlusion_agrees_with_the_render() {
    let mut tally = Tally::default();
    for example in ["eye_in_hand_ur5e", "eye_to_hand_ur5e"] {
        measure(example, &mut tally);
    }
    let agreement = 1.0 - tally.disagree as f64 / tally.tested as f64;
    println!("G22a(2): {tally:?}; agreement {agreement:.5}");
    assert!(
        tally.blocked_gt > 100,
        "the examples must exercise occlusion"
    );
    assert_eq!(tally.disagree_off_edge, 0);
    assert!(agreement >= AGREEMENT, "{agreement}");
}
