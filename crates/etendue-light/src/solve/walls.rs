//! The walls of an enclosure, solved: the box radiosity with what stands in it, and the walls'
//! radiance made smooth.
//!
//! - **What stands in the box.** The radiosity has one reflectance per face and nothing inside.
//!   A dark disc on the floor, a housing, a robot and a stand take light from every bounce; they
//!   enter through the box's power balance. With `A = Σ A_k (1 − ρ_k) + Σ_discs A_d (ρ_floor −
//!   ρ_d)` the extra absorption, every face's reflectance is scaled by `s = 1 − A / Σ_faces A_i
//!   ρ_i`, which gives the box the absorption it has with them (the integrating-sphere argument:
//!   each absorber sees the walls' mean irradiance). The walls' true radiance is the solve's over
//!   `s`.
//! - **Smooth radiance.** A patch has one radiance, which steps from patch to patch; the mirror
//!   image of a wall in a cover needs it smooth. Each face's irradiance is gathered at its patch
//!   centres and interpolated.
//! - **Annuli** light the walls once, through that gather, and are not bounced further: the
//!   radiosity takes rectangles only.

use std::f64::consts::PI;

use etendue_core::radiometry::mirror::EmitterShape;
use etendue_core::radiometry::radiosity::{BoxCavity, Face, Radiosity, RectEmitter, Seen, solve};
use nalgebra::{Isometry3, Point3, Vector3};
use rayon::prelude::*;

use crate::cell::{Cell, Enclosure};
use crate::error::{Error, Result};
use crate::source;

/// The irradiance over one face, at its patch centres.
struct FaceMap {
    /// Patches along the face's two axes.
    n: [usize; 2],
    /// The face's range along them (box frame).
    lo: [f64; 2],
    hi: [f64; 2],
    /// Total irradiance at each patch centre, the first axis fastest.
    h: Vec<f64>,
    /// Its own reflectance (0 for an open face).
    rho: f64,
}

impl FaceMap {
    fn at(&self, [u, v]: [f64; 2]) -> f64 {
        let grid = |x: f64, k: usize| {
            let step = (self.hi[k] - self.lo[k]) / self.n[k] as f64;
            ((x - self.lo[k]) / step - 0.5).clamp(0.0, (self.n[k] - 1) as f64)
        };
        let (gu, gv) = (grid(u, 0), grid(v, 1));
        let (iu, iv) = (
            (gu as usize).min(self.n[0].saturating_sub(2)),
            (gv as usize).min(self.n[1].saturating_sub(2)),
        );
        let (fu, fv) = (gu - iu as f64, gv - iv as f64);
        let e =
            |i: usize, j: usize| self.h[j.min(self.n[1] - 1) * self.n[0] + i.min(self.n[0] - 1)];
        (e(iu, iv) * (1.0 - fu) + e(iu + 1, iv) * fu) * (1.0 - fv)
            + (e(iu, iv + 1) * (1.0 - fu) + e(iu + 1, iv + 1) * fu) * fv
    }

    fn radiance(&self, at: [f64; 2]) -> f64 {
        self.rho * self.at(at) / PI
    }
}

/// The solved box.
pub(super) struct Walls {
    world_se3_box: Isometry3<f64>,
    size: [f64; 3],
    radiosity: Radiosity,
    /// `s` of the module docs.
    scale: f64,
    maps: Vec<FaceMap>,
}

fn inward(face: Face) -> Vector3<f64> {
    let mut n = Vector3::zeros();
    n[face.axis()] = if face.is_max() { -1.0 } else { 1.0 };
    n
}

fn within([sx, sy, sz]: [f64; 3], q: &Point3<f64>) -> bool {
    q.x.abs() <= 0.5 * sx && q.y.abs() <= 0.5 * sy && (0.0..=sz).contains(&q.z)
}

/// `s` of the module docs: the factor on every face's reflectance that stands for what is in the
/// box.
fn absorption_scale(cell: &Cell, enclosure: &Enclosure) -> f64 {
    let rho = enclosure.cavity.reflectance;
    let [sx, sy, sz] = enclosure.cavity.size_m;
    let areas = [sy * sz, sy * sz, sx * sz, sx * sz, sx * sy, sx * sy];
    let reflected: f64 = areas
        .iter()
        .zip(&rho)
        .map(|(a, r)| a * r.unwrap_or(0.0))
        .sum();
    if reflected <= 0.0 {
        return 1.0;
    }
    let floor = rho[Face::Floor.index()].unwrap_or(0.0);
    let to_box = enclosure.world_se3_box.inverse();
    let absorbed: f64 = cell
        .absorbers
        .iter()
        .map(|a| a.area_m2 * (1.0 - a.reflectance))
        .chain(
            cell.discs
                .iter()
                .filter(|d| within(enclosure.cavity.size_m, &(to_box * d.centre)))
                .map(|d| PI * d.radius_m * d.radius_m * (floor - d.reflectance)),
        )
        .sum();
    let brightest = rho.iter().flatten().fold(0.0_f64, |a, b| a.max(*b));
    (1.0 - absorbed / reflected).clamp(0.05, 0.999 / brightest)
}

impl Walls {
    /// Solve `enclosure` of `cell` with `divisions` patches along its longest side.
    pub(super) fn new(cell: &Cell, enclosure: &Enclosure, divisions: usize) -> Result<Self> {
        let world_se3_box = enclosure.world_se3_box;
        let to_box = world_se3_box.inverse();
        let size = enclosure.cavity.size_m;
        let scale = absorption_scale(cell, enclosure);
        let cavity = BoxCavity::new(
            size,
            enclosure.cavity.reflectance.map(|r| r.map(|r| r * scale)),
        );
        let strips: Vec<RectEmitter> = cell
            .lights
            .iter()
            .filter_map(|l| match l.emitter.shape {
                EmitterShape::Rectangle { size_m } => Some(RectEmitter::of_power(
                    to_box * l.emitter.world_se3_light,
                    size_m,
                    l.emitter.radiance * PI * size_m[0] * size_m[1],
                )),
                _ => None,
            })
            .collect();
        let longest = size.iter().copied().fold(0.0, f64::max);
        let n = size.map(|len| ((divisions as f64 * len / longest).round() as usize).max(2));
        let radiosity = solve(&cavity, &strips, n).map_err(|e| Error::Light(e.to_string()))?;
        let maps = Face::ALL
            .into_iter()
            .map(|face| {
                let [a, b] = face.in_plane();
                let lo_of = |k: usize| if k == 2 { 0.0 } else { -0.5 * size[k] };
                let (lo, n) = ([lo_of(a), lo_of(b)], [n[a], n[b]]);
                let rho = enclosure.cavity.reflectance[face.index()].unwrap_or(0.0);
                let normal_box = inward(face);
                let normal = world_se3_box.rotation * normal_box;
                let h = if rho > 0.0 {
                    (0..n[0] * n[1])
                        .into_par_iter()
                        .map(|k| {
                            let q = radiosity.centre(radiosity.index(face, k % n[0], k / n[0]));
                            let p = world_se3_box * q;
                            radiosity.irradiance_on(face, &q, &normal_box).walls / scale
                                + direct(cell, &p, &normal)
                        })
                        .collect()
                } else {
                    vec![0.0; n[0] * n[1]]
                };
                FaceMap {
                    n,
                    lo,
                    hi: [lo[0] + size[a], lo[1] + size[b]],
                    h,
                    rho,
                }
            })
            .collect();
        Ok(Self {
            world_se3_box,
            size,
            radiosity,
            scale,
            maps,
        })
    }

    /// The walls' irradiance at `p` on an element of unit `normal`; 0 outside the box.
    pub(super) fn irradiance(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
        let q = self.world_se3_box.inverse_transform_point(p);
        if !within(self.size, &q) {
            return 0.0;
        }
        let n = self.world_se3_box.inverse_transform_vector(normal);
        self.radiosity.irradiance(&q, &n).walls / self.scale
    }

    /// For a disc centred at `centre`, facing up: the walls' irradiance there, and the radiance
    /// of the floor behind it. Zeros outside the box.
    pub(super) fn at_disc(&self, centre: &Point3<f64>, up: &Vector3<f64>) -> (f64, f64) {
        let q = self.world_se3_box.inverse_transform_point(centre);
        if !within(self.size, &q) {
            return (0.0, 0.0);
        }
        let n = self.world_se3_box.inverse_transform_vector(up);
        let gathered = if q.z <= 1e-3 {
            self.radiosity.irradiance_on(Face::Floor, &q, &n)
        } else {
            self.radiosity.irradiance(&q, &n)
        };
        let floor = self.maps[Face::Floor.index()].radiance([q.x, q.y]);
        (gathered.walls / self.scale, floor)
    }

    /// The wall a ray from `p` along unit `dir` meets: its distance and its radiance there.
    pub(super) fn seen(&self, p: &Point3<f64>, dir: &Vector3<f64>) -> Option<(f64, f64)> {
        let q = self.world_se3_box.inverse_transform_point(p);
        let d = self.world_se3_box.inverse_transform_vector(dir);
        if !within(self.size, &q) {
            return None;
        }
        let Some(Seen::Wall { patch, .. }) = self.radiosity.seen(&q, &d) else {
            return None;
        };
        let face = self.radiosity.patch(patch).face;
        let axis = face.axis();
        let plane = match (face.is_max(), axis) {
            (true, 2) => self.size[2],
            (false, 2) => 0.0,
            (true, _) => 0.5 * self.size[axis],
            (false, _) => -0.5 * self.size[axis],
        };
        if d[axis].abs() <= 1e-12 {
            return None;
        }
        let t = (plane - q[axis]) / d[axis];
        let hit = q + d * t;
        let [a, b] = face.in_plane();
        (t > 0.0).then(|| (t, self.maps[face.index()].radiance([hit[a], hit[b]])))
    }

    /// The walls' mean radiance, W/(m²·sr).
    #[cfg(test)]
    pub(super) fn mean_radiance(&self) -> f64 {
        self.radiosity.mean_radiance() / self.scale
    }
}

/// The lights' direct irradiance on an element at `p` with unit `normal`.
pub(super) fn direct(cell: &Cell, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
    cell.lights
        .iter()
        .map(|l| source::irradiance(&l.emitter, p, normal))
        .sum()
}
