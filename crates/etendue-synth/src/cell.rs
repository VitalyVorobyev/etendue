//! A scene's enclosure as the radiosity model of `etendue_core::radiometry::radiosity` (P28): the
//! box and the strips that light it, and their solve.
//!
//! The model takes the enclosure's walls and every `area` light of the scene, expressed in the
//! enclosure's frame at the poses given. It leaves out what the radiosity of a box cannot hold,
//! and says which: the lights of other shapes ([`CellLight::left_out`]), and everything that
//! stands in the cell (the robot, the rig, the targets), which a render takes into account.
//! A strip's colour is not applied: the radiances are those of its `power_w`, to be scaled by a
//! channel's `color`.

use etendue_core::radiometry::radiosity::{
    BoxCavity, Face, Irradiance, Radiosity, RectEmitter, solve,
};
use etendue_scene::{EnclosureSpec, LightShape, LightSpec, SceneSpec};
use nalgebra::{Isometry3, Point3, Vector3};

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

/// What a cell's solve takes: the box and its strips in the box's frame, at the poses given. Two
/// equal set-ups solve to the same light, so a caller can keep a solve until its set-up changes.
#[derive(Clone, Debug, PartialEq)]
pub struct CellSetup {
    /// The enclosure's id.
    pub enclosure: String,
    /// The enclosure's pose (see [`CellLight::world_se3_cell`]).
    pub world_se3_cell: Isometry3<f64>,
    /// Its box.
    pub cavity: BoxCavity,
    /// The strips, in the box's frame.
    pub emitters: Vec<RectEmitter>,
    /// The ids of the strips, in the order of `emitters`.
    pub strips: Vec<String>,
    /// The ids of the lights the model does not take (not `area` lights).
    pub left_out: Vec<String>,
    /// Patches along each axis.
    pub divisions: [usize; 3],
}

/// The solved light of a cell.
#[derive(Clone, Debug)]
pub struct CellLight {
    /// The enclosure's id.
    pub enclosure: String,
    /// The enclosure's pose it was solved at: points and directions given to
    /// [`CellLight::radiosity`] are in the enclosure's frame, `world_se3_cell⁻¹ · world`.
    pub world_se3_cell: Isometry3<f64>,
    /// The ids of the strips, in the order of the solve's emitters.
    pub strips: Vec<String>,
    /// The ids of the lights the model does not take (not `area` lights).
    pub left_out: Vec<String>,
    /// The box it was solved for.
    pub cavity: BoxCavity,
    /// Patches along each axis.
    pub divisions: [usize; 3],
    /// The solution.
    pub radiosity: Radiosity,
}

/// A point this close to a wall's plane lies on it, metres.
pub const ON_WALL_M: f64 = 1e-9;

impl CellLight {
    /// Whether the point `p` of the enclosure's frame is inside the box (its walls included).
    #[must_use]
    pub fn contains(&self, p: &Point3<f64>) -> bool {
        let [sx, sy, sz] = self.cavity.size_m;
        p.x.abs() <= 0.5 * sx && p.y.abs() <= 0.5 * sy && (0.0..=sz).contains(&p.z)
    }

    /// The face whose plane the box-frame point `p` lies on (within [`ON_WALL_M`]).
    #[must_use]
    pub fn on_face(&self, p: &Point3<f64>) -> Option<Face> {
        let [sx, sy, sz] = self.cavity.size_m;
        let planes = [-0.5 * sx, 0.5 * sx, -0.5 * sy, 0.5 * sy, 0.0, sz];
        Face::ALL
            .into_iter()
            .find(|f| (p[f.axis()] - planes[f.index()]).abs() <= ON_WALL_M)
    }

    /// The irradiance of a surface element at the world point `p` of unit world `normal`: from
    /// the strips directly and from the walls (`Radiosity::irradiance`; on a wall's plane, a card
    /// lying on the floor, without that wall's own patches: `Radiosity::irradiance_on`). Nothing
    /// outside the box.
    #[must_use]
    pub fn irradiance(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> Irradiance {
        let to_cell = self.world_se3_cell.inverse();
        let q = to_cell * p;
        if !self.contains(&q) {
            return Irradiance {
                direct: 0.0,
                walls: 0.0,
            };
        }
        let n = to_cell.rotation * normal;
        match self.on_face(&q) {
            Some(face) => self.radiosity.irradiance_on(face, &q, &n),
            None => self.radiosity.irradiance(&q, &n),
        }
    }
}

/// The set-up of enclosure `id` of `scene` with every axis cut into `divisions` patches;
/// `world_se3_frame` gives the world pose of the enclosure and of each light (their frames, by
/// id).
///
/// # Errors
///
/// [`Error::InvalidInput`] for an unknown enclosure or a frame without a pose.
pub fn setup_cell(
    scene: &SceneSpec,
    id: &str,
    world_se3_frame: impl Fn(&str) -> Option<Isometry3<f64>>,
    divisions: [usize; 3],
) -> Result<CellSetup> {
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
    Ok(CellSetup {
        enclosure: id.to_owned(),
        world_se3_cell,
        cavity: cavity(enclosure),
        emitters,
        strips,
        left_out,
        divisions,
    })
}

impl CellSetup {
    /// Solve it.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a box the solver refuses.
    pub fn solve(&self) -> Result<CellLight> {
        let radiosity = solve(&self.cavity, &self.emitters, self.divisions)
            .map_err(|e| Error::InvalidInput(format!("enclosure `{}`: {e}", self.enclosure)))?;
        Ok(CellLight {
            enclosure: self.enclosure.clone(),
            world_se3_cell: self.world_se3_cell,
            strips: self.strips.clone(),
            left_out: self.left_out.clone(),
            cavity: self.cavity,
            divisions: self.divisions,
            radiosity,
        })
    }
}

/// Solve enclosure `id` of `scene` with every axis cut into `divisions` patches;
/// `world_se3_frame` gives the world pose of the enclosure and of each light (their frames, by
/// id): [`setup_cell`], then [`CellSetup::solve`].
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
    setup_cell(scene, id, world_se3_frame, divisions)?.solve()
}
