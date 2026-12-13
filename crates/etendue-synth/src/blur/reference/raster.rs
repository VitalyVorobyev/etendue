//! The reference's sharp image: the target's radiance at its chief rays, integrated over a box.

use nalgebra::{Point2, Point3};

use super::{Planar, Tracer, parallel_rows};
use crate::{Error, Result};

/// A [`Planar`] target's radiance at its chief rays on a grid of nodes `k / fine` px.
pub struct Raster {
    width: u32,
    height: u32,
    fine: u32,
    /// The node index of pixel coordinate 0.
    origin: i64,
    stride: usize,
    values: Vec<f32>,
}

/// The sharp image `S` of a [`Planar`] target: its radiance integrated over a square box (a pixel,
/// or a sub-pixel), read anywhere by bilinear interpolation between the raster's nodes.
pub struct Sharp {
    pub(super) width: u32,
    pub(super) height: u32,
    fine: u32,
    origin: i64,
    stride: usize,
    /// The box's half width in nodes: nodes nearer the raster's edge have no whole box.
    half: i64,
    s: Vec<f32>,
}

impl Raster {
    /// The radiance integrated over a box of `box_nodes` node spacings (`fine` for a pixel; even),
    /// by the trapezoid rule.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for an odd or zero box.
    pub fn sharp(&self, box_nodes: u32) -> Result<Sharp> {
        if box_nodes == 0 || !box_nodes.is_multiple_of(2) {
            return Err(Error::InvalidInput(
                "the box must be an even number of nodes".into(),
            ));
        }
        let (nx, ny) = (self.stride, self.values.len() / self.stride);
        let half = i64::from(box_nodes / 2);
        let w = |d: i64| if d.abs() == half { 0.5 } else { 1.0 } / f64::from(box_nodes);
        let mut horizontal = vec![0.0_f32; nx * ny];
        for j in 0..ny {
            let row = &self.values[j * nx..(j + 1) * nx];
            for i in half as usize..nx - half as usize {
                horizontal[j * nx + i] = (-half..=half)
                    .map(|d| w(d) * f64::from(row[(i as i64 + d) as usize]))
                    .sum::<f64>() as f32;
            }
        }
        let mut s = vec![0.0_f32; nx * ny];
        for j in half as usize..ny - half as usize {
            for i in 0..nx {
                s[j * nx + i] = (-half..=half)
                    .map(|d| w(d) * f64::from(horizontal[(j as i64 + d) as usize * nx + i]))
                    .sum::<f64>() as f32;
            }
        }
        Ok(Sharp {
            width: self.width,
            height: self.height,
            fine: self.fine,
            origin: self.origin,
            stride: nx,
            half,
            s,
        })
    }
}

impl Planar<'_> {
    /// The target's radiance at the chief rays of a `width × height` camera, on the nodes
    /// `k / fine` px over the image and `margin` pixels around it. Each node averages the radiance
    /// over its cell by `sub × sub` points on an N-rooks lattice (every row and column of the
    /// `sub² × sub²` sub-grid once), so an edge along the pixel axes is resolved to
    /// `1 / (fine · sub²)` px.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a plane the optics cannot image, or `fine < 2`, or `sub = 0`.
    pub fn raster(
        &self,
        width: u32,
        height: u32,
        fine: u32,
        sub: u32,
        margin: u32,
    ) -> Result<Raster> {
        if fine < 2 || sub == 0 {
            return Err(Error::InvalidInput(
                "a raster needs fine ≥ 2 and sub ≥ 1".into(),
            ));
        }
        let tracer = Tracer::new(self.optics, &self.mech_se3_plane)?;
        let exit = Point3::new(0.0, 0.0, self.optics.cardinal_points().exit_pupil);
        let f = i64::from(fine);
        let lo = -(i64::from(margin) + 1) * f;
        let (nx, ny) = (
            ((i64::from(width) + i64::from(margin)) * f - lo + 1) as usize,
            ((i64::from(height) + i64::from(margin)) * f - lo + 1) as usize,
        );
        let n = f64::from(sub);
        let offsets: Vec<[f64; 2]> = (0..sub)
            .flat_map(|a| (0..sub).map(move |b| (a, b)))
            .map(|(a, b)| {
                let (a, b) = (f64::from(a), f64::from(b));
                [
                    ((a + (b + 0.5) / n) / n - 0.5) / fine as f64,
                    ((b + (a + 0.5) / n) / n - 0.5) / fine as f64,
                ]
            })
            .collect();
        let rows: Vec<Vec<f32>> = parallel_rows(ny, |j| {
            let y = (lo + j as i64) as f64 / fine as f64;
            (0..nx)
                .map(|i| {
                    let x = (lo + i as i64) as f64 / fine as f64;
                    let sum: f64 = offsets
                        .iter()
                        .map(|o| {
                            tracer
                                .source(&Point2::new(x + o[0], y + o[1]), &exit)
                                .map_or(0.0, |p| (self.radiance)([p.x, p.y]))
                        })
                        .sum();
                    (sum / offsets.len() as f64) as f32
                })
                .collect()
        });
        Ok(Raster {
            width,
            height,
            fine,
            origin: -lo,
            stride: nx,
            values: rows.into_iter().flatten().collect(),
        })
    }
}

impl Sharp {
    /// `S` at pixel `(x, y)` (bilinear between the nodes; clamped to the nodes with a whole box).
    #[must_use]
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let f = f64::from(self.fine);
        let rows = self.s.len() / self.stride;
        let half = self.half as f64;
        let gx = (x * f + self.origin as f64).clamp(half, (self.stride - 2) as f64 - half);
        let gy = (y * f + self.origin as f64).clamp(half, (rows - 2) as f64 - half);
        let (i, j) = (gx.floor() as usize, gy.floor() as usize);
        let (s, t) = (gx - i as f64, gy - j as f64);
        let v = |i: usize, j: usize| f64::from(self.s[j * self.stride + i]);
        (1.0 - t) * ((1.0 - s) * v(i, j) + s * v(i + 1, j))
            + t * ((1.0 - s) * v(i, j + 1) + s * v(i + 1, j + 1))
    }

    /// The image at `scale` samples per pixel side (row-major, `scale·width × scale·height`):
    /// `S` at the centres of the sub-pixels, `(a + ½)/scale − ½` px from each pixel's centre.
    /// With a box of a pixel and `scale` 1, what the box remap gives the operator; with a box of
    /// `1/scale` px, the sub-pixel image of a supersampled render.
    #[must_use]
    pub fn pixels(&self, scale: u32) -> Vec<f64> {
        self.pixels_with_margin(scale, 0)
    }

    /// [`Sharp::pixels`] over the image and `margin` pixels around it (within the raster's own
    /// margin): `scale·(width + 2·margin) × scale·(height + 2·margin)`, its first sample at pixel
    /// `−margin`.
    #[must_use]
    pub fn pixels_with_margin(&self, scale: u32, margin: u32) -> Vec<f64> {
        let s = f64::from(scale);
        let m = f64::from(margin);
        let (w, h) = (self.width + 2 * margin, self.height + 2 * margin);
        let mut out = Vec::with_capacity((scale * scale) as usize * w as usize * h as usize);
        for y in 0..h * scale {
            for x in 0..w * scale {
                out.push(self.at(
                    (f64::from(x) + 0.5) / s - 0.5 - m,
                    (f64::from(y) + 0.5) / s - 0.5 - m,
                ));
            }
        }
        out
    }
}
