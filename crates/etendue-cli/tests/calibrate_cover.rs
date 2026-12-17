//! `etendue calibrate` on a covered target: the dataset's cover is stated to every workflow
//! (`--cover-model`, automatic by default), and a laser line is read on the cover's top face,
//! where the ground truth of an anti-glare cover puts it. Exact observations then recover the truth; without
//! the cover in the calibration they do not.

use std::path::{Path, PathBuf};

use etendue_cli::calibrate::{CoverModel, Options, Report, Workflow, calibrate};
use etendue_cli::{bake_file, gt, load};
use etendue_kinematics::BakeOptions;
use etendue_scene::{CoverFinish, CoverSpec, FrameRef, SceneSpec, SurfaceSpec};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, observe};
use vision_calibration_core::TargetCover;

const THICKNESS_M: f64 = 0.002;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Example `name`'s scene with a 2 mm anti-glare cover of index 1.5 over its target.
fn covered(name: &str) -> SceneSpec {
    let text = std::fs::read_to_string(root().join(format!("examples/{name}/scene.json"))).unwrap();
    let mut scene: SceneSpec = serde_json::from_str(&text).unwrap();
    // The scene's robot manifest paths are relative to its folder.
    for r in &mut scene.robots {
        r.manifest = root()
            .join(format!("examples/{name}"))
            .join(&r.manifest)
            .to_string_lossy()
            .into_owned();
    }
    scene.targets[0].surface = Some(SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.05,
        specular: None,
        cover: Some(CoverSpec {
            thickness_m: THICKNESS_M,
            refractive_index: 1.5,
            finish: CoverFinish::AntiGlare { lobe_fwhm_rad: 0.2 },
            laser_scatter: None,
        }),
    });
    scene
}

/// The ground truth of `scene` (written under `name`) with example `example`'s scenario.
fn truth(scene: &SceneSpec, example: &str, name: &str) -> GroundTruth {
    let dir = root().join("target/calibrate_cover_test").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.json");
    std::fs::write(&path, serde_json::to_string_pretty(scene).unwrap()).unwrap();
    let loaded = load(&path).unwrap();
    let scenario = root().join(format!("examples/{example}/scenario.json"));
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    gt::write(&loaded, &baked, &dir.join("gt")).unwrap();
    serde_json::from_str(&std::fs::read_to_string(dir.join("gt/gt.json")).unwrap()).unwrap()
}

fn run(gt: &GroundTruth, cover_model: Option<CoverModel>) -> anyhow::Result<Report> {
    let options = Options {
        cover_model,
        ..Options::default()
    };
    calibrate(gt, &observe(gt, &ObservationNoise::default()), &options)
}

/// A rig and its laser over a covered target: the joint laser workflow, the cover stated and
/// the line on its top face, recovers the rig, the hand-eye and the plane. Calibrated as a bare
/// target, the same observations miss the truth.
#[test]
fn a_rig_and_its_laser_recover_their_truth_over_a_cover() {
    let gt = truth(&covered("laser_ur5e"), "laser_ur5e", "rig_laser");
    assert_eq!(gt.target.cover.map(|c| c.thickness_m()), Some(THICKNESS_M));
    for model in [None, Some(CoverModel::Stated)] {
        let report = run(&gt, model).unwrap();
        print!("{}", report.table());
        assert_eq!(report.workflow, Workflow::RigHandeyeLaserline);
        assert!(report.gated && report.pass, "{model:?}");
    }
    let bare = run(&gt, Some(CoverModel::None)).unwrap();
    assert!(bare.gated && !bare.pass, "a cover left out must show");
}

fn row(report: &Report, label: &str) -> f64 {
    report
        .rows
        .iter()
        .find(|r| r.label == label)
        .unwrap_or_else(|| panic!("no row `{label}`"))
        .value
}

/// A triangulation head (one camera, its laser) over a covered target: the laserline device
/// takes the stated cover and recovers the camera and the plane, and the single-camera hand-eye
/// stage on the same views takes it too (calibration-rs 1.5.0), so the hand-eye closes as well.
/// Calibrated as a bare target, the plane is off.
#[test]
fn a_head_recovers_its_plane_and_hand_eye_over_a_cover() {
    let mut scene = covered("laser_ur5e");
    scene.cameras.retain(|c| c.id == "cam_left");
    let cam = scene.cameras[0].clone();
    let laser = &mut scene.lasers[0];
    laser.parent_se3_self = cam.parent_se3_self.inverse() * laser.parent_se3_self;
    laser.parent = FrameRef::from(cam.id.as_str());
    laser.camera = Some(cam.id.clone());
    let gt = truth(&scene, "laser_ur5e", "head");
    for model in [None, Some(CoverModel::Estimate)] {
        // `estimate`: one camera holds the stated thickness.
        let report = run(&gt, model).unwrap();
        print!("{}", report.table());
        assert_eq!(report.workflow, Workflow::LaserlineDevice);
        assert!(row(&report, "mean reprojection px") < 1e-5);
        assert!(row(&report, "cam_left laser normal deg") < 1e-4);
        assert!(row(&report, "cam_left laser distance mm") < 1e-4);
        assert!(row(&report, "hand-eye translation mm") < 1e-3);
        assert!(report.gated && report.pass, "{model:?}");
    }

    let bare = run(&gt, Some(CoverModel::None)).unwrap();
    assert!(row(&bare, "cam_left laser distance mm") > 0.05);
}

/// One camera on the robot over a covered target: the single-camera hand-eye workflow takes the
/// stated cover (calibration-rs 1.5.0) and recovers the truth; without it, it does not.
#[test]
fn a_single_camera_recovers_its_hand_eye_over_a_cover() {
    let mut scene = covered("eye_in_hand_ur5e");
    scene.cameras.truncate(1);
    let gt = truth(&scene, "eye_in_hand_ur5e", "single");
    let report = run(&gt, None).unwrap();
    print!("{}", report.table());
    assert_eq!(report.workflow, Workflow::SingleCamHandeye);
    assert!(report.gated && report.pass);
    let bare = run(&gt, Some(CoverModel::None)).unwrap();
    assert!(bare.gated && !bare.pass, "a cover left out must show");
}

/// A rig without a laser: the cover is stated to the rig hand-eye workflow, or its thickness
/// estimated from the stated one; a model that needs a cover is refused on a bare dataset.
#[test]
fn a_rig_recovers_its_truth_through_a_cover() {
    let gt = truth(&covered("closed_loop_ur5e"), "closed_loop_ur5e", "rig");
    for model in [None, Some(CoverModel::Estimate)] {
        let report = run(&gt, model).unwrap();
        print!("{}", report.table());
        assert_eq!(report.workflow, Workflow::RigHandeye);
        assert!(report.gated && report.pass, "{model:?}");
    }
    // Told half the thickness, the stated cover leaves a residual the estimated one removes.
    let mut thin = gt.clone();
    thin.target.cover = Some(TargetCover::new(THICKNESS_M / 2.0, 1.5).unwrap());
    let residual = |model| {
        let options = Options {
            cover_model: Some(model),
            ..Options::default()
        };
        let report =
            calibrate(&thin, &observe(&gt, &ObservationNoise::default()), &options).unwrap();
        row(&report, "mean reprojection px")
    };
    let (stated, estimated) = (residual(CoverModel::Stated), residual(CoverModel::Estimate));
    println!("half the thickness: stated {stated:e} px, estimated {estimated:e} px");
    assert!(estimated < 1e-5 && stated > 100.0 * estimated);

    let mut bare = gt.clone();
    bare.target.cover = None;
    let err = run(&bare, Some(CoverModel::Stated)).unwrap_err();
    assert!(format!("{err:#}").contains("needs a cover"), "{err:#}");
}
