//! Render jobs for the Blender backend ([ADR 0005](https://github.com/VitalyVorobyev/etendue/blob/main/docs/adrs/0005-blender-renderer.md)).
//!
//! A [`RenderJob`] is everything the embedded Blender script needs and nothing
//! it would have to compute: meshes and target surfaces (as triangles) bound
//! to frame names, lights,
//! each camera's canonical pinhole (ADR 0004), and per shot the baked
//! `world_se3_frame` of every frame it uses, as row-major 4 × 4 matrices. The
//! script builds the scene once and only sets matrices per shot — no
//! kinematics, no camera-model math.

use std::collections::{BTreeMap, BTreeSet};

use etendue_core::radiometry::annulus::{annulus_radiance, indirect_annular_radiance};
use etendue_core::radiometry::annulus_taper::tapered_annulus_radiance;
use etendue_scene::{BakedScenario, LightShape, SceneSpec};
use nalgebra::Isometry3;
use serde::{Deserialize, Serialize};

use crate::remap::CanonicalCamera;
use crate::ringgrid::TargetPrints;
use crate::target_mesh::target_mesh;
use crate::{Error, Result};

mod enclosure;
mod paper;
mod target;

pub use enclosure::{
    BOUNCE_RESIDUAL, EnclosureLight, JobEnclosure, MAX_DIFFUSE_BOUNCES, MIN_DIFFUSE_BOUNCES,
    bounce_residual, diffuse_bounces, job_enclosures, scene_diffuse_bounces,
};
pub use paper::{flat_half_size_m, framed, paper_margin_m};
pub use target::{JobCover, JobSpecular, JobSurface, JobTarget};

/// The job format version the embedded script reads. Version 3 draws
/// targets from triangle meshes (any calib-targets target, the PuzzlePole
/// cylinder included) instead of planar cells. Version 4 adds laser views:
/// cameras offset from their frame, depth-only outputs, and the Normal and
/// Diffuse Color passes laser images are composited from. Version 5 (P24) adds
/// a target's surface optics ([`JobSurface`]: reflectances, a specular
/// interface, a transparent cover) and the annular light table, an emissive
/// mesh of radiance [`JobLight::radiance`]. An enclosure ([`JobEnclosure`], P28), a mesh's
/// reflectance and the diffuse bounces are optional additions to version 5: a job without them
/// is written as before.
pub const JOB_VERSION: u32 = 5;

/// Object-index pass value of targets (ADR 0006 occlusion: `IndexOB == this`
/// means the target is visible at that pixel).
pub const TARGET_PASS_INDEX: u32 = 1;
/// Object-index pass value of robot meshes.
pub const ROBOT_PASS_INDEX: u32 = 100;

/// Where Cycles runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    /// The first GPU backend available (Metal, OptiX, CUDA, HIP, oneAPI), else CPU.
    Gpu,
    /// CPU only.
    Cpu,
}

/// Render settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderSettings {
    /// Cycles samples per pixel.
    pub samples: u32,
    /// Cycles seed (fixed: renders are reproducible, P4-5).
    pub seed: u32,
    /// Where Cycles runs.
    pub device: Device,
    /// Radiance of a uniform white environment. A scene without lights needs
    /// some; `0` turns it off.
    pub ambient: f64,
    /// The colour of that environment (linear RGB, each in `[0, 1]`); white unless the scene's
    /// ambient light has one ([`RenderSettings::lit_by`]).
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub ambient_color: [f64; 3],
    /// Near and far clip distances in metres.
    pub clip: [f64; 2],
    /// An absolute photometric render (P24d): the script renders it with its photometric
    /// settings (every sample taken, no clamping, caustics) even without version-5 content, so a
    /// plain scene's radiance is measured like a lit one's. Absent (false), a job without that
    /// content renders as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub photometric: bool,
    /// The diffuse bounces a path may take, in place of the script's 8, for a scene with an
    /// enclosure ([`scene_diffuse_bounces`], set by [`build_job`]); absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diffuse_bounces: Option<u32>,
    /// How light reaches a pattern under a transparent cover (P29); absent, next-event
    /// estimation.
    #[serde(default, skip_serializing_if = "CoverLight::is_next_event")]
    pub cover_light: CoverLight,
    /// How an enclosure's light is rendered (P29); absent, by final gather. A job without an
    /// enclosure ignores it.
    #[serde(default, skip_serializing_if = "EnclosureLight::is_final_gather")]
    pub enclosure_light: EnclosureLight,
    /// Also write each light's part of the image as a pass of its own ([`light_group`],
    /// [`AMBIENT_GROUP`]), so the image at other powers can be made without rendering.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub light_groups: bool,
}

/// The Cycles light group of the ambient light.
pub const AMBIENT_GROUP: &str = "ambient";

/// The Cycles light group of the job's `i`-th light. Not its id: Blender rewrites a dot in a
/// group's name.
#[must_use]
pub fn light_group(i: usize) -> String {
    format!("light{i}")
}

/// How light reaches a pattern under a transparent cover (P29, gate G29.1). Camera rays refract
/// at the cover and see its mirror image either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverLight {
    /// The light crosses the cover's top in a straight line, weighted by Fresnel's
    /// transmittance and `1/n²`, so next-event estimation lights the pattern; the cover's
    /// internal reflection onto the pattern and the light through its sides are kept. Within
    /// about 1 % of [`CoverLight::Caustic`] under a clear cover, 1–2 % low under an anti-glare
    /// one, at 1/4 to 1/14 of its noise at equal samples (G29.1).
    #[default]
    NextEvent,
    /// Only along refracted (caustic) paths, which next-event estimation cannot sample:
    /// unbiased, about 10⁵ samples per pixel from the sensor's noise (G24.3). The reference.
    Caustic,
}

impl CoverLight {
    #[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
    fn is_next_event(&self) -> bool {
        *self == Self::NextEvent
    }
}

const WHITE: [f64; 3] = [1.0, 1.0, 1.0];

fn white() -> [f64; 3] {
    WHITE
}

fn is_white(c: &[f64; 3]) -> bool {
    *c == WHITE
}

impl RenderSettings {
    /// The environment of a render of `scene`: the single place that says which ambient wins.
    ///
    /// 1. An `explicit` radiance (the CLI's `--ambient`, a replay cell's `ambient_radiance`)
    ///    wins, in white.
    /// 2. Otherwise a photometric render ([`RenderSettings::photometric`]) takes the scene's
    ///    [`ambient`](SceneSpec::ambient) (radiance, colour), or none (0) when the scene has none.
    /// 3. Otherwise (a picture render, whose brightness is arbitrary) the default of the
    ///    settings, white 1, as before the scene had an ambient: the scene's is not read.
    #[must_use]
    pub fn lit_by(mut self, scene: &SceneSpec, explicit: Option<f64>) -> Self {
        match (explicit, &scene.ambient) {
            (Some(radiance), _) => {
                self.ambient = radiance;
                self.ambient_color = WHITE;
            }
            (None, Some(a)) if self.photometric => {
                self.ambient = a.radiance;
                self.ambient_color = a.color;
            }
            (None, None) if self.photometric => {
                self.ambient = 0.0;
                self.ambient_color = WHITE;
            }
            _ => {}
        }
        self
    }
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            samples: 64,
            seed: 0,
            device: Device::Gpu,
            ambient: 1.0,
            ambient_color: WHITE,
            clip: [0.01, 50.0],
            photometric: false,
            diffuse_bounces: None,
            cover_light: CoverLight::NextEvent,
            enclosure_light: EnclosureLight::FinalGather,
            light_groups: false,
        }
    }
}

/// A mesh file placed at a frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobMesh {
    /// Object name.
    pub id: String,
    /// Frame it moves with.
    pub frame: String,
    /// Absolute path of the GLB (vertices in the frame, metres, Z up).
    pub path: String,
    /// Object-index pass value.
    pub pass_index: u32,
    /// Its diffuse reflectance, when the scene states one (a robot's, a part's): a Lambertian
    /// surface of it. Absent, the script's grey mesh material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflectance: Option<f64>,
}

/// A light (etendue `LightSpec`; directional lights emit along local +Z).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobLight {
    /// Object name.
    pub id: String,
    /// Frame it moves with.
    pub frame: String,
    /// Radiant power, watts.
    pub power_w: f64,
    /// Linear RGB.
    pub color: [f64; 3],
    /// Emitter shape.
    pub shape: LightShape,
    /// The radiance it emits, W/(m²·sr), for a light the renderer draws as an
    /// emissive surface (an annulus: `power_w / (π · π(r_out² − r_in²))`,
    /// `etendue_core::radiometry::annulus`; with soft edges, of its untapered part,
    /// `annulus_taper`). Its colour scales it per channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiance: Option<f64>,
}

/// A small emissive sphere in world coordinates, for convention probes (P4-2). Its
/// radiance is `emission · (N·V)²` — smooth, zero at the limb — so its image is a smooth
/// blob whose intensity-weighted centroid is the projection of its centre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobSphere {
    /// Object name.
    pub id: String,
    /// Centre in the world, metres.
    pub center: [f64; 3],
    /// Radius, metres.
    pub radius: f64,
    /// Emission strength (radiance of the white emitter).
    pub emission: f64,
}

/// A camera's canonical pinhole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobCamera {
    /// Camera id.
    pub id: String,
    /// Its frame (a CV camera frame).
    pub frame: String,
    /// Canonical width, pixels.
    pub width: u32,
    /// Canonical height, pixels.
    pub height: u32,
    /// Canonical focal length, pixels.
    pub focal_px: f64,
    /// Pose of the camera in its frame, row-major 4 × 4, when it is not the
    /// frame itself (a laser view: a CV camera frame in the laser's frame).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_se3_self: Option<[f64; 16]>,
}

/// What an output is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputKind {
    /// A camera image at the job's samples.
    #[default]
    Image,
    /// Only the Depth pass matters (a laser view, for shadows): one sample.
    Depth,
}

/// One image to render.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobOutput {
    /// Camera id.
    pub camera: String,
    /// EXR path relative to the output directory.
    pub path: String,
    /// What it is for.
    #[serde(default, skip_serializing_if = "is_image")]
    pub kind: OutputKind,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if signature
fn is_image(kind: &OutputKind) -> bool {
    *kind == OutputKind::Image
}

/// One posed instant: a capture of the scenario.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobShot {
    /// Capture id.
    pub capture: String,
    /// Baked sample index.
    pub sample: usize,
    /// `world_se3_frame`, row-major 4 × 4, for every frame the job uses.
    pub poses: BTreeMap<String, [f64; 16]>,
    /// The images to render at this shot.
    pub outputs: Vec<JobOutput>,
}

/// A render job (`job.json`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderJob {
    /// [`JOB_VERSION`].
    pub version: u32,
    /// Render settings.
    pub render: RenderSettings,
    /// Meshes (robot links, parts).
    pub meshes: Vec<JobMesh>,
    /// Targets.
    pub targets: Vec<JobTarget>,
    /// Lights.
    pub lights: Vec<JobLight>,
    /// Enclosures: matte walls (P28). A job with one is rendered photometrically.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enclosures: Vec<JobEnclosure>,
    /// Emissive probe spheres (fixed in the world).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spheres: Vec<JobSphere>,
    /// Cameras.
    pub cameras: Vec<JobCamera>,
    /// Shots, in time order.
    pub shots: Vec<JobShot>,
    /// Also write the Normal and Diffuse Color passes (for laser images).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub laser_passes: bool,
}

/// Row-major 4 × 4 of an isometry.
#[must_use]
pub fn row_major(iso: &Isometry3<f64>) -> [f64; 16] {
    let m = iso.to_homogeneous();
    std::array::from_fn(|k| m[(k / 4, k % 4)])
}

/// The scene's lights as the job carries them: an annulus with the radiance
/// its power gives it.
fn job_lights(scene: &SceneSpec) -> Vec<JobLight> {
    scene
        .lights
        .iter()
        .map(|l| JobLight {
            id: l.id.clone(),
            frame: l.id.clone(),
            power_w: l.power_out_w(),
            color: l.color,
            shape: l.shape.clone(),
            radiance: match l.shape {
                LightShape::Annulus {
                    inner_radius_m,
                    outer_radius_m,
                    edge_taper: None,
                } => Some(annulus_radiance(
                    l.power_out_w(),
                    inner_radius_m,
                    outer_radius_m,
                )),
                LightShape::Annulus {
                    inner_radius_m,
                    outer_radius_m,
                    edge_taper: Some(t),
                } => Some(tapered_annulus_radiance(
                    l.power_out_w(),
                    inner_radius_m,
                    outer_radius_m,
                    [t.inner_width_m, t.outer_width_m],
                )),
                LightShape::IndirectAnnular {
                    inner_radius_m,
                    outer_radius_m,
                    ..
                } => Some(indirect_annular_radiance(
                    l.power_out_w(),
                    inner_radius_m,
                    outer_radius_m,
                )),
                _ => None,
            },
        })
        .collect()
}

/// Build the job for every capture of `baked`.
///
/// `meshes` are the scene's mesh files (robot links as `"<robot>/<link>"`
/// frames, parts at their own frame) with absolute paths; `prints` the ring grids' prints
/// ([`crate::ringgrid`]), drawn in place of their targets' plain quads; `cameras` gives each
/// camera to render its canonical camera. Output paths are
/// `exr/<camera>/<capture>.exr`.
///
/// # Errors
///
/// [`Error::InvalidInput`] if the scenario has no capture, a camera or frame
/// is unknown, a target's surface is undetermined (a `board` puzzleboard
/// named by layout), or a target that is not planar has a cover.
///
/// Ring grids, and covered targets, are drawn with paper past their pattern
/// ([`paper_margin_m`]); a cover spans the paper.
pub fn build_job(
    scene: &SceneSpec,
    baked: &BakedScenario,
    meshes: Vec<JobMesh>,
    prints: &TargetPrints,
    cameras: &[(&str, &CanonicalCamera)],
    render: RenderSettings,
) -> Result<RenderJob> {
    let captures: Vec<usize> = baked.capture_indices().collect();
    if captures.is_empty() {
        return Err(Error::InvalidInput("the scenario has no capture".into()));
    }
    let targets = scene
        .targets
        .iter()
        .map(|t| {
            let print = prints.get(&t.id);
            let margin = paper_margin_m(t, print);
            // A display shows the pattern on its pixels; a print is drawn exactly.
            let drawn = |layout: &crate::board::BoardLayout| match &t.display {
                Some(display) => crate::display::display_mesh(layout, display)
                    .map_err(|e| Error::InvalidInput(format!("target `{}`: {e}", t.id))),
                None => Ok(target_mesh(layout)),
            };
            match print {
                Some(print) => Ok(JobTarget::from_mesh(
                    &t.id,
                    &t.id,
                    drawn(&print.layout(margin))?,
                )),
                None if margin > 0.0 || t.display.is_some() => {
                    match crate::board::layout(&t.geometry)? {
                        Some(layout) => Ok(JobTarget::from_mesh(
                            &t.id,
                            &t.id,
                            drawn(&framed(layout, margin))?,
                        )),
                        None if t.display.is_some() => Err(Error::InvalidInput(format!(
                            "target `{}`: a display needs a pattern to show",
                            t.id
                        ))),
                        None => JobTarget::new(&t.id, &t.id, &t.geometry),
                    }
                }
                None => JobTarget::new(&t.id, &t.id, &t.geometry),
            }
            .and_then(|target| match &t.surface {
                Some(surface) => target.with_surface(surface),
                None => Ok(target),
            })
            .map_err(|e| Error::InvalidInput(format!("target `{}`: {e}", t.id)))
        })
        .collect::<Result<Vec<_>>>()?;
    let lights = job_lights(scene);
    let enclosures = job_enclosures(scene);
    let render = RenderSettings {
        diffuse_bounces: scene_diffuse_bounces(scene),
        ..render
    };
    let job_cameras = cameras
        .iter()
        .map(|(id, canonical)| {
            if !scene.cameras.iter().any(|c| c.id == *id) {
                return Err(Error::InvalidInput(format!("no camera `{id}`")));
            }
            Ok(JobCamera {
                id: (*id).to_owned(),
                frame: (*id).to_owned(),
                width: canonical.resolution[0],
                height: canonical.resolution[1],
                focal_px: canonical.focal_px(),
                frame_se3_self: None,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let used: BTreeSet<&str> = meshes
        .iter()
        .map(|m| m.frame.as_str())
        .chain(targets.iter().map(|b| b.frame.as_str()))
        .chain(lights.iter().map(|l| l.frame.as_str()))
        .chain(enclosures.iter().map(|e| e.frame.as_str()))
        .chain(job_cameras.iter().map(|c| c.frame.as_str()))
        .collect();
    let index: BTreeMap<&str, usize> = baked
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| (f.as_str(), i))
        .collect();
    let columns = used
        .iter()
        .map(|f| {
            index.get(f).map(|&i| (*f, i)).ok_or_else(|| {
                Error::InvalidInput(format!("frame `{f}` is not in the baked scenario"))
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let shots = captures
        .iter()
        .map(|&k| {
            let sample = &baked.samples[k];
            let capture = sample
                .capture
                .as_ref()
                .map(|c| c.id.clone())
                .unwrap_or_default();
            JobShot {
                poses: columns
                    .iter()
                    .map(|&(f, i)| (f.to_owned(), row_major(&sample.world_se3_frame[i])))
                    .collect(),
                outputs: job_cameras
                    .iter()
                    .map(|c| JobOutput {
                        camera: c.id.clone(),
                        path: format!("exr/{}/{capture}.exr", c.id),
                        kind: OutputKind::Image,
                    })
                    .collect(),
                capture,
                sample: k,
            }
        })
        .collect();

    Ok(RenderJob {
        version: JOB_VERSION,
        render,
        meshes,
        targets,
        lights,
        enclosures,
        spheres: Vec::new(),
        cameras: job_cameras,
        shots,
        laser_passes: false,
    })
}

/// A depth-only view from a laser's origin, for its shadows.
#[derive(Clone, Debug)]
pub struct LaserView {
    /// Camera id in the job (`<laser>/view<k>`).
    pub id: String,
    /// The laser.
    pub laser: String,
    /// The view's pinhole.
    pub camera: CanonicalCamera,
    /// Its CV camera frame in the laser frame.
    pub laser_se3_view: Isometry3<f64>,
}

impl LaserView {
    /// EXR path of this view at `capture`.
    #[must_use]
    pub fn path(&self, capture: &str) -> String {
        format!("exr/{}/{capture}.exr", self.id)
    }
}

/// Add laser images to `job`: the Normal and Diffuse Color passes on every
/// image, and every view of `views` rendered (depth only) at every shot.
///
/// # Errors
///
/// [`Error::InvalidInput`] if a view's laser is not a frame of `baked`.
pub fn add_laser_views(
    job: &mut RenderJob,
    baked: &BakedScenario,
    views: &[LaserView],
) -> Result<()> {
    job.laser_passes = true;
    for view in views {
        let i = baked
            .frames
            .iter()
            .position(|f| *f == view.laser)
            .ok_or_else(|| {
                Error::InvalidInput(format!(
                    "laser `{}` is not in the baked scenario",
                    view.laser
                ))
            })?;
        job.cameras.push(JobCamera {
            id: view.id.clone(),
            frame: view.laser.clone(),
            width: view.camera.resolution[0],
            height: view.camera.resolution[1],
            focal_px: view.camera.focal_px(),
            frame_se3_self: Some(row_major(&view.laser_se3_view)),
        });
        for shot in &mut job.shots {
            shot.poses.insert(
                view.laser.clone(),
                row_major(&baked.samples[shot.sample].world_se3_frame[i]),
            );
            shot.outputs.push(JobOutput {
                camera: view.id.clone(),
                path: view.path(&shot.capture),
                kind: OutputKind::Depth,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Translation3, UnitQuaternion, Vector3};

    fn example_scene() -> SceneSpec {
        let text = include_str!("../../../../examples/eye_in_hand_ur5e/scene.json");
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_scene_without_ambient_renders_the_job_it_did_before() {
        let scene = example_scene();
        assert!(scene.ambient.is_none());
        // The CLI's default: no `--ambient`, a picture render. The job's `render` block is the
        // one written before the scene had an ambient light: no `ambient_color`.
        let picture = RenderSettings::default().lit_by(&scene, None);
        assert_eq!(picture, RenderSettings::default());
        assert_eq!(
            serde_json::to_value(picture).unwrap(),
            serde_json::json!({
                "samples": 64, "seed": 0, "device": "gpu", "ambient": 1.0,
                "clip": [0.01, 50.0]
            })
        );
        // The gates' flags: `--photometric … --ambient 0`.
        let photometric = RenderSettings {
            photometric: true,
            ..RenderSettings::default()
        };
        let gate = photometric.clone().lit_by(&scene, Some(0.0));
        assert_eq!(
            serde_json::to_value(gate).unwrap(),
            serde_json::json!({
                "samples": 64, "seed": 0, "device": "gpu", "ambient": 0.0,
                "clip": [0.01, 50.0], "photometric": true
            })
        );
    }

    #[test]
    fn the_scenes_ambient_lights_a_photometric_render_unless_overridden() {
        let mut scene = example_scene();
        scene.ambient = Some(etendue_scene::AmbientSpec {
            radiance: 0.25,
            color: [1.0, 0.5, 0.0],
        });
        let photometric = RenderSettings {
            photometric: true,
            ..RenderSettings::default()
        };
        let own = photometric.clone().lit_by(&scene, None);
        assert_eq!((own.ambient, own.ambient_color), (0.25, [1.0, 0.5, 0.0]));
        let json = serde_json::to_value(&own).unwrap();
        assert_eq!(json["ambient_color"], serde_json::json!([1.0, 0.5, 0.0]));
        // An explicit radiance wins, white.
        let explicit = photometric.clone().lit_by(&scene, Some(2.0));
        assert_eq!((explicit.ambient, explicit.ambient_color), (2.0, [1.0; 3]));
        // A photometric scene without one is dark; a picture render ignores the scene's.
        let mut bare = example_scene();
        bare.ambient = None;
        assert_eq!(photometric.lit_by(&bare, None).ambient, 0.0);
        let picture = RenderSettings::default().lit_by(&scene, None);
        assert_eq!((picture.ambient, picture.ambient_color), (1.0, [1.0; 3]));
    }

    #[test]
    fn only_a_photometric_render_says_so_in_its_job() {
        let legacy = serde_json::to_value(RenderSettings::default()).unwrap();
        assert!(legacy.get("photometric").is_none(), "{legacy}");
        let photometric = RenderSettings {
            photometric: true,
            ..RenderSettings::default()
        };
        assert_eq!(
            serde_json::to_value(&photometric).unwrap()["photometric"],
            true
        );
    }

    #[test]
    fn row_major_layout() {
        let iso = Isometry3::from_parts(
            Translation3::new(1.0, 2.0, 3.0),
            UnitQuaternion::from_axis_angle(&Vector3::z_axis(), std::f64::consts::FRAC_PI_2),
        );
        let m = row_major(&iso);
        // First row: (cos, −sin, 0, tx).
        assert!((m[0]).abs() < 1e-15 && (m[1] + 1.0).abs() < 1e-15 && m[3] == 1.0);
        assert_eq!(&m[12..], &[0.0, 0.0, 0.0, 1.0]);
        assert_eq!(m[7], 2.0);
    }

    #[test]
    fn an_annular_light_carries_its_radiance() {
        let mut scene = SceneSpec::new();
        scene.lights.push(etendue_scene::LightSpec {
            film: None,
            id: "table".into(),
            parent: etendue_scene::FrameRef::from(etendue_scene::WORLD),
            parent_se3_self: Isometry3::identity(),
            power_w: 50.0,
            color: [1.0; 3],
            shape: LightShape::Area { size_m: [0.2, 0.2] },
        });
        let area = job_lights(&scene);
        assert_eq!(area[0].radiance, None);
        assert!(
            serde_json::to_value(&area[0])
                .unwrap()
                .get("radiance")
                .is_none()
        );
        scene.lights[0].shape = LightShape::Annulus {
            inner_radius_m: 0.125,
            outer_radius_m: 0.35,
            edge_taper: None,
        };
        let table = job_lights(&scene);
        let l = table[0].radiance.unwrap();
        let area = std::f64::consts::PI * (0.35 * 0.35 - 0.125 * 0.125);
        assert!((std::f64::consts::PI * l * area / 50.0 - 1.0).abs() < 1e-15);
    }
}
