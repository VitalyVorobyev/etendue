//! The set-up of G28.2 (P28 step 2), shared with G29.2 (P29 step 1b): an empty closed
//! 1 × 1 × 1 m cell lit by four cove strips, its probes (the centre of each face, the wall over
//! a strip, two cards) and the radiosity solve they are read against.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::f64::consts::PI;

use super::g24::{camera, job, luminance, mean_se};
use etendue_core::radiometry::radiosity::{Radiosity, Seen};
use etendue_scene::{
    EnclosureFaces, EnclosureSpec, FrameGraph, FrameRef, LightShape, LightSpec, SceneSpec,
    SurfaceSpec, TargetGeometry,
};
use etendue_synth::CanonicalCamera;
use etendue_synth::cell::solve_cell;
use etendue_synth::images::LinearImage;
use etendue_synth::job::{
    Device, EnclosureLight, JobLight, JobOutput, JobShot, JobTarget, OutputKind, RenderSettings,
    job_enclosures, row_major, scene_diffuse_bounces,
};
use nalgebra::{Isometry3, Point2, Point3, Translation3, UnitQuaternion, Vector3};

/// The cell's interior.
pub const SIZE: f64 = 1.0;
/// The strips' power together: mean wall radiance ρ/(1 − ρ).
pub const POWER_W: f64 = 6.0 * PI;
/// Patches along each axis in the reference.
pub const DIVISIONS: usize = 16;
/// The wall probes: pixels that see a wall within this of the probe point.
pub const WALL_PROBE_M: f64 = 0.12;
/// The cards: their side, reflectance, the radius of their probe.
pub const CARD_M: f64 = 0.04;
pub const CARD_RHO: f64 = 0.9;
pub const CARD_PROBE_M: f64 = 0.015;
/// The eye of the wall views.
pub const EYE: [f64; 3] = [0.0, 0.0, 0.5];

pub fn cell(rho: f64) -> SceneSpec {
    let mut scene = SceneSpec::new();
    scene.enclosures.push(EnclosureSpec {
        id: "cell".into(),
        parent: FrameRef::world(),
        parent_se3_self: Isometry3::identity(),
        size_m: [SIZE; 3],
        reflectance: rho,
        faces: EnclosureFaces::default(),
    });
    let at = 0.5 * SIZE - 0.03;
    for (id, x, y, size_m) in [
        ("strip_x_min", -at, 0.0, [0.01, 0.8]),
        ("strip_x_max", at, 0.0, [0.01, 0.8]),
        ("strip_y_min", 0.0, -at, [0.8, 0.01]),
        ("strip_y_max", 0.0, at, [0.8, 0.01]),
    ] {
        scene.lights.push(LightSpec {
            film: None,
            id: id.into(),
            parent: FrameRef::entity("cell"),
            parent_se3_self: Isometry3::translation(x, y, SIZE - 0.1),
            power_w: POWER_W / 4.0,
            color: [1.0; 3],
            shape: LightShape::Area { size_m },
        });
    }
    scene.validate().unwrap();
    scene
}

/// A CV camera at `eye` looking at `to`.
pub fn looking(eye: Point3<f64>, to: Point3<f64>) -> Isometry3<f64> {
    let forward = to - eye;
    let up = if forward.x.abs() + forward.y.abs() < 1e-9 {
        Vector3::y()
    } else {
        Vector3::z()
    };
    Isometry3::face_towards(&eye, &to, &up)
}

pub struct Probe {
    pub name: &'static str,
    pub gated: bool,
    /// The camera: `wide` or `tele`, and its pose.
    pub wide: bool,
    pub cam: Isometry3<f64>,
    /// A card's pose, for a target probe; a wall point otherwise.
    pub card: Option<Isometry3<f64>>,
    pub point: Point3<f64>,
    pub radius: f64,
}

pub fn cards() -> [(&'static str, Isometry3<f64>); 2] {
    [
        ("level", Isometry3::translation(0.25, 0.2, 0.3)),
        (
            "upright",
            Isometry3::from_parts(
                Translation3::new(-0.3, -0.25, 0.6),
                UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.5 * PI),
            ),
        ),
    ]
}

pub fn probes() -> Vec<Probe> {
    let eye = Point3::from(EYE);
    let h = 0.5 * SIZE;
    let wall = |name, gated, point: Point3<f64>, radius| Probe {
        name,
        gated,
        wide: true,
        cam: looking(eye, point),
        card: None,
        point,
        radius,
    };
    let mut out = vec![
        wall("x_min", true, Point3::new(-h, 0.0, h), WALL_PROBE_M),
        wall("x_max", true, Point3::new(h, 0.0, h), WALL_PROBE_M),
        wall("y_min", true, Point3::new(0.0, -h, h), WALL_PROBE_M),
        wall("y_max", true, Point3::new(0.0, h, h), WALL_PROBE_M),
        wall("floor", true, Point3::new(0.0, 0.0, 0.0), WALL_PROBE_M),
        wall("ceiling", true, Point3::new(0.0, 0.0, SIZE), WALL_PROBE_M),
        wall("over strip", false, Point3::new(h, 0.0, SIZE - 0.05), 0.04),
    ];
    for (name, pose) in cards() {
        let centre = pose * Point3::origin();
        out.push(Probe {
            name,
            gated: true,
            wide: false,
            cam: looking(pose * Point3::new(0.0, 0.0, 0.3), centre),
            card: Some(pose),
            point: centre,
            radius: CARD_PROBE_M,
        });
    }
    out
}

pub fn shot(scene: &SceneSpec, k: usize, probe: &Probe) -> JobShot {
    let graph = FrameGraph::build(scene, &[]).unwrap();
    let world = graph.resolve(|_, _| Isometry3::identity());
    let mut poses: BTreeMap<String, [f64; 16]> = graph
        .names()
        .zip(&world)
        .map(|(name, pose)| (name.to_owned(), row_major(pose)))
        .collect();
    // Only the card a shot reads is in the cell: the other waits outside (under the floor), so
    // that it takes none of the cell's light.
    for (id, pose) in cards() {
        let read = probe.card.is_some() && id == probe.name;
        let parked = Isometry3::translation(0.0, 0.0, -5.0);
        poses.insert(id.into(), row_major(if read { &pose } else { &parked }));
    }
    for id in ["wide", "tele"] {
        poses.insert(id.into(), row_major(&probe.cam));
    }
    JobShot {
        capture: format!("p{k}"),
        sample: 0,
        poses,
        outputs: vec![JobOutput {
            camera: if probe.wide { "wide" } else { "tele" }.into(),
            path: format!("exr/p{k}.exr"),
            kind: OutputKind::Image,
        }],
    }
}

/// The job of `scene` for `probes`, with the scene's own bounce limit or `bounces`, its
/// enclosure lit as `light` says.
pub fn cell_job(
    scene: &SceneSpec,
    probes: &[Probe],
    spp: u32,
    bounces: Option<u32>,
    light: EnclosureLight,
    cameras: [&CanonicalCamera; 2],
) -> etendue_synth::job::RenderJob {
    let card = SurfaceSpec {
        white_reflectance: CARD_RHO,
        black_reflectance: CARD_RHO,
        specular: None,
        cover: None,
    };
    let targets = cards()
        .iter()
        .map(|(id, _)| {
            let geometry = TargetGeometry::Rectangle {
                width: CARD_M,
                height: CARD_M,
            };
            JobTarget::new(id, id, &geometry)
                .unwrap()
                .with_surface(&card)
                .unwrap()
        })
        .collect();
    let lights = scene
        .lights
        .iter()
        .map(|l| JobLight {
            id: l.id.clone(),
            frame: l.id.clone(),
            power_w: l.power_w,
            color: l.color,
            shape: l.shape.clone(),
            radiance: None,
        })
        .collect();
    let settings = RenderSettings {
        samples: spp,
        seed: 0,
        device: Device::Gpu,
        clip: [0.001, 10.0],
        photometric: true,
        diffuse_bounces: bounces.or(scene_diffuse_bounces(scene)),
        enclosure_light: light,
        ..RenderSettings::default()
    }
    .lit_by(scene, None);
    let mut job = job(
        settings,
        targets,
        lights,
        vec![camera("wide", cameras[0]), camera("tele", cameras[1])],
        probes
            .iter()
            .enumerate()
            .map(|(k, p)| shot(scene, k, p))
            .collect(),
    );
    job.enclosures = job_enclosures(scene);
    job
}

pub struct Reading {
    pub pixels: usize,
    pub rendered: f64,
    pub reference: f64,
    /// A wall probe: the mean of the solve's final gather at each pixel's wall point.
    pub gathered: Option<f64>,
    pub se: f64,
    /// The rendered value of each pixel read, in the image's order.
    pub values: Vec<f64>,
}

impl Reading {
    pub fn error(&self) -> f64 {
        self.rendered / self.reference - 1.0
    }
}

/// `probe` in `img` against `solved` (the cell's frame is the world's).
pub fn read(
    probe: &Probe,
    img: &LinearImage,
    canonical: &CanonicalCamera,
    solved: &Radiosity,
) -> Reading {
    let model = canonical.model().unwrap();
    let eye = probe.cam * Point3::origin();
    // A card's irradiance: the solve at its centre and at four points 10 mm from it.
    let card_reference = probe.card.map(|pose| {
        let normal = pose * Vector3::z();
        let offsets = [
            [0.0, 0.0],
            [0.01, 0.0],
            [-0.01, 0.0],
            [0.0, 0.01],
            [0.0, -0.01],
        ];
        offsets
            .iter()
            .map(|o| {
                solved
                    .irradiance(&(pose * Point3::new(o[0], o[1], 0.0)), &normal)
                    .total()
            })
            .sum::<f64>()
            / 5.0
    });
    let (mut rendered, mut residual, mut reference) = (Vec::new(), Vec::new(), Vec::new());
    let mut gathered = Vec::new();
    for j in 0..i64::from(img.height) {
        for i in 0..i64::from(img.width) {
            let ray = probe.cam
                * model
                    .backproject_pixel(&Point2::new(i as f64, j as f64))
                    .direction;
            let value = luminance(img, i, j);
            let expected = match (probe.card, card_reference) {
                (Some(pose), Some(e)) => {
                    // Where the ray meets the card's plane, in the card's frame.
                    let (o, d) = (pose.inverse() * eye, pose.inverse() * ray);
                    let p = o - d * (o.z / d.z);
                    if p.x.hypot(p.y) > probe.radius {
                        continue;
                    }
                    CARD_RHO * e / PI
                }
                _ => match solved.seen(&eye, &ray) {
                    Some(Seen::Wall { patch, radiance }) => {
                        // The wall point: on the patch's face, along the ray.
                        let face = solved.patch(patch).face;
                        let axis = face.axis();
                        let plane = if axis == 2 {
                            if face.is_max() { SIZE } else { 0.0 }
                        } else if face.is_max() {
                            0.5 * SIZE
                        } else {
                            -0.5 * SIZE
                        };
                        let hit = eye + ray * ((plane - eye[axis]) / ray[axis]);
                        if (hit - probe.point).norm() > probe.radius {
                            continue;
                        }
                        gathered.push(solved.gathered_radiance(face, &hit));
                        radiance
                    }
                    _ => continue,
                },
            };
            rendered.push(value);
            reference.push(expected);
            residual.push(value - expected);
        }
    }
    let (mean_r, _) = mean_se(&rendered);
    let (mean_e, _) = mean_se(&reference);
    let (_, se) = mean_se(&residual);
    Reading {
        pixels: rendered.len(),
        rendered: mean_r,
        reference: mean_e,
        gathered: (!gathered.is_empty()).then(|| mean_se(&gathered).0),
        se: se / mean_e,
        values: rendered,
    }
}

pub fn solve(scene: &SceneSpec, divisions: usize) -> Radiosity {
    let identity = |_: &str| Some(Isometry3::identity());
    // Every frame of this scene is the cell's or hangs in it unturned: resolve them properly.
    let graph = FrameGraph::build(scene, &[]).unwrap();
    let world = graph.resolve(|_, _| Isometry3::identity());
    let pose = |name: &str| graph.index_of(name).map(|i| world[i]).or(identity(name));
    let cell = solve_cell(scene, "cell", pose, [divisions; 3]).unwrap();
    assert!(cell.left_out.is_empty());
    cell.radiosity
}
