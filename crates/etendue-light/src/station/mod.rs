//! A scene, its baked captures and its photometric document, as the predictor takes them.

mod camera;
mod kit;
mod target;

use std::collections::BTreeMap;

use etendue_core::radiometry::mirror::Emitter;
use etendue_scene::{BakedScenario, FrameRef, LightSpec, OpticsSpec, SceneSpec};
use etendue_synth::photometry::Photometric;
use etendue_synth::ringgrid::TargetPrints;
use nalgebra::{Isometry3, Point3};

use crate::cell::{Cell, Enclosure, Light};
use crate::error::{Error, Result};
use crate::mesh::MeshPiece;

pub use camera::StationCamera;
pub use target::RingTarget;

/// What the caller reads of the scene's meshes.
#[derive(Debug, Clone, Default)]
pub struct Meshes {
    /// Each part's connected pieces, in its frame ([`crate::mesh_pieces`]).
    pub parts: BTreeMap<String, Vec<MeshPiece>>,
    /// Each robot's surface area, m².
    pub robots: BTreeMap<String, f64>,
}

/// What a station is made from.
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    /// The scene, its cameras in their projection frames (`etendue_core::from_scene::resolve`).
    pub scene: &'a SceneSpec,
    /// Its scenario, baked.
    pub baked: &'a BakedScenario,
    /// The sensor, the exposure and the blur.
    pub photometric: &'a Photometric,
    /// The scene's cameras' optics, by id.
    pub optics: &'a BTreeMap<String, OpticsSpec>,
    /// The ring grids' prints, by target id.
    pub prints: &'a TargetPrints,
    /// The parts and robots.
    pub meshes: &'a Meshes,
}

/// One capture: where the target and each camera are.
#[derive(Debug, Clone)]
pub struct Capture {
    /// Its id in the scenario.
    pub id: String,
    /// The target's pose.
    pub world_se3_target: Isometry3<f64>,
    /// Each camera's projection frame, in [`Station::cameras`]' order.
    pub world_se3_cameras: Vec<Isometry3<f64>>,
    /// The robots' link origins, in chain order, robot by robot.
    pub links: Vec<Vec<Point3<f64>>>,
}

/// A station the predictor can score.
#[derive(Debug, Clone)]
pub struct Station {
    /// Its cameras.
    pub cameras: Vec<StationCamera>,
    /// Its ring grid.
    pub target: RingTarget,
    /// Its captures.
    pub captures: Vec<Capture>,
    /// What lights it and stands around it: once, or per capture when any of it moves.
    pub(crate) cells: Vec<Cell>,
    /// The scene's lights as they stand at the first capture, in the world.
    pub(crate) lights: Vec<LightSpec>,
    rgb_weights: [f64; 3],
    /// What the prediction leaves out or approximates, in sentences.
    pub notes: Vec<String>,
}

fn weight(color: [f64; 3], weights: [f64; 3]) -> f64 {
    color.iter().zip(&weights).map(|(c, w)| c * w).sum()
}

/// `light` at `pose` as the model takes it; `None` for a shape it does not take.
fn flat_light(light: &LightSpec, pose: Isometry3<f64>, weights: [f64; 3]) -> Option<Light> {
    let emitter = etendue_synth::glare::emitter(light, pose)?;
    Some(Light {
        id: light.id.clone(),
        power_w: light.power_w,
        emitter: Emitter::new(
            emitter.world_se3_light,
            emitter.radiance * weight(light.color, weights),
            emitter.shape,
        ),
    })
}

impl Station {
    /// The station of `inputs`, looking at its first coded ring grid.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`], naming what the cell lacks: a coded ring grid, a capture, a
    /// camera's optics or a sensor's data.
    pub fn new(inputs: &Inputs<'_>) -> Result<Self> {
        let Inputs {
            scene,
            baked,
            photometric,
            ..
        } = *inputs;
        let (spec, print) = scene
            .targets
            .iter()
            .find_map(|t| Some((t, inputs.prints.get(&t.id).filter(|p| p.coded)?)))
            .ok_or_else(|| {
                Error::Unsupported(
                    "the prediction covers coded ring grids only, and this cell has none".into(),
                )
            })?;
        if scene.lights.iter().any(|l| l.film.is_some())
            || scene.cameras.iter().any(|c| c.film.is_some())
        {
            return Err(Error::Unsupported(
                "the prediction does not cover polarising films yet; render the pose to see them"
                    .into(),
            ));
        }
        let target = RingTarget::new(spec, print)?;
        let mut notes = Vec::new();
        if scene.targets.len() > 1 {
            notes.push(format!("only target `{}` is scored", target.id));
        }
        if target::has_matte_cover(spec) {
            notes.push("the target's cover is taken as clear".into());
        }
        let cameras = scene
            .cameras
            .iter()
            .map(|c| {
                let optics = inputs
                    .optics
                    .get(&c.id)
                    .or_else(|| photometric.optics.get(&c.id))
                    .ok_or_else(|| {
                        Error::Unsupported(format!(
                            "camera `{}` has no lens: give it optics to predict its images",
                            c.id
                        ))
                    })?;
                StationCamera::new(c, optics, photometric)
            })
            .collect::<Result<Vec<_>>>()?;
        if cameras.is_empty() {
            return Err(Error::Unsupported("the cell has no cameras".into()));
        }
        let sharp: Vec<&str> = cameras
            .iter()
            .filter(|c| !c.is_blurred())
            .map(|c| c.id.as_str())
            .collect();
        if !sharp.is_empty() {
            notes.push(format!(
                "no lens blur is set for {}: the prediction takes sharp images, as a render does",
                sharp.join(", ")
            ));
        }
        let mut captures = Vec::new();
        let mut lights = Vec::new();
        let mut cells: Vec<Cell> = Vec::new();
        for sample in &baked.samples {
            let Some(event) = &sample.capture else {
                continue;
            };
            let at = |id: &str| {
                let k = baked.frames.iter().position(|f| f == id)?;
                sample.world_se3_frame.get(k).copied()
            };
            let need =
                |id: &str| at(id).ok_or_else(|| Error::Unsupported(format!("`{id}` has no pose")));
            let world_se3_cameras = cameras
                .iter()
                .map(|c| need(&c.id))
                .collect::<Result<Vec<_>>>()?;
            let height = world_se3_cameras
                .iter()
                .map(|p| p.translation.z)
                .sum::<f64>()
                / cameras.len() as f64;
            let first = cells.is_empty();
            let (cell, left_out) = cell_at(inputs, &at, height)?;
            if first {
                notes.extend(left_out);
                lights = scene
                    .lights
                    .iter()
                    .filter_map(|l| {
                        Some(LightSpec {
                            parent: FrameRef::world(),
                            parent_se3_self: at(&l.id)?,
                            ..l.clone()
                        })
                    })
                    .collect();
            }
            cells.push(cell);
            captures.push(Capture {
                id: event.id.clone(),
                world_se3_target: need(&target.id)?,
                world_se3_cameras,
                links: links(scene, baked, &sample.world_se3_frame),
            });
        }
        if captures.is_empty() {
            return Err(Error::Unsupported("the scenario has no captures".into()));
        }
        let still = |a: &Cell, b: &Cell| {
            let close = |p: &Isometry3<f64>, q: &Isometry3<f64>| {
                (p.to_homogeneous() - q.to_homogeneous()).amax() < 1e-9
            };
            a.lights
                .iter()
                .zip(&b.lights)
                .all(|(a, b)| close(&a.emitter.world_se3_light, &b.emitter.world_se3_light))
                && a.discs
                    .iter()
                    .zip(&b.discs)
                    .all(|(a, b)| (a.centre - b.centre).norm() < 1e-9)
                && a.discs.len() == b.discs.len()
                && match (&a.enclosure, &b.enclosure) {
                    (Some(a), Some(b)) => close(&a.world_se3_box, &b.world_se3_box),
                    _ => true,
                }
        };
        if cells.iter().all(|c| still(&cells[0], c)) {
            cells.truncate(1);
        }
        Ok(Self {
            cameras,
            target,
            captures,
            cells,
            lights,
            rgb_weights: photometric.rgb_weights,
            notes,
        })
    }

    /// What stands around it, lit by `lights` alone, which stand still.
    pub(crate) fn cells_lit_by(&self, lights: &[LightSpec]) -> Vec<Cell> {
        let lights: Vec<Light> = lights
            .iter()
            .filter_map(|l| flat_light(l, l.parent_se3_self, self.rgb_weights))
            .collect();
        self.cells
            .iter()
            .map(|c| Cell {
                lights: lights.clone(),
                ..c.clone()
            })
            .collect()
    }

    /// The target's corners and centre at every capture, in the world.
    pub(crate) fn target_points(&self) -> Vec<Point3<f64>> {
        self.captures
            .iter()
            .flat_map(|c| {
                let [a, b, d, e] = self.target.plate(&c.world_se3_target);
                [a, b, d, e, nalgebra::center(&a, &d)]
            })
            .collect()
    }

    /// What lights it and stands around it, at its first capture.
    #[must_use]
    pub fn cell(&self) -> &Cell {
        &self.cells[0]
    }
}

/// The cell at a sample, `at` giving each frame's pose, and what it leaves out.
fn cell_at(
    inputs: &Inputs<'_>,
    at: &dyn Fn(&str) -> Option<Isometry3<f64>>,
    cameras_z: f64,
) -> Result<(Cell, Vec<String>)> {
    let scene = inputs.scene;
    let weights = inputs.photometric.rgb_weights;
    let mut notes = Vec::new();
    let mut cell = Cell::default();
    for light in &scene.lights {
        let pose = at(&light.id)
            .ok_or_else(|| Error::Unsupported(format!("`{}` has no pose", light.id)))?;
        match flat_light(light, pose, weights) {
            Some(l) => cell.lights.push(l),
            None if light.power_w > 0.0 => notes.push(format!(
                "light `{}` is not counted: only rings and rectangles are",
                light.id
            )),
            None => {}
        }
    }
    if let Some(e) = scene.enclosures.first() {
        cell.enclosure = Some(Enclosure {
            world_se3_box: at(&e.id)
                .ok_or_else(|| Error::Unsupported(format!("`{}` has no pose", e.id)))?,
            cavity: etendue_synth::cell::cavity(e),
        });
        notes.extend(kit::add(&mut cell, scene, inputs.meshes, at, cameras_z));
        if scene.enclosures.len() > 1 {
            notes.push(format!("only enclosure `{}` is counted", e.id));
        }
        if scene.ambient.is_some_and(|a| a.radiance > 0.0) {
            notes.push("the ambient light is not counted inside an enclosure".into());
        }
    } else if let Some(a) = scene.ambient {
        cell.ambient = a.radiance * weight(a.color, weights);
    }
    Ok((cell, notes))
}

/// The origins of each robot's links at a sample, in the frames' (chain) order.
fn links(
    scene: &SceneSpec,
    baked: &BakedScenario,
    world_se3_frame: &[Isometry3<f64>],
) -> Vec<Vec<Point3<f64>>> {
    scene
        .robots
        .iter()
        .map(|r| {
            let prefix = format!("{}/", r.id);
            baked
                .frames
                .iter()
                .zip(world_se3_frame)
                .filter(|(f, _)| f.starts_with(&prefix))
                .map(|(_, p)| Point3::from(p.translation.vector))
                .collect()
        })
        .collect()
}
