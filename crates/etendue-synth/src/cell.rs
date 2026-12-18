//! A scene's enclosure as the radiosity model of `etendue_core::radiometry::radiosity` (P28): the
//! box and the strips that light it, and their solve.
//!
//! The model takes the enclosure's walls and every `area` light of the scene, expressed in the
//! enclosure's frame at the poses given. It leaves out what the radiosity of a box cannot hold,
//! and says which: the lights of other shapes ([`CellLight::left_out`]), and everything that
//! stands in the cell (the robot, the rig, the targets), which a render takes into account.
//! A strip's colour is not applied: the radiances are those of its `power_w`, to be scaled by a
//! channel's `color`.

use etendue_core::radiometry::radiosity::{BoxCavity, Radiosity, RectEmitter, solve};
use etendue_scene::{EnclosureSpec, LightShape, LightSpec, SceneSpec};
use nalgebra::Isometry3;

use crate::{Error, Result};

/// The enclosure's box: its faces in `etendue_scene::ENCLOSURE_FACES`' order, which is
/// `radiosity::Face::ALL`'s.
#[must_use]
pub fn cavity(enclosure: &EnclosureSpec) -> BoxCavity {
    BoxCavity {
        size_m: enclosure.size_m,
        reflectance: enclosure.face_reflectances(),
    }
}

/// An `area` light as a strip of the cell at `cell_se3_light`: a one-sided Lambertian rectangle
/// that emits its `power_w`. `None` for another shape.
#[must_use]
pub fn strip(light: &LightSpec, cell_se3_light: Isometry3<f64>) -> Option<RectEmitter> {
    match light.shape {
        LightShape::Area { size_m } => {
            Some(RectEmitter::of_power(cell_se3_light, size_m, light.power_w))
        }
        _ => None,
    }
}

/// The solved light of a cell.
#[derive(Clone, Debug)]
pub struct CellLight {
    /// The enclosure's pose it was solved at: points and directions given to
    /// [`CellLight::radiosity`] are in the enclosure's frame, `world_se3_cell⁻¹ · world`.
    pub world_se3_cell: Isometry3<f64>,
    /// The ids of the strips, in the order of the solve's emitters.
    pub strips: Vec<String>,
    /// The ids of the lights the model does not take (not `area` lights).
    pub left_out: Vec<String>,
    /// The solution.
    pub radiosity: Radiosity,
}

/// Solve enclosure `id` of `scene` with every axis cut into `divisions` patches;
/// `world_se3_frame` gives the world pose of the enclosure and of each light (their frames, by
/// id).
///
/// # Errors
///
/// [`Error::InvalidInput`] for an unknown enclosure, a frame without a pose, or a box the solver
/// refuses.
pub fn solve_cell(
    scene: &SceneSpec,
    id: &str,
    world_se3_frame: impl Fn(&str) -> Option<Isometry3<f64>>,
    divisions: [usize; 3],
) -> Result<CellLight> {
    let enclosure = scene
        .enclosures
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| Error::InvalidInput(format!("no enclosure `{id}`")))?;
    let pose = |frame: &str| {
        world_se3_frame(frame)
            .ok_or_else(|| Error::InvalidInput(format!("frame `{frame}` has no pose")))
    };
    let world_se3_cell = pose(id)?;
    let (mut strips, mut emitters, mut left_out) = (Vec::new(), Vec::new(), Vec::new());
    for light in &scene.lights {
        match strip(light, world_se3_cell.inv_mul(&pose(&light.id)?)) {
            Some(emitter) => {
                strips.push(light.id.clone());
                emitters.push(emitter);
            }
            None => left_out.push(light.id.clone()),
        }
    }
    let radiosity = solve(&cavity(enclosure), &emitters, divisions)
        .map_err(|e| Error::InvalidInput(format!("enclosure `{id}`: {e}")))?;
    Ok(CellLight {
        world_se3_cell,
        strips,
        left_out,
        radiosity,
    })
}
