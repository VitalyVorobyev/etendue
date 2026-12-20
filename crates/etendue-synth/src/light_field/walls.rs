//! A solved cell's light on one target: the walls' irradiance over the target's pattern and the
//! wall radiance seen along a ray, as the glare criterion's [`Surround`].

use etendue_core::radiometry::mirror::Surround;
use etendue_core::radiometry::radiosity::Seen;
use nalgebra::{Isometry3, Point3, Vector3};

use crate::cell::CellLight;

/// The light a cell's walls put on a target at a pose: their irradiance on the target's plane
/// computed exactly on a lattice of `n × n` points over its pattern's rectangle (the corners
/// included) and interpolated bilinearly between, and the wall radiance a ray from the target
/// sees.
///
/// The walls' irradiance is smooth on the scale of a target (every wall is far from it compared
/// with its size), which is what lets a lattice stand for it; [`WallLight::at`] gives the exact
/// value at a point. A point outside the box takes nothing from the walls.
pub struct WallLight<'a> {
    cell: &'a CellLight,
    to_cell: Isometry3<f64>,
    world_se3_target: Isometry3<f64>,
    rect: [f64; 4],
    n: usize,
    /// Per lattice point, row by row (`y` then `x`): its world point and the walls' irradiance.
    nodes: Vec<(Point3<f64>, f64)>,
}

impl<'a> WallLight<'a> {
    /// The walls of `cell` on a target at `world_se3_target` whose pattern is `rect_m`
    /// (`[x0, y0, x1, y1]`, the target's frame, facing +Z), on an `n × n` lattice (at least 2).
    #[must_use]
    pub fn new(
        cell: &'a CellLight,
        world_se3_target: Isometry3<f64>,
        rect_m: [f64; 4],
        n: usize,
    ) -> Self {
        let n = n.max(2);
        let mut light = Self {
            cell,
            to_cell: cell.world_se3_cell.inverse(),
            world_se3_target,
            rect: rect_m,
            n,
            nodes: Vec::with_capacity(n * n),
        };
        let normal = world_se3_target.rotation * Vector3::z();
        for j in 0..n {
            for i in 0..n {
                let p = world_se3_target * light.local(i, j);
                let e = light.at(&p, &normal);
                light.nodes.push((p, e));
            }
        }
        light
    }

    /// Lattice point `(i, j)` in the target's frame.
    fn local(&self, i: usize, j: usize) -> Point3<f64> {
        let [x0, y0, x1, y1] = self.rect;
        let f = |k: usize| k as f64 / (self.n - 1) as f64;
        Point3::new(x0 + f(i) * (x1 - x0), y0 + f(j) * (y1 - y0), 0.0)
    }

    /// The lattice: per point, row by row, its world point and the walls' irradiance there.
    #[must_use]
    pub fn nodes(&self) -> &[(Point3<f64>, f64)] {
        &self.nodes
    }

    /// The walls' irradiance at the world point `p` on a surface of unit `normal`, exactly
    /// ([`CellLight::irradiance`]'s walls part); 0 outside the box.
    #[must_use]
    pub fn at(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
        self.cell.irradiance(p, normal).walls
    }

    /// The walls' irradiance at the world point `p` of the target's plane, interpolated over the
    /// lattice (a point beyond the pattern takes the nearest edge's).
    #[must_use]
    pub fn interpolated(&self, p: &Point3<f64>) -> f64 {
        let q = self.world_se3_target.inverse_transform_point(p);
        let [x0, y0, x1, y1] = self.rect;
        let last = (self.n - 1) as f64;
        let grid = |v: f64, a: f64, b: f64| {
            let t = if b > a { (v - a) / (b - a) } else { 0.0 };
            (t.clamp(0.0, 1.0) * last).min(last)
        };
        let (gx, gy) = (grid(q.x, x0, x1), grid(q.y, y0, y1));
        let (i, j) = ((gx as usize).min(self.n - 2), (gy as usize).min(self.n - 2));
        let (fx, fy) = (gx - i as f64, gy - j as f64);
        let e = |i: usize, j: usize| self.nodes[j * self.n + i].1;
        (e(i, j) * (1.0 - fx) + e(i + 1, j) * fx) * (1.0 - fy)
            + (e(i, j + 1) * (1.0 - fx) + e(i + 1, j + 1) * fx) * fy
    }

    /// The radiance of the wall seen from the world point `p` looking along `dir`: 0 when a
    /// strip is in the way (its light is the strips' own mirror image), through an open face,
    /// or from a point outside the box.
    #[must_use]
    pub fn seen(&self, p: &Point3<f64>, dir: &Vector3<f64>) -> f64 {
        let q = self.to_cell * p;
        if !self.cell.contains(&q) {
            return 0.0;
        }
        match self.cell.radiosity.seen(&q, &(self.to_cell.rotation * dir)) {
            Some(Seen::Wall { radiance, .. }) => radiance,
            _ => 0.0,
        }
    }
}

impl Surround for WallLight<'_> {
    fn irradiance(&self, p: &Point3<f64>, _normal: &Vector3<f64>) -> f64 {
        self.interpolated(p)
    }

    fn radiance(&self, p: &Point3<f64>, dir: &Vector3<f64>) -> f64 {
        self.seen(p, dir)
    }
}
