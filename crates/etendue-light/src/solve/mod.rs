//! A cell's light, solved once per set-up and then read per point and per ray in microseconds:
//! the walls ([`walls`]), and the discs that lie in them, each lit by the walls and the lights,
//! hiding what is behind it and shaded by the target above it.

mod walls;

#[cfg(test)]
mod tests;

use std::f64::consts::PI;

use etendue_core::radiometry::annulus::disc_irradiance_at;
use nalgebra::{Point3, Vector3};

use crate::cell::{Cell, Light};
use crate::error::Result;
use crate::source;
use walls::{Walls, direct};

/// Patches along the longest side of an enclosure, for a score.
pub const FINE: usize = 16;

/// Patches along the longest side of an enclosure, inside a search.
pub const COARSE: usize = 8;

/// What a ray meets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seen {
    /// Nothing that returns light, or the room's ambient light.
    Nothing,
    /// A light: a mirrored one is glare.
    Light,
    /// A wall.
    Wall,
    /// A disc.
    Disc,
}

struct SolvedDisc {
    centre: Point3<f64>,
    radius: f64,
    rho: f64,
    /// The walls' irradiance at its centre; the lights' is evaluated per point.
    walls_h: f64,
    /// Its mean radiance, and that of what it hides.
    radiance: f64,
    behind: f64,
    /// The disc it lies on, if any.
    support: Option<usize>,
}

/// A solved cell.
pub struct SolvedCell {
    cell: Cell,
    walls: Option<Walls>,
    discs: Vec<SolvedDisc>,
}

impl SolvedCell {
    /// Solve `cell`, its enclosure cut into `divisions` patches along its longest side.
    ///
    /// # Errors
    ///
    /// [`crate::Error::Light`] for a box or a light the radiosity refuses.
    pub fn new(cell: &Cell, divisions: usize) -> Result<Self> {
        let walls = cell
            .enclosure
            .as_ref()
            .map(|e| Walls::new(cell, e, divisions))
            .transpose()?;
        let up = Vector3::z();
        let mut discs: Vec<SolvedDisc> = cell
            .discs
            .iter()
            .map(|d| {
                let (walls_h, behind) = walls
                    .as_ref()
                    .map_or((0.0, 0.0), |w| w.at_disc(&d.centre, &up));
                let h = walls_h + direct(cell, &d.centre, &up);
                SolvedDisc {
                    centre: d.centre,
                    radius: d.radius_m,
                    rho: d.reflectance,
                    walls_h,
                    radiance: d.reflectance * h / PI,
                    behind,
                    support: None,
                }
            })
            .collect();
        // A disc on another hides that one, not the floor.
        for i in 0..discs.len() {
            let c = discs[i].centre;
            let support = (0..discs.len())
                .filter(|&j| {
                    let d = &discs[j];
                    j != i && d.centre.z < c.z - 1e-4 && (c.xy() - d.centre.xy()).norm() <= d.radius
                })
                .max_by(|&a, &b| discs[a].centre.z.total_cmp(&discs[b].centre.z));
            if let Some(j) = support {
                discs[i].behind = discs[j].radiance;
                discs[i].support = Some(j);
            }
        }
        Ok(Self {
            cell: cell.clone(),
            walls,
            discs,
        })
    }

    /// The cell's lights.
    pub(crate) fn lights(&self) -> &[Light] {
        &self.cell.lights
    }

    /// The lights' direct irradiance on an element at `p` with unit `normal`.
    pub(crate) fn direct(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
        direct(&self.cell, p, normal) + PI * self.cell.ambient
    }

    /// The irradiance the walls and the discs return to an element at `p` with unit `normal`,
    /// each disc's light from the walls scaled by `shade` ([`Self::disc_shading`]).
    pub(crate) fn returned(&self, p: &Point3<f64>, normal: &Vector3<f64>, shade: &[f64]) -> f64 {
        let mut e = self.walls.as_ref().map_or(0.0, |w| w.irradiance(p, normal));
        for (i, d) in self.discs.iter().enumerate() {
            let contrast = d.radiance * shade[i] - d.behind;
            e += disc_irradiance_at(contrast, d.radius, &Point3::from(p - d.centre), normal);
            // What the discs lying on it hide of it from `p`: each one's shadow, cast from `p`
            // onto this disc's plane, by the share of it that falls on the disc.
            for u in self.discs.iter().filter(|u| u.support == Some(i)) {
                let (hp, hu) = (p.z - d.centre.z, u.centre.z - d.centre.z);
                if hp <= hu {
                    continue;
                }
                let k = hp / (hp - hu);
                let shadow_r = u.radius * k;
                let shadow_c = p + (u.centre - p) * k;
                let dist = (shadow_c.xy() - d.centre.xy()).norm();
                let share = ((d.radius + shadow_r - dist) / (2.0 * shadow_r)).clamp(0.0, 1.0);
                if share > 0.0 {
                    let rel = Point3::new(p.x - shadow_c.x, p.y - shadow_c.y, hp);
                    e -= share * disc_irradiance_at(contrast, shadow_r, &rel, normal);
                }
            }
        }
        e
    }

    /// The share of each disc's light from the walls that an opaque, dark `polygon` (the target
    /// above it) leaves it.
    pub(crate) fn disc_shading(&self, polygon: &[Point3<f64>]) -> Vec<f64> {
        self.discs
            .iter()
            .map(|d| 1.0 - view_factor(&d.centre, &Vector3::z(), polygon).min(1.0))
            .collect()
    }

    /// What a ray from `p` along unit `dir` sees: its radiance and what it is.
    pub(crate) fn seen(&self, p: &Point3<f64>, dir: &Vector3<f64>, shade: &[f64]) -> (f64, Seen) {
        let mut best = (f64::INFINITY, self.cell.ambient, Seen::Nothing);
        for l in &self.cell.lights {
            if let Some((t, radiance)) = source::hit(&l.emitter, p, dir)
                && t < best.0
            {
                best = (t, radiance, Seen::Light);
            }
        }
        for (d, k) in self.discs.iter().zip(shade) {
            if dir.z < 0.0 && p.z > d.centre.z {
                let t = (d.centre.z - p.z) / dir.z;
                let hit = p + dir * t;
                if t < best.0 && (hit.xy() - d.centre.xy()).norm_squared() <= d.radius * d.radius {
                    let h = d.walls_h * k + direct(&self.cell, &hit, &Vector3::z());
                    best = (t, d.rho * h / PI, Seen::Disc);
                }
            }
        }
        if let Some((t, radiance)) = self.walls.as_ref().and_then(|w| w.seen(p, dir))
            && t < best.0
        {
            best = (t, radiance, Seen::Wall);
        }
        (best.1, best.2)
    }
}

/// The view factor from an element at `p` with unit `normal` to a planar `polygon` (the contour
/// integral, exact for a polygon wholly in front of the element; vertices behind its plane are
/// pulled onto it).
fn view_factor(p: &Point3<f64>, normal: &Vector3<f64>, polygon: &[Point3<f64>]) -> f64 {
    let rel: Vec<Vector3<f64>> = polygon
        .iter()
        .map(|v| {
            let r = v - p;
            let h = r.dot(normal);
            if h < 1e-9 { r + normal * (1e-9 - h) } else { r }
        })
        .collect();
    let mut sum = 0.0;
    for (i, a) in rel.iter().enumerate() {
        let b = rel[(i + 1) % rel.len()];
        let c = a.cross(&b);
        let norm = c.norm();
        if norm > 0.0 {
            sum += normal.dot(&c) / norm * libm::atan2(norm, a.dot(&b));
        }
    }
    (sum / (2.0 * PI)).abs()
}
