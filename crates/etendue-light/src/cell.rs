//! What stands around a station and lights it, as the light model takes it: a box, horizontal
//! discs (a housing's top, a dark disc on the floor), lumped absorbers (a robot, a stand) and
//! flat lights.

use etendue_core::radiometry::mirror::Emitter;
use etendue_core::radiometry::radiosity::BoxCavity;
use nalgebra::{Isometry3, Point3};

/// The light model's cell, in the world frame.
#[derive(Debug, Clone, Default)]
pub struct Cell {
    /// The box around it; none: an open room that returns nothing.
    pub enclosure: Option<Enclosure>,
    /// Horizontal matte discs facing up.
    pub discs: Vec<Disc>,
    /// What else stands in the box and takes light.
    pub absorbers: Vec<Absorber>,
    /// The lights.
    pub lights: Vec<Light>,
    /// A uniform radiance around the cell, W/(m²·sr) (an open room's; none inside a box).
    pub ambient: f64,
}

/// A box of matte faces.
#[derive(Debug, Clone)]
pub struct Enclosure {
    /// Its frame: the centre of the floor's inner surface, +Z to the ceiling.
    pub world_se3_box: Isometry3<f64>,
    /// Its size and its faces' reflectances.
    pub cavity: BoxCavity,
}

/// A horizontal matte disc facing up.
#[derive(Debug, Clone)]
pub struct Disc {
    /// Its centre.
    pub centre: Point3<f64>,
    /// Its radius, metres.
    pub radius_m: f64,
    /// Its diffuse reflectance.
    pub reflectance: f64,
}

/// Surfaces that take light from the walls and return `reflectance` of it, placed nowhere in
/// particular.
#[derive(Debug, Clone)]
pub struct Absorber {
    /// Its area, m².
    pub area_m2: f64,
    /// Its diffuse reflectance.
    pub reflectance: f64,
}

/// A flat light.
#[derive(Debug, Clone)]
pub struct Light {
    /// Its id in the scene.
    pub id: String,
    /// Its radiant power, W.
    pub power_w: f64,
    /// Its pose, shape and radiance as the sensor weighs its colour.
    pub emitter: Emitter,
}

impl Cell {
    /// The lights' radiant power, W.
    #[must_use]
    pub fn radiant_power_w(&self) -> f64 {
        self.lights.iter().map(|l| l.power_w).sum()
    }
}
