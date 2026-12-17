//! Where a laser line scatters on a covered target, and what assuming the wrong place costs a
//! laser plane (`docs/measurements/laser_under_cover.md`).
//!
//! The ground truth of a clear cover has the line on the pattern (`laser_scatter = pattern`):
//! each ray refracts in, scatters on the ink layer, and is seen through the glass. From that
//! truth's stripe pixels and its true cameras and target poses, a plane is fitted to the
//! points each assumption puts the pixels at:
//!
//! - `cover_top`: where the pixel's ray meets the cover's top face (calibration-rs's
//!   `laser_scatter = cover_top`, its only laser scatter before 1.5.0);
//! - no cover: where it meets the pattern's plane, unrefracted;
//! - `pattern`: refracted to the pattern, then back up the laser's own ray to where the light
//!   entered the cover, a point of the laser's plane.
//!
//! Then `etendue calibrate` is run on the same observations: since calibration-rs 1.5.0 it reads
//! the line on the pattern (`laser_scatter = pattern`, with the ground truth's laser apexes), and
//! the planes close on the truth.
//!
//! `ETENDUE_LASER_SCATTER_DATASET=<dataset dir> cargo test -p etendue-cli --test laser_scatter
//! -- --ignored --nocapture` prints the same study of a dataset on disk (its `gt.json`, and
//! `features.json` + `laser_features.json` when `etendue detect` wrote them).

use std::path::{Path, PathBuf};

use etendue_cli::calibrate::{CoverModel, Options, Report, calibrate, laser_scatter_note};
use etendue_cli::{bake_file, gt, load};
use etendue_core::laser::cover::{laser_entry_point, refract_to_pattern};
use etendue_kinematics::BakeOptions;
use etendue_scene::{CoverFinish, CoverSpec, FrameRef, LaserScatter, SceneSpec, SurfaceSpec};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{ObservationNoise, Observations, observe};
use nalgebra::{Matrix3, Point2, Point3, Vector3};

/// The cover of the real display the study was made on: 1.55 mm, index 1.5.
const THICKNESS_M: f64 = 0.00155;
const INDEX: f64 = 1.5;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Example `name`'s scene with the clear cover over its target, the line at `scatter`
/// (`None`: what the finish implies, the pattern).
fn covered(name: &str, scatter: Option<LaserScatter>) -> SceneSpec {
    let text = std::fs::read_to_string(root().join(format!("examples/{name}/scene.json"))).unwrap();
    let mut scene: SceneSpec = serde_json::from_str(&text).unwrap();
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
            refractive_index: INDEX,
            finish: CoverFinish::Clear,
            laser_scatter: scatter,
        }),
    });
    scene
}

/// The ground truth of `scene` (written under `name`) with example `example`'s scenario.
fn truth(scene: &SceneSpec, example: &str, name: &str) -> GroundTruth {
    let dir = root().join("target/laser_scatter_test").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.json");
    std::fs::write(&path, serde_json::to_string_pretty(scene).unwrap()).unwrap();
    let loaded = load(&path).unwrap();
    let scenario = root().join(format!("examples/{example}/scenario.json"));
    let baked = bake_file(&loaded, &scenario, BakeOptions::default()).unwrap();
    gt::write(&loaded, &baked, &dir.join("gt")).unwrap();
    serde_json::from_str(&std::fs::read_to_string(dir.join("gt/gt.json")).unwrap()).unwrap()
}

/// A plane `n·p + d = 0` in a camera's frame, its unit normal pointing away from the camera.
#[derive(Clone, Copy, Debug)]
struct Plane {
    n: Vector3<f64>,
    d: f64,
}

impl Plane {
    fn new(normal: [f64; 3], distance: f64) -> Self {
        let n = Vector3::from(normal);
        let (n, d) = (n / n.norm(), distance / n.norm());
        if d > 0.0 {
            Self { n: -n, d: -d }
        } else {
            Self { n, d }
        }
    }

    /// The least-squares plane of `points`.
    fn fit(points: &[Point3<f64>]) -> Self {
        let mean = points.iter().map(|p| p.coords).sum::<Vector3<f64>>() / points.len() as f64;
        let mut cov = Matrix3::zeros();
        for p in points {
            let v = p.coords - mean;
            cov += v * v.transpose();
        }
        let eig = cov.symmetric_eigen();
        let n = eig.eigenvectors.column(eig.eigenvalues.imin()).into_owned();
        Self::new([n.x, n.y, n.z], -n.dot(&mean))
    }

    fn distance(&self, p: &Point3<f64>) -> f64 {
        self.n.dot(&p.coords) + self.d
    }
}

/// A plane against the true one, where the line was measured.
#[derive(Clone, Copy, Debug)]
struct Against {
    /// Mean distance of the plane from the true one at the stripes, along the normal away
    /// from the camera, micrometres: positive, the plane lies beyond the light.
    offset_um: f64,
    /// Angle between the normals, degrees.
    tilt_deg: f64,
}

fn against(plane: &Plane, truth: &Plane, at: &[Point3<f64>]) -> Against {
    let offset = at
        .iter()
        .map(|p| {
            // The point's foot on the true plane, then how far beyond it `plane` passes.
            let foot = p - truth.n * truth.distance(p);
            -plane.distance(&foot)
        })
        .sum::<f64>()
        / at.len() as f64;
    Against {
        offset_um: offset * 1e6,
        tilt_deg: plane.n.dot(&truth.n).clamp(-1.0, 1.0).acos().to_degrees(),
    }
}

/// One camera's stripe pixels, as each assumption places them in its frame.
struct Placed {
    camera: String,
    truth: Plane,
    on_top: Vec<Point3<f64>>,
    bare: Vec<Point3<f64>>,
    entry: Vec<Point3<f64>>,
    /// The largest difference between `on_top − entry` and Snell's law in angles, metres.
    closed_form_m: f64,
}

/// The pixels of `obs` placed with `gt`'s true cameras, target poses, cover and apexes.
fn place(gt: &GroundTruth, obs: &Observations) -> Vec<Placed> {
    let cover = gt.target.cover.expect("a covered target");
    let (t, n) = (cover.thickness_m(), cover.refractive_index());
    gt.cameras
        .iter()
        .enumerate()
        .filter_map(|(k, camera)| {
            let laser = gt
                .lasers
                .iter()
                .find(|l| l.camera.as_deref().is_none_or(|c| c == camera.id))?;
            let model = camera.params.build().unwrap();
            let apex_cam = Point3::from(*laser.camera_apexes.get(k)?);
            let plane = &laser.camera_planes[k];
            let mut placed = Placed {
                camera: camera.id.clone(),
                truth: Plane::new(plane.normal, plane.distance),
                on_top: Vec::new(),
                bare: Vec::new(),
                entry: Vec::new(),
                closed_form_m: 0.0,
            };
            for (capture, seen) in gt.captures.iter().zip(&obs.captures) {
                let cam_se3_target =
                    capture.views[k].world_se3_camera.inverse() * capture.world_se3_target;
                let target_se3_cam = cam_se3_target.inverse();
                let eye = target_se3_cam * Point3::origin();
                let apex = target_se3_cam * apex_cam;
                for px in &seen.views[k].laser {
                    let ray = target_se3_cam
                        * model
                            .backproject_pixel(&Point2::new(px[0], px[1]))
                            .direction;
                    let at = |z: f64| eye + ray * ((z - eye.z) / ray.z);
                    let (x, y) = (at(t), at(0.0));
                    let Some(pattern) = refract_to_pattern(&cover, &x, &ray) else {
                        continue;
                    };
                    let e = laser_entry_point(&cover, &apex, &pattern);
                    // Snell's law in angles, from the pattern point up each ray:
                    // X = P + t·tan θ′_c·ĥ_c, E = P + t·tan θ′_l·ĥ_l.
                    let up = |to: &Point3<f64>, from: &Point3<f64>| {
                        let v = to - from;
                        let h = Vector3::new(v.x, v.y, 0.0);
                        let theta = h.norm().atan2(v.z);
                        let inside = (theta.sin() / n).asin();
                        if h.norm() > 0.0 {
                            h.normalize() * (t * inside.tan())
                        } else {
                            Vector3::zeros()
                        }
                    };
                    let closed = up(&eye, &x) - up(&apex, &e);
                    placed.closed_form_m = placed.closed_form_m.max(((x - e) - closed).norm());
                    placed.on_top.push(cam_se3_target * x);
                    placed.bare.push(cam_se3_target * y);
                    placed.entry.push(cam_se3_target * e);
                }
            }
            (placed.entry.len() >= 3).then_some(placed)
        })
        .collect()
}

/// Per camera: the plane of each assumption against the truth (`cover_top`, no cover,
/// `pattern`).
fn fits(placed: &[Placed]) -> Vec<(String, [Against; 3])> {
    placed
        .iter()
        .map(|p| {
            let fit = |points: &[Point3<f64>]| against(&Plane::fit(points), &p.truth, &p.entry);
            (
                p.camera.clone(),
                [fit(&p.on_top), fit(&p.bare), fit(&p.entry)],
            )
        })
        .collect()
}

fn print_fits(title: &str, fits: &[(String, [Against; 3])]) {
    println!("{title}: plane offset at the stripes µm / tilt deg");
    println!("  camera        cover_top            no cover             pattern");
    for (camera, [top, bare, pattern]) in fits {
        println!(
            "  {camera:<12} {:>+8.1} / {:.4}   {:>+8.1} / {:.4}   {:>+8.3} / {:.5}",
            top.offset_um,
            top.tilt_deg,
            bare.offset_um,
            bare.tilt_deg,
            pattern.offset_um,
            pattern.tilt_deg
        );
    }
}

/// The planes a calibration found against the truth, per camera with a laser.
fn calibrated(report: &Report, placed: &[Placed]) -> Vec<(String, Against)> {
    placed
        .iter()
        .filter_map(|p| {
            // The plane in its own camera's frame, as the device uses it.
            let i = report.cameras.iter().position(|c| *c == p.camera)?;
            let plane = (*report.estimate.laser_planes.get(i)?)?;
            Some((
                p.camera.clone(),
                against(
                    &Plane::new(plane.normal, plane.distance),
                    &p.truth,
                    &p.entry,
                ),
            ))
        })
        .collect()
}

fn run(gt: &GroundTruth, obs: &Observations, cover_model: Option<CoverModel>) -> Report {
    let options = Options {
        cover_model,
        ..Options::default()
    };
    calibrate(gt, obs, &options).unwrap()
}

fn print_calibrated(title: &str, rows: &[(String, Against)]) {
    for (camera, a) in rows {
        println!(
            "  {title:<28} {camera:<12} {:>+9.3} µm / {:.6}°",
            a.offset_um, a.tilt_deg
        );
    }
}

/// A rig of three cameras, a laser each, over the clear cover: the three assumptions with the
/// true poses, then `etendue calibrate` on the same pixels.
#[test]
fn the_wrong_scatter_surface_biases_a_rig_s_laser_planes() {
    let gt = truth(&covered("rig3_laser_ur5e", None), "rig3_laser_ur5e", "rig3");
    assert_eq!(gt.target.laser_scatter, Some(LaserScatter::Pattern));
    let obs = observe(&gt, &ObservationNoise::default());
    let placed = place(&gt, &obs);
    assert_eq!(placed.len(), 3);
    let fits = fits(&placed);
    print_fits("rig3, true poses", &fits);
    for (p, (camera, [top, bare, pattern])) in placed.iter().zip(&fits) {
        // The pixels are Snell's law both ways.
        assert!(p.closed_form_m < 1e-12, "{camera}: {}", p.closed_form_m);
        // The right model puts every pixel on the laser's plane.
        assert!(
            pattern.offset_um.abs() < 1e-3 && pattern.tilt_deg < 1e-6,
            "{camera}"
        );
        // The top-face model is short of the light, the bare one beyond it, each by more
        // than 50 µm under this 1.55 mm cover.
        let floor = 50.0;
        assert!(top.offset_um < -floor, "{camera}: {}", top.offset_um);
        assert!(bare.offset_um > floor, "{camera}: {}", bare.offset_um);
    }

    // The apex the workflow is given is in its camera's frame, as the plane is: on it.
    for (i, camera) in gt.cameras.iter().enumerate() {
        let laser = gt
            .lasers
            .iter()
            .find(|l| l.camera.as_deref() == Some(camera.id.as_str()))
            .unwrap();
        let plane = &laser.camera_planes[i];
        let on = Vector3::from(plane.normal).dot(&Vector3::from(laser.camera_apexes[i]))
            + plane.distance;
        assert!(on.abs() < 1e-12, "{}: {on}", camera.id);
    }

    // `etendue calibrate`: the cover stated, the line read on the pattern; then no cover.
    assert!(laser_scatter_note(&gt, None).is_none());
    assert!(laser_scatter_note(&gt, Some(CoverModel::None)).is_some());
    let auto = run(&gt, &obs, None);
    print!("{}", auto.table());
    let rows = calibrated(&auto, &placed);
    print_calibrated("calibrate, cover stated", &rows);
    assert!(
        auto.gated && auto.pass,
        "the line read where it scatters closes"
    );
    assert_eq!(rows.len(), 3);
    for (camera, a) in &rows {
        assert!(
            a.offset_um.abs() < 1.0 && a.tilt_deg < 1e-4,
            "{camera}: {a:?}"
        );
    }
    let none = run(&gt, &obs, Some(CoverModel::None));
    print_calibrated("calibrate, no cover", &calibrated(&none, &placed));
    assert!(none.gated && !none.pass);

    // The control: with the line on the cover's top face there is nothing to say (that loop
    // closes in `calibrate_cover.rs`).
    let on_top = truth(
        &covered("rig3_laser_ur5e", Some(LaserScatter::CoverTop)),
        "rig3_laser_ur5e",
        "rig3_top",
    );
    assert_eq!(on_top.target.laser_scatter, Some(LaserScatter::CoverTop));
    assert!(laser_scatter_note(&on_top, None).is_none());
}

/// A triangulation head (one camera, its laser): the same study.
#[test]
fn the_wrong_scatter_surface_biases_a_head_s_laser_plane() {
    let mut scene = covered("laser_ur5e", None);
    scene.cameras.retain(|c| c.id == "cam_left");
    let cam = scene.cameras[0].clone();
    let laser = &mut scene.lasers[0];
    laser.parent_se3_self = cam.parent_se3_self.inverse() * laser.parent_se3_self;
    laser.parent = FrameRef::from(cam.id.as_str());
    laser.camera = Some(cam.id.clone());
    let gt = truth(&scene, "laser_ur5e", "head");
    let obs = observe(&gt, &ObservationNoise::default());
    let placed = place(&gt, &obs);
    let fits = fits(&placed);
    print_fits("head, true poses", &fits);
    let [(_, [top, bare, pattern])] = fits.as_slice() else {
        panic!("one camera expected");
    };
    assert!(placed[0].closed_form_m < 1e-12);
    assert!(pattern.offset_um.abs() < 1e-3);
    assert!(top.offset_um < 0.0 && bare.offset_um > 0.0);
    for (title, model) in [
        ("calibrate, cover stated", None),
        ("calibrate, no cover", Some(CoverModel::None)),
    ] {
        let report = run(&gt, &obs, model);
        print!("{}", report.table());
        let rows = calibrated(&report, &placed);
        print_calibrated(title, &rows);
        if model.is_none() {
            assert!(
                report.gated && report.pass,
                "the head closes over the cover"
            );
            let [(_, a)] = rows.as_slice() else {
                panic!("one plane expected");
            };
            assert!(a.offset_um.abs() < 1.0 && a.tilt_deg < 1e-4, "{a:?}");
        }
    }
}

/// The study of a dataset on disk (module docs): `gt.json`, with the detector's stripes when
/// they are there, else the truth's own pixels. Prints per camera and the aggregates.
#[test]
#[ignore = "needs ETENDUE_LASER_SCATTER_DATASET"]
fn the_scatter_study_of_a_dataset() {
    let dir = PathBuf::from(
        std::env::var("ETENDUE_LASER_SCATTER_DATASET").expect("ETENDUE_LASER_SCATTER_DATASET"),
    );
    let gt: GroundTruth =
        serde_json::from_str(&std::fs::read_to_string(dir.join("gt.json")).unwrap()).unwrap();
    println!(
        "laser scatter of the ground truth: {:?}; cover {:?}",
        gt.target.laser_scatter, gt.target.cover
    );
    let exact = observe(&gt, &ObservationNoise::default());
    let mut sets = vec![("the truth's pixels", exact)];
    let (features, laser) = (dir.join("features.json"), dir.join("laser_features.json"));
    if features.exists() && laser.exists() {
        let detected = etendue_cli::calibrate::read_detected(&gt, &features, &laser).unwrap();
        sets.push(("the detector's pixels", detected));
    }
    for (title, obs) in &sets {
        let fits = fits(&place(&gt, obs));
        print_fits(title, &fits);
        for (name, i) in [("cover_top", 0), ("no cover", 1), ("pattern", 2)] {
            let mut offsets: Vec<f64> = fits.iter().map(|(_, a)| a[i].offset_um).collect();
            let mut tilts: Vec<f64> = fits.iter().map(|(_, a)| a[i].tilt_deg).collect();
            offsets.sort_by(f64::total_cmp);
            tilts.sort_by(f64::total_cmp);
            let mid = |v: &[f64]| v[v.len() / 2];
            println!(
                "  {name:<10} offset µm min/median/max {:+.1} / {:+.1} / {:+.1}; tilt deg \
                 {:.4} / {:.4} / {:.4}",
                offsets[0],
                mid(&offsets),
                offsets[offsets.len() - 1],
                tilts[0],
                mid(&tilts),
                tilts[tilts.len() - 1]
            );
        }
    }
}
