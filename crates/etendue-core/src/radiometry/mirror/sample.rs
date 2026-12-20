//! The veil sampled over the image: per cell of a grid on the image, the pattern point the cell's
//! centre sees, the light mirrored there, the print's white and black under the light, the
//! contrast, and the veil's change across one feature pitch.

use core::f64::consts::PI;

use nalgebra::{Point3, Vector3};

use super::footprint::{MirrorMap, Plane, pixel_ray};
use super::fresnel::{PrintTransfer, reflectance};
use super::{Emitter, Options, Pattern, Print, Surround, VeilGrid, View};

/// What [`sample`] takes.
pub(super) struct Setup<'a> {
    pub view: &'a View<'a>,
    pub pattern: &'a Pattern,
    /// The mirror of the emitter in the specular plane; `None` when the emitter cannot be seen
    /// mirrored there (only the ambient veil is left).
    pub map: Option<&'a MirrorMap>,
    /// The specular plane.
    pub plane: &'a Plane,
    /// The uniform ambient radiance, W/(m²·sr) (0: none).
    pub ambient: f64,
    /// The light of the surroundings (an enclosure's walls), if any.
    pub surround: Option<&'a dyn Surround>,
    pub emitter: &'a Emitter,
    /// The interface's refractive index.
    pub index: f64,
    pub print: &'a Print,
    pub transfer: &'a PrintTransfer,
    pub options: &'a Options,
}

/// The sampled statistics.
pub(super) struct Sampled {
    pub veiled_fraction: f64,
    pub max_gradient: f64,
    pub contrast_min: Option<f64>,
    pub contrast_median: Option<f64>,
    pub grid: Option<VeilGrid>,
}

/// One grid cell's pattern point, if it sees one.
#[derive(Clone, Copy)]
struct Hit {
    point: Point3<f64>,
    on_pattern: bool,
}

impl Setup<'_> {
    fn eye(&self) -> Point3<f64> {
        Point3::from(self.view.world_se3_camera.translation.vector)
    }

    /// The radiance of the light mirrored at the specular plane's point `p`: `R(θ)·L·t(S)`.
    fn mirrored(&self, p: &Point3<f64>) -> f64 {
        let Some(uv) = self.map.and_then(|m| m.map_point(p)) else {
            return 0.0;
        };
        let t = self.emitter.shape.relative_radiance(uv);
        if t <= 0.0 {
            return 0.0;
        }
        reflectance(self.cos_view(p), self.index) * self.emitter.radiance * t
    }

    /// The radiance of the ambient light mirrored at `p`: `R(θ)·L_amb`, uniform but for the
    /// Fresnel factor.
    fn mirrored_ambient(&self, p: &Point3<f64>) -> f64 {
        if self.ambient > 0.0 {
            reflectance(self.cos_view(p), self.index) * self.ambient
        } else {
            0.0
        }
    }

    /// The radiance of the surroundings mirrored at `p`: `R(θ)` times what is seen from `p`
    /// along the camera's ray reflected in the plane (0 without surroundings).
    fn mirrored_surround(&self, p: &Point3<f64>) -> f64 {
        let Some(surround) = self.surround else {
            return 0.0;
        };
        let d = (p - self.eye()).normalize();
        let n = self.plane.normal();
        let reflected = d - 2.0 * d.dot(&n) * n;
        let l = surround.radiance(p, &reflected);
        if l > 0.0 {
            reflectance(self.cos_view(p), self.index) * l
        } else {
            0.0
        }
    }

    /// The cosine of the view's incidence at `p`.
    fn cos_view(&self, p: &Point3<f64>) -> f64 {
        let d = p - self.eye();
        (d.dot(&self.plane.normal()) / d.norm()).abs()
    }

    /// The light's irradiance at `p` on the target's plane, and the surroundings'.
    fn irradiance(&self, p: &Point3<f64>) -> f64 {
        let inv = self.emitter.world_se3_light.inverse();
        let normal: Vector3<f64> = inv.rotation * self.plane.normal();
        let e = self
            .emitter
            .shape
            .irradiance(self.emitter.radiance, &(inv * p), &normal);
        match self.surround {
            Some(surround) => e + surround.irradiance(p, &self.plane.normal()),
            None => e,
        }
    }

    /// The print's white and black radiance at `p` under the emitter's irradiance `e`, and the
    /// ambient light's (`E = π·L_amb`, so `ρ·L_amb` more, through the same transfer).
    fn print_radiance(&self, p: &Point3<f64>, e: f64) -> [f64; 2] {
        let cos = self.cos_view(p);
        let (w, b) = (self.print.white, self.print.black);
        let (fw, fb) = (self.transfer.factor(w, cos), self.transfer.factor(b, cos));
        if self.ambient > 0.0 {
            [
                w * e / PI * fw + w * self.ambient * fw,
                b * e / PI * fb + b * self.ambient * fb,
            ]
        } else {
            [w * e / PI * fw, b * e / PI * fb]
        }
    }
}

/// The irradiance on the grid, every `stride` cells and interpolated between (lazily).
struct Irradiance<'a> {
    setup: &'a Setup<'a>,
    stride: usize,
    cols: usize,
    rows: usize,
    nodes: Vec<Option<Option<f64>>>,
    node_cols: usize,
}

impl<'a> Irradiance<'a> {
    fn new(setup: &'a Setup<'a>, stride: usize, cols: usize, rows: usize) -> Self {
        let node_cols = (cols - 1).div_ceil(stride) + 1;
        let node_rows = (rows - 1).div_ceil(stride) + 1;
        Self {
            setup,
            stride,
            cols,
            rows,
            nodes: vec![None; node_cols * node_rows],
            node_cols,
        }
    }

    fn node(
        &mut self,
        k: usize,
        l: usize,
        pixel: &impl Fn(usize, usize) -> [f64; 2],
    ) -> Option<f64> {
        let at = l * self.node_cols + k;
        if let Some(e) = self.nodes[at] {
            return e;
        }
        let (i, j) = (
            (k * self.stride).min(self.cols - 1),
            (l * self.stride).min(self.rows - 1),
        );
        let s = self.setup;
        let dir = pixel_ray(s.view.model, &s.view.world_se3_camera, pixel(i, j));
        let e = s.plane.hit(&s.eye(), &dir).map(|p| s.irradiance(&p));
        self.nodes[at] = Some(e);
        e
    }

    /// The irradiance at cell `(i, j)`, whose pattern point is `p`.
    fn at(
        &mut self,
        i: usize,
        j: usize,
        p: &Point3<f64>,
        pixel: &impl Fn(usize, usize) -> [f64; 2],
    ) -> f64 {
        if self.stride <= 1 {
            return self.setup.irradiance(p);
        }
        let (k, l) = (i / self.stride, j / self.stride);
        let span = |n: usize, last: usize| {
            let (a, b) = (
                (n * self.stride).min(last),
                ((n + 1) * self.stride).min(last),
            );
            (a, b)
        };
        let ((i0, i1), (j0, j1)) = (span(k, self.cols - 1), span(l, self.rows - 1));
        let fx = if i1 > i0 {
            (i - i0) as f64 / (i1 - i0) as f64
        } else {
            0.0
        };
        let fy = if j1 > j0 {
            (j - j0) as f64 / (j1 - j0) as f64
        } else {
            0.0
        };
        let (k1, l1) = (
            if i1 > i0 { k + 1 } else { k },
            if j1 > j0 { l + 1 } else { l },
        );
        let corners = [
            self.node(k, l, pixel),
            self.node(k1, l, pixel),
            self.node(k, l1, pixel),
            self.node(k1, l1, pixel),
        ];
        match corners {
            [Some(a), Some(b), Some(c), Some(d)] => {
                (a * (1.0 - fx) + b * fx) * (1.0 - fy) + (c * (1.0 - fx) + d * fx) * fy
            }
            _ => self.setup.irradiance(p),
        }
    }
}

/// Sample the veil over the image grid (module docs).
pub(super) fn sample(s: &Setup<'_>) -> Sampled {
    let [w, h] = s.view.resolution;
    let cols = s.options.grid_cols.max(1) as usize;
    let rows = ((cols as f64 * f64::from(h) / f64::from(w)).round() as usize).max(1);
    let pixel = |i: usize, j: usize| {
        [
            (i as f64 + 0.5) * f64::from(w) / cols as f64 - 0.5,
            (j as f64 + 0.5) * f64::from(h) / rows as f64 - 0.5,
        ]
    };
    let eye = s.eye();
    let plane = s.plane;
    let target_inv = s.pattern.world_se3_target.inverse();
    let [x0, y0, x1, y1] = s.pattern.rect_m;
    let hits: Vec<Option<Hit>> = (0..rows)
        .flat_map(|j| (0..cols).map(move |i| (i, j)))
        .map(|(i, j)| {
            let dir = pixel_ray(s.view.model, &s.view.world_se3_camera, pixel(i, j));
            plane.hit(&eye, &dir).map(|point| {
                let q = target_inv * point;
                Hit {
                    point,
                    on_pattern: (x0..=x1).contains(&q.x) && (y0..=y1).contains(&q.y),
                }
            })
        })
        .collect();
    let [ex, ey] = plane.axes();
    let half = 0.5 * s.pattern.pitch_m;
    let stride = s.options.irradiance_stride.max(1) as usize;
    let mut irradiance = Irradiance::new(s, stride, cols, rows);
    let unveiled = {
        let (w, b) = (s.print.white, s.print.black);
        w * s.transfer.factor(w, 1.0) / (b * s.transfer.factor(b, 1.0))
    };
    let (mut seen, mut veiled, mut max_gradient) = (0usize, 0usize, 0.0f64);
    let mut contrasts = Vec::new();
    let mut grid = s.options.keep_grid.then(|| vec![255u8; cols * rows]);
    for (cell, hit) in hits.iter().enumerate() {
        let Some(hit) = hit.filter(|h| h.on_pattern) else {
            continue;
        };
        let (i, j) = (cell % cols, cell / cols);
        let p = hit.point;
        seen += 1;
        let lm_emitter = s.mirrored(&p);
        let lm_ambient = s.mirrored_ambient(&p);
        let lm_surround = s.mirrored_surround(&p);
        let around = [
            s.mirrored(&(p + half * ex)),
            s.mirrored(&(p - half * ex)),
            s.mirrored(&(p + half * ey)),
            s.mirrored(&(p - half * ey)),
        ];
        if lm_emitter <= 0.0
            && lm_ambient <= 0.0
            && lm_surround <= 0.0
            && around.iter().all(|&l| l <= 0.0)
        {
            contrasts.push(unveiled);
            if let Some(g) = grid.as_mut() {
                g[cell] = 0;
            }
            continue;
        }
        let e = irradiance.at(i, j, &p, &pixel);
        let [lw, lb] = s.print_radiance(&p, e);
        if lm_emitter > 0.0 {
            veiled += 1;
        }
        // The ambient veil is uniform and the surroundings' smooth: they have no edge (the
        // gradient is the emitter's) and they enter the white's radiance and the contrast.
        let lm = if s.surround.is_some() {
            lm_emitter + lm_ambient + lm_surround
        } else {
            lm_emitter + lm_ambient
        };
        let bright = lw + lm;
        if bright > 0.0 {
            let (dx, dy) = (around[0] - around[1], around[2] - around[3]);
            max_gradient = max_gradient.max((dx * dx + dy * dy).sqrt() / bright);
        }
        contrasts.push(if lb + lm > 0.0 {
            bright / (lb + lm)
        } else {
            unveiled
        });
        if let Some(g) = grid.as_mut() {
            let share = if bright > 0.0 { lm / bright } else { 0.0 };
            g[cell] = (share.clamp(0.0, 1.0) * 254.0).round() as u8;
        }
    }
    contrasts.sort_by(f64::total_cmp);
    Sampled {
        veiled_fraction: if seen > 0 {
            veiled as f64 / seen as f64
        } else {
            0.0
        },
        max_gradient,
        contrast_min: contrasts.first().copied(),
        contrast_median: (!contrasts.is_empty()).then(|| contrasts[contrasts.len() / 2]),
        grid: grid.map(|veil| VeilGrid {
            cols: cols as u32,
            rows: rows as u32,
            veil,
        }),
    }
}
