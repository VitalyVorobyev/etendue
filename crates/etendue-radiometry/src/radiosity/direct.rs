//! The emitters: rectangles of uniform radiance, and the irradiance they put on a point and on a
//! patch.
//!
//! On a point the irradiance is exact (`polygon_irradiance`). On a patch it is the mean over the patch,
//! by a quadrature that refines towards the emitter: a cell is split in four while its diagonal
//! exceeds [`NEAR`] times the distance from its centre to the emitter (at most [`MAX_DEPTH`]
//! times), and then takes a 4 × 4 Gauss–Legendre rule. The irradiance of a rectangle varies on
//! the scale of the distance to it, so every cell integrates a smooth function, except across
//! the line where the emitter's own plane cuts the patch (behind it there is no light): a jump
//! right at the emitter that decays to a kink away from it, resolved by the cells that are
//! [`MAX_DEPTH`] deep. The solver reports what this leaves: the power the patches receive
//! against the power emitted ([`super::Radiosity::direct_balance`]), about `1e-4` for a 10 mm
//! strip 20 mm from a wall of a metre box.

use nalgebra::{Isometry3, Point3, Vector3};

use super::super::polygon_irradiance::contour_irradiance;
use super::grid::{BoxPatch, Grid};

/// A cell is split while its diagonal is more than this times its distance to the emitter.
const NEAR: f64 = 0.5;
/// The most splits of a patch (cells of 1/128 of its side).
const MAX_DEPTH: u32 = 7;

/// 4-point Gauss–Legendre on `[0, 1]`: nodes and weights.
const GAUSS: [(f64, f64); 4] = [
    (0.069_431_844_202_973_71, 0.173_927_422_568_726_93),
    (0.330_009_478_207_571_87, 0.326_072_577_431_273_07),
    (0.669_990_521_792_428_1, 0.326_072_577_431_273_07),
    (0.930_568_155_797_026_3, 0.173_927_422_568_726_93),
];

/// A rectangular Lambertian emitter in the box's frame: it lies in its own `z = 0` plane,
/// centred on its origin, and emits along its +Z only. It neither reflects nor shades.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RectEmitter {
    /// Its pose in the box's frame.
    pub box_se3_emitter: Isometry3<f64>,
    /// Its extent `[x, y]`, metres.
    pub size_m: [f64; 2],
    /// Its radiance, W/(m²·sr): `power / (π · area)`.
    pub radiance: f64,
}

impl RectEmitter {
    /// The emitter at `box_se3_emitter` of extent `size_m` (`[x, y]`) and `radiance`
    /// (W/(m²·sr)).
    #[must_use]
    pub const fn new(box_se3_emitter: Isometry3<f64>, size_m: [f64; 2], radiance: f64) -> Self {
        Self {
            box_se3_emitter,
            size_m,
            radiance,
        }
    }

    /// The emitter of `power_w` watts, all of it into its front hemisphere.
    #[must_use]
    pub fn of_power(box_se3_emitter: Isometry3<f64>, size_m: [f64; 2], power_w: f64) -> Self {
        Self {
            box_se3_emitter,
            size_m,
            radiance: power_w / (core::f64::consts::PI * size_m[0] * size_m[1]),
        }
    }

    /// The power it emits, watts.
    #[must_use]
    pub fn power_w(&self) -> f64 {
        core::f64::consts::PI * self.radiance * self.size_m[0] * self.size_m[1]
    }

    pub(super) fn corners(&self) -> [Point3<f64>; 4] {
        let (hx, hy) = (0.5 * self.size_m[0], 0.5 * self.size_m[1]);
        [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
            .map(|[x, y]| self.box_se3_emitter * Point3::new(x, y, 0.0))
    }

    pub(super) fn normal(&self) -> Vector3<f64> {
        self.box_se3_emitter * Vector3::z()
    }

    /// The irradiance (W/m²) on an element at `p` (box frame) with unit `normal`: exact.
    #[must_use]
    pub fn irradiance(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> f64 {
        let centre = self.box_se3_emitter * Point3::origin();
        if (p - centre).dot(&self.normal()) <= 0.0 {
            return 0.0;
        }
        self.radiance * contour_irradiance(&self.corners(), p, normal)
    }

    /// The distance from `p` (box frame) to the rectangle.
    fn distance(&self, p: &Point3<f64>) -> f64 {
        let q = self.box_se3_emitter.inverse_transform_point(p);
        let dx = (q.x.abs() - 0.5 * self.size_m[0]).max(0.0);
        let dy = (q.y.abs() - 0.5 * self.size_m[1]).max(0.0);
        (dx * dx + dy * dy + q.z * q.z).sqrt()
    }

    /// Where a ray from `origin` along `dir` meets its front, as the distance along the ray.
    pub(super) fn hit(&self, origin: &Point3<f64>, dir: &Vector3<f64>) -> Option<f64> {
        let o = self.box_se3_emitter.inverse_transform_point(origin);
        let d = self.box_se3_emitter.inverse_transform_vector(dir);
        if d.z >= 0.0 || o.z <= 0.0 {
            return None;
        }
        let t = -o.z / d.z;
        let (x, y) = (o.x + t * d.x, o.y + t * d.y);
        (x.abs() <= 0.5 * self.size_m[0] && y.abs() <= 0.5 * self.size_m[1]).then_some(t)
    }

    /// The mean irradiance (W/m²) on `patch` of `grid`.
    pub(super) fn patch_irradiance(&self, grid: &Grid, patch: &BoxPatch) -> f64 {
        let normal = Grid::normal(patch.face);
        let side = [
            patch.rect[0][1] - patch.rect[0][0],
            patch.rect[1][1] - patch.rect[1][0],
        ];
        self.cell(grid, patch, &normal, side, [0.0, 0.0], 1.0, 0)
    }

    /// The mean over the cell of `patch` at the fractions `at`, of fractional side `span`.
    #[allow(clippy::too_many_arguments)]
    fn cell(
        &self,
        grid: &Grid,
        patch: &BoxPatch,
        normal: &Vector3<f64>,
        side: [f64; 2],
        at: [f64; 2],
        span: f64,
        depth: u32,
    ) -> f64 {
        let centre = grid.point(patch, at[0] + 0.5 * span, at[1] + 0.5 * span);
        let diagonal = span * (side[0] * side[0] + side[1] * side[1]).sqrt();
        if depth < MAX_DEPTH && diagonal > NEAR * self.distance(&centre) {
            let half = 0.5 * span;
            let mut sum = 0.0;
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let corner = [at[0] + half * f64::from(i), at[1] + half * f64::from(j)];
                sum += self.cell(grid, patch, normal, side, corner, half, depth + 1);
            }
            return 0.25 * sum;
        }
        let mut sum = 0.0;
        for (s, ws) in GAUSS {
            for (t, wt) in GAUSS {
                let p = grid.point(patch, at[0] + span * s, at[1] + span * t);
                sum += ws * wt * self.irradiance(&p, normal);
            }
        }
        sum
    }
}
