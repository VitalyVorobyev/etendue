//! A scene's light field at a pose (P30): for each camera and planar target, the light on the
//! target and what the camera sees of it, from every light the models of `etendue_core::radiometry`
//! describe, without rendering. The studio computes it live; a search ranks a cell's variants on it.
//!
//! # What it takes
//!
//! - **Direct light**: every light the glare criterion takes (`annulus` and `area`,
//!   [`crate::glare::emitter`]), by its closed forms (the strips' Lambert polygon, the annulus's
//!   ring; not cut at the target's horizon, as the criterion has them).
//! - **The walls**: when the scene has an enclosure and its solve is given ([`crate::cell`],
//!   solved once per set-up of the box and its strips, not per pose), the irradiance the walls
//!   return to the target (`Radiosity::irradiance`'s walls part) on a lattice over the pattern
//!   ([`WallLight`]), and the wall radiance the camera sees mirrored in the target's cover
//!   (`Radiosity::seen` along the mirrored ray, times Fresnel's `R(θ)`), a veil.
//! - **Ambient**: the scene's `ambient`, a uniform radiance `L_a` (irradiance `π L_a`, mirrored
//!   `R(θ)·L_a`), as the glare criterion takes it.
//!
//! Per camera and target it gives, in radiometric units: the target's irradiance (direct, walls,
//! ambient) over the lattice points the camera sees; the veil (the strips' mirror images, as the
//! glare criterion samples them, the walls', the ambient light's) and the print's white and black
//! radiance toward the camera through the cover (`fresnel::PrintTransfer`) over the image cells
//! that see the pattern; hence the contrast with the veil, `(L_w + Lₘ)/(L_b + Lₘ)`. Each as its
//! minimum, median and maximum.
//!
//! # What it leaves out
//!
//! Nothing shades anything: the robot, the rig and the targets neither shade the walls nor take
//! their light (the solve is the empty cell's, an upper bound: G28.2's note 3). The walls are
//! matte. Only `area` lights are bounced by the walls (the others' light is direct only), and
//! lights of other shapes than `annulus` and `area` are not counted at all; [`LeftOut`] names
//! them. Only a scene's first enclosure is solved. Strip colour is not applied (radiometric
//! watts). A point outside the box takes nothing from the walls.

mod walls;

#[cfg(test)]
mod tests;

pub use walls::WallLight;

use etendue_core::radiometry::mirror::footprint::{MirrorMap, Plane, pixel_ray};
use etendue_core::radiometry::mirror::fresnel::{PrintTransfer, reflectance};
use etendue_core::radiometry::mirror::{self, Emitter, Interface};
use etendue_scene::SceneSpec;
use nalgebra::{Isometry3, Point2, Point3, Vector3};
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraModel;

use crate::cell::CellLight;
use crate::glare::{ambient_radiance, emitter, pattern, print};
use crate::{Error, Result};

/// How finely the light field samples.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// Points per side of the lattice over the pattern where the walls' irradiance is computed
    /// exactly (between them it is interpolated), at least 2.
    #[serde(default = "default_lattice")]
    pub lattice: u32,
    /// Columns of the image grid the veil and the print are sampled on (rows follow the image's
    /// aspect).
    #[serde(default = "default_cols")]
    pub grid_cols: u32,
}

fn default_lattice() -> u32 {
    5
}

fn default_cols() -> u32 {
    32
}

impl Default for Options {
    fn default() -> Self {
        Self {
            lattice: default_lattice(),
            grid_cols: default_cols(),
        }
    }
}

/// A quantity's minimum, median and maximum over the samples.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    /// The lowest.
    pub min: f64,
    /// The median (the upper one of an even count).
    pub median: f64,
    /// The highest.
    pub max: f64,
}

impl Spread {
    /// Of `values` (sorted in place); `None` when empty.
    #[must_use]
    pub fn of(values: &mut [f64]) -> Option<Self> {
        values.sort_by(f64::total_cmp);
        Some(Self {
            min: *values.first()?,
            median: values[values.len() / 2],
            max: values[values.len() - 1],
        })
    }
}

/// The irradiance of the target, W/m², over the lattice points in view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TargetIrradiance {
    /// Lattice points the camera sees (0: none; then the spreads are over the image cells, the
    /// walls' part interpolated).
    pub points: usize,
    /// From the lights directly.
    pub direct: Spread,
    /// From the walls (0 without an enclosure's solve).
    pub walls: Spread,
    /// From the ambient light, `π L_a`.
    pub ambient: f64,
    /// All of it.
    pub total: Spread,
}

/// The radiance mirrored in the target's cover toward the camera, W/(m²·sr), over the image cells
/// that see the pattern (0 everywhere for a print without a specular interface).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Veil {
    /// The flat lights' mirror images (the glare criterion's `R(θ)·L_e`), all of them.
    pub strips: Spread,
    /// The walls'.
    pub walls: Spread,
    /// The ambient light's.
    pub ambient: Spread,
    /// All of it.
    pub total: Spread,
}

/// What a camera sees of a target that is in its view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InView {
    /// Image cells that see the pattern.
    pub samples: usize,
    /// The target's irradiance.
    pub irradiance: TargetIrradiance,
    /// The veil.
    pub veil: Veil,
    /// The print's white toward the camera, through its cover, W/(m²·sr), without the veil.
    pub white: Spread,
    /// Its black.
    pub black: Spread,
    /// The contrast with the veil, `(L_w + Lₘ)/(L_b + Lₘ)`.
    pub contrast: Spread,
}

/// One camera's light field on one target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightField {
    /// Camera id.
    pub camera: String,
    /// Target id.
    pub target: String,
    /// The print's contrast without a veil, the cover's transfer included.
    pub contrast_unveiled: f64,
    /// What the camera sees; `None` when it does not see the pattern.
    pub view: Option<InView>,
}

/// The lights the light field does not take in full.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LeftOut {
    /// Not counted at all (not an `annulus` or an `area` light).
    pub lights: Vec<String>,
    /// Counted directly, but not bounced by the walls (an `annulus` in an enclosure).
    pub unbounced: Vec<String>,
}

/// The lights of `scene` the light field leaves out, with an enclosure solved or not.
#[must_use]
pub fn left_out(scene: &SceneSpec, cell: Option<&CellLight>) -> LeftOut {
    let mut out = LeftOut::default();
    for light in &scene.lights {
        if emitter(light, Isometry3::identity()).is_none() {
            out.lights.push(light.id.clone());
        } else if cell.is_some_and(|c| c.left_out.contains(&light.id)) {
            out.unbounced.push(light.id.clone());
        }
    }
    out
}

/// The scene's flat lights at their poses, as the glare criterion's emitters.
///
/// # Errors
///
/// [`Error::InvalidInput`] for a light without a pose.
pub fn emitters(
    scene: &SceneSpec,
    world_se3_frame: &dyn Fn(&str) -> Option<Isometry3<f64>>,
) -> Result<Vec<Emitter>> {
    let mut out = Vec::new();
    for light in &scene.lights {
        let pose = world_se3_frame(&light.id)
            .ok_or_else(|| Error::InvalidInput(format!("frame `{}` has no pose", light.id)))?;
        out.extend(emitter(light, pose));
    }
    Ok(out)
}

/// The direct irradiance of `emitters` at `p` on a surface of unit `normal` (world).
fn direct(emitters: &[Emitter], p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
    let mut e = 0.0;
    for em in emitters {
        let inv = em.world_se3_light.inverse();
        e += em
            .shape
            .irradiance(em.radiance, &(inv * p), &(inv.rotation * normal));
    }
    e
}

/// A camera at its projection frame, with its model and image size.
#[derive(Clone, Copy, Debug)]
pub struct Camera<'a> {
    /// Its id.
    pub id: &'a str,
    /// The model.
    pub model: &'a CameraModel,
    /// Image size, pixels.
    pub resolution: [u32; 2],
    /// The projection frame's pose.
    pub world_se3_camera: Isometry3<f64>,
}

/// What [`view`] takes of the light: the emitters at their poses, the walls on this target (if
/// solved), the ambient radiance.
pub struct Light<'a> {
    /// The flat lights ([`emitters`]).
    pub emitters: &'a [Emitter],
    /// The walls on the target.
    pub walls: Option<&'a WallLight<'a>>,
    /// The ambient radiance `L_a`, W/(m²·sr).
    pub ambient: f64,
}

/// The light field of `camera` on planar target `target` (id, its pattern, its print) under
/// `light` (module docs).
#[must_use]
pub fn view(
    camera: &Camera<'_>,
    (target, pattern): (&str, &mirror::Pattern),
    print: &mirror::Print,
    light: &Light<'_>,
    options: &Options,
) -> LightField {
    let (index, lift, transfer) = match print.interface {
        Interface::None => (1.0, 0.0, PrintTransfer::bare()),
        Interface::Cover {
            index, thickness_m, ..
        } => (index, thickness_m, PrintTransfer::covered(index)),
        Interface::Front { index } => (index, 0.0, PrintTransfer::front(index)),
    };
    let mirrors = !matches!(print.interface, Interface::None);
    let (w, b) = (print.white, print.black);
    let contrast_unveiled = w * transfer.factor(w, 1.0) / (b * transfer.factor(b, 1.0));
    let field = LightField {
        camera: camera.id.to_owned(),
        target: target.to_owned(),
        contrast_unveiled,
        view: None,
    };
    let eye = Point3::from(camera.world_se3_camera.translation.vector);
    let plane = Plane::of_frame(&pattern.world_se3_target, lift);
    if plane.height(&eye) <= 0.0 {
        return field;
    }
    let normal = plane.normal();
    let ambient_e = core::f64::consts::PI * light.ambient;
    let maps: Vec<Option<MirrorMap>> = light
        .emitters
        .iter()
        .map(|e| MirrorMap::new(&eye, plane, &e.world_se3_light).filter(|_| mirrors))
        .collect();

    // The image cells that see the pattern.
    let [width, height] = camera.resolution;
    let cols = options.grid_cols.max(1) as usize;
    let rows = ((cols as f64 * f64::from(height) / f64::from(width)).round() as usize).max(1);
    let target_inv = pattern.world_se3_target.inverse();
    let [x0, y0, x1, y1] = pattern.rect_m;
    let on = |q: &Point3<f64>| (x0..=x1).contains(&q.x) && (y0..=y1).contains(&q.y);
    let mut s = Samples::default();
    for j in 0..rows {
        for i in 0..cols {
            let px = [
                (i as f64 + 0.5) * f64::from(width) / cols as f64 - 0.5,
                (j as f64 + 0.5) * f64::from(height) / rows as f64 - 0.5,
            ];
            let dir = pixel_ray(camera.model, &camera.world_se3_camera, px);
            let Some(p) = plane.hit(&eye, &dir).filter(|p| on(&(target_inv * p))) else {
                continue;
            };
            let d = (p - eye).normalize();
            let cos = d.dot(&normal).abs();
            let r = if mirrors {
                reflectance(cos, index)
            } else {
                0.0
            };
            let mut strips = 0.0;
            for (em, map) in light.emitters.iter().zip(&maps) {
                if let Some(uv) = map.as_ref().and_then(|m| m.map_point(&p)) {
                    let t = em.shape.relative_radiance(uv);
                    if t > 0.0 {
                        strips += r * em.radiance * t;
                    }
                }
            }
            let walls_veil = match light.walls {
                Some(walls) if mirrors => r * walls.seen(&p, &(d - 2.0 * d.dot(&normal) * normal)),
                _ => 0.0,
            };
            let ambient_veil = r * light.ambient;
            let lm = strips + walls_veil + ambient_veil;
            let e_direct = direct(light.emitters, &p, &normal);
            let e_walls = light.walls.map_or(0.0, |walls| walls.interpolated(&p));
            let e = e_direct + e_walls + ambient_e;
            let lw = w * e / core::f64::consts::PI * transfer.factor(w, cos);
            let lb = b * e / core::f64::consts::PI * transfer.factor(b, cos);
            s.push(Sample {
                strips,
                walls_veil,
                ambient_veil,
                e_direct,
                e_walls,
                lw,
                lb,
                contrast: if lb + lm > 0.0 {
                    (lw + lm) / (lb + lm)
                } else {
                    contrast_unveiled
                },
            });
        }
    }
    if s.contrast.is_empty() {
        return field;
    }

    // The lattice points in view: exact irradiance there.
    let (mut e_direct, mut e_walls) = (Vec::new(), Vec::new());
    let n = options.lattice.max(2) as usize;
    let lattice: Vec<(Point3<f64>, f64)> = match light.walls {
        Some(walls) => walls.nodes().to_vec(),
        None => (0..n * n)
            .map(|k| {
                let f = |m: usize| m as f64 / (n - 1) as f64;
                let local = Point3::new(x0 + f(k % n) * (x1 - x0), y0 + f(k / n) * (y1 - y0), 0.0);
                (pattern.world_se3_target * local, 0.0)
            })
            .collect(),
    };
    let cam_inv = camera.world_se3_camera.inverse();
    let target_normal = pattern.world_se3_target.rotation * Vector3::z();
    for (p, walls) in &lattice {
        let seen = camera
            .model
            .project_point(&(cam_inv * p))
            .is_some_and(|px: Point2<f64>| {
                (-0.5..=f64::from(width) - 0.5).contains(&px.x)
                    && (-0.5..=f64::from(height) - 0.5).contains(&px.y)
            });
        if seen {
            e_direct.push(direct(light.emitters, p, &target_normal));
            e_walls.push(*walls);
        }
    }
    let points = e_direct.len();
    if points == 0 {
        e_direct.clone_from(&s.e_direct);
        e_walls.clone_from(&s.e_walls);
    }
    let mut e_total: Vec<f64> = e_direct
        .iter()
        .zip(&e_walls)
        .map(|(d, w)| d + w + ambient_e)
        .collect();
    let spread = |v: &mut Vec<f64>| {
        Spread::of(v).unwrap_or(Spread {
            min: 0.0,
            median: 0.0,
            max: 0.0,
        })
    };
    let mut veil_total: Vec<f64> = (0..s.strips.len())
        .map(|k| s.strips[k] + s.walls_veil[k] + s.ambient_veil[k])
        .collect();
    LightField {
        view: Some(InView {
            samples: s.contrast.len(),
            irradiance: TargetIrradiance {
                points,
                direct: spread(&mut e_direct),
                walls: spread(&mut e_walls),
                ambient: ambient_e,
                total: spread(&mut e_total),
            },
            veil: Veil {
                strips: spread(&mut s.strips),
                walls: spread(&mut s.walls_veil),
                ambient: spread(&mut s.ambient_veil),
                total: spread(&mut veil_total),
            },
            white: spread(&mut s.lw),
            black: spread(&mut s.lb),
            contrast: spread(&mut s.contrast),
        }),
        ..field
    }
}

struct Sample {
    strips: f64,
    walls_veil: f64,
    ambient_veil: f64,
    e_direct: f64,
    e_walls: f64,
    lw: f64,
    lb: f64,
    contrast: f64,
}

/// The image cells' values, one entry per cell that sees the pattern.
#[derive(Default)]
struct Samples {
    strips: Vec<f64>,
    walls_veil: Vec<f64>,
    ambient_veil: Vec<f64>,
    e_direct: Vec<f64>,
    e_walls: Vec<f64>,
    lw: Vec<f64>,
    lb: Vec<f64>,
    contrast: Vec<f64>,
}

impl Samples {
    fn push(&mut self, s: Sample) {
        self.strips.push(s.strips);
        self.walls_veil.push(s.walls_veil);
        self.ambient_veil.push(s.ambient_veil);
        self.e_direct.push(s.e_direct);
        self.e_walls.push(s.e_walls);
        self.lw.push(s.lw);
        self.lb.push(s.lb);
        self.contrast.push(s.contrast);
    }
}

/// The light field of a scene at a pose: what it took and left out, and every view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightFieldReport {
    /// The enclosure whose walls are counted, if any.
    pub enclosure: Option<String>,
    /// The lights not taken in full.
    pub left_out: LeftOut,
    /// Each camera on each planar target, in scene order.
    pub views: Vec<LightField>,
}

/// The light field of every camera on every planar target of `scene` (projection frames;
/// `models` its cameras' built models), every frame at the pose `world_se3_frame` gives, with the
/// walls of `cell` when given (module docs).
///
/// # Errors
///
/// [`Error::InvalidInput`] for a camera, target or light without a pose.
pub fn views(
    scene: &SceneSpec,
    models: &[CameraModel],
    world_se3_frame: &dyn Fn(&str) -> Option<Isometry3<f64>>,
    cell: Option<&CellLight>,
    options: &Options,
) -> Result<LightFieldReport> {
    let pose = |id: &str| {
        world_se3_frame(id).ok_or_else(|| Error::InvalidInput(format!("frame `{id}` has no pose")))
    };
    let emitters = emitters(scene, world_se3_frame)?;
    let ambient = ambient_radiance(scene, &mirror::Options::default());
    let mut out = Vec::new();
    for target in &scene.targets {
        let world_se3_target = pose(&target.id)?;
        let Some(pattern) = pattern(&target.geometry, world_se3_target) else {
            continue;
        };
        let walls = cell.map(|c| {
            WallLight::new(
                c,
                world_se3_target,
                pattern.rect_m,
                options.lattice as usize,
            )
        });
        let light = Light {
            emitters: &emitters,
            walls: walls.as_ref(),
            ambient,
        };
        let print = print(target.surface.as_ref());
        for (k, camera) in scene.cameras.iter().enumerate() {
            let camera = Camera {
                id: &camera.id,
                model: &models[k],
                resolution: camera.resolution,
                world_se3_camera: pose(&camera.id)?,
            };
            out.push(view(
                &camera,
                (&target.id, &pattern),
                &print,
                &light,
                options,
            ));
        }
    }
    Ok(LightFieldReport {
        enclosure: cell.map(|c| c.enclosure.clone()),
        left_out: left_out(scene, cell),
        views: out,
    })
}
