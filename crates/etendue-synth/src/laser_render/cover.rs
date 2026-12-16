//! The laser compositor on a covered target ([`super::laser_radiance_over_cover`]).
//!
//! A pixel of the cover shows the glass's top face in the Depth and Normal passes and no
//! diffuse colour. What the line does there is the cover's
//! [`LaserScatter`]:
//!
//! **`cover_top`.** The top face scatters the line as a Lambertian surface of albedo
//! [`cover_scatter_albedo`], the cover's Fresnel reflectance at normal incidence. A level, not
//! a measured finish.
//!
//! **`pattern`.** The pixel's ray meets the top face at `X`, refracts, and reaches the pattern
//! at `P` (`etendue_core::laser::cover`). The light that lit `P` entered the cover at `E`, the
//! laser's entry point for `P`, with the beam's irradiance `E_top(E)` there, and the pixel sees
//!
//! ```text
//! L = ρ(P)/π · E_top(E) · (1 − R(θ_l)) · (1 − R(θ_v)) / n²  +  f_top · E_top(X).
//! ```
//!
//! - `ρ(P)` is the pattern's diffuse reflectance at `P`, ink or paper ([`InkMap`], from the
//!   render job's own triangles): the line's brightness follows the pattern under it.
//! - `1 − R(θ_l)` is the Fresnel transmittance of the laser's ray into the cover; the sheet's
//!   footprint on the pattern is its footprint on the top face moved sideways, so the
//!   irradiance is otherwise the top face's (the fan's spread over the cover's thickness, a
//!   share `t/r` of it, is left out).
//! - `(1 − R(θ_v))/n²` takes the pattern's radiance out of the glass towards the camera.
//! - `f_top` is the top face's own reflection, the GGX lobe of the cover's finish
//!   (`etendue_core::radiometry::lobe::ggx_reflection`), at the unrefracted point `X`. A
//!   polished (`clear`) cover has none away from the mirror direction, so this term is zero
//!   for it: the surface model has no residual scatter of a polished face.
//!
//! **Not modelled:** the light the top face sends back into the glass (Saunderson's series for
//! a print under a cover). Under a line a fraction of a millimetre wide it comes down
//! millimetres away, as a halo beside the line, not in it. The beam's mirror image in a
//! polished cover is not drawn either.

use etendue_core::laser::cover::{laser_entry_point, refract_to_pattern};
use etendue_core::radiometry::lobe::{fresnel_f0, ggx_alpha, ggx_reflection};
use etendue_core::radiometry::mirror::fresnel::reflectance;
use etendue_scene::{CoverFinish, CoverSpec, LaserScatter, SurfaceSpec};
use nalgebra::{Isometry3, Point3, Vector3};
use std::f64::consts::PI;
use vision_calibration_core::TargetCover;

use super::Beam;
use crate::{Error, Result};

/// The diffuse albedo the laser compositor gives a cover's top face under
/// [`LaserScatter::CoverTop`]: the cover's Fresnel reflectance at normal incidence,
/// `((n − 1)/(n + 1))²`, 0.04 at index 1.5.
///
/// The light the top face turns back is its Fresnel reflection; an anti-glare finish spreads
/// it into a lobe, and this treats that lobe as Lambertian. It is a level, not a measured
/// finish: the stripe's position and width do not depend on it, its brightness against the
/// laser image's ambient does.
#[must_use]
pub fn cover_scatter_albedo(cover: &CoverSpec) -> f64 {
    fresnel_f0(cover.refractive_index)
}

/// Which of a planar target's triangles is on top at a point of its plane: ink or paper.
///
/// Built from the triangles a render job draws the target with (`crate::job::JobTarget`), so
/// the compositor reads the pattern the renderer drew. Triangles overlap in layers (paper
/// under ink, disks above cells): the highest one at the point decides.
#[derive(Clone, Debug)]
pub struct InkMap {
    origin: [f64; 2],
    cell: f64,
    size: [usize; 2],
    /// Per cell: the triangles whose bounding box meets it.
    buckets: Vec<Vec<u32>>,
    /// Per triangle: its corners in the plane, its height and whether it is ink.
    triangles: Vec<([[f64; 2]; 3], f64, bool)>,
}

impl InkMap {
    /// The map of a mesh in the target frame: `positions`, `triangles` into them, and per
    /// triangle whether it is ink (`dark`).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for an empty mesh, or lists that do not match.
    pub fn new(positions: &[[f64; 3]], triangles: &[[u32; 3]], dark: &[bool]) -> Result<Self> {
        let bad = || Error::InvalidInput("a target's ink map needs its triangles".into());
        if triangles.is_empty() || triangles.len() != dark.len() {
            return Err(bad());
        }
        let mut flat = Vec::with_capacity(triangles.len());
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (t, &ink) in triangles.iter().zip(dark) {
            let mut corners = [[0.0; 2]; 3];
            let mut z = 0.0;
            for (corner, &i) in corners.iter_mut().zip(t) {
                let p = positions.get(i as usize).ok_or_else(bad)?;
                *corner = [p[0], p[1]];
                z += p[2] / 3.0;
                for a in 0..2 {
                    lo[a] = lo[a].min(p[a]);
                    hi[a] = hi[a].max(p[a]);
                }
            }
            flat.push((corners, z, ink));
        }
        // About two triangles a cell on average, at most 1024 cells a side.
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(f64::MIN_POSITIVE);
        let side = ((flat.len() as f64 / 2.0).sqrt().ceil() as usize).clamp(1, 1024);
        let cell = span / side as f64;
        let size = [0, 1].map(|a| (((hi[a] - lo[a]) / cell).ceil() as usize).clamp(1, side));
        let mut map = Self {
            origin: lo,
            cell,
            size,
            buckets: vec![Vec::new(); size[0] * size[1]],
            triangles: flat,
        };
        for k in 0..map.triangles.len() {
            let c = map.triangles[k].0;
            let range = |a: usize| {
                let lo = c.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min);
                let hi = c.iter().map(|p| p[a]).fold(f64::NEG_INFINITY, f64::max);
                map.index(a, lo)..=map.index(a, hi)
            };
            let (rows, columns) = (range(1), range(0));
            for j in rows {
                for i in columns.clone() {
                    map.buckets[j * map.size[0] + i].push(k as u32);
                }
            }
        }
        Ok(map)
    }

    /// The cell along axis `a` that holds coordinate `v`, clamped to the map.
    fn index(&self, a: usize, v: f64) -> usize {
        (((v - self.origin[a]) / self.cell).floor().max(0.0) as usize).min(self.size[a] - 1)
    }

    /// Whether the target shows ink at `(x, y)` of its plane; `None` off the mesh.
    #[must_use]
    pub fn dark_at(&self, x: f64, y: f64) -> Option<bool> {
        let outside = |a: usize, v: f64| {
            v < self.origin[a] || v > self.origin[a] + self.cell * self.size[a] as f64
        };
        if outside(0, x) || outside(1, y) {
            return None;
        }
        let bucket = &self.buckets[self.index(1, y) * self.size[0] + self.index(0, x)];
        let mut top: Option<(f64, bool)> = None;
        for &k in bucket {
            let (c, z, ink) = &self.triangles[k as usize];
            let edge =
                |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let (e0, e1, e2) = (edge(c[0], c[1]), edge(c[1], c[2]), edge(c[2], c[0]));
            let inside =
                (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0);
            if inside && top.is_none_or(|(height, _)| *z > height) {
                top = Some((*z, *ink));
            }
        }
        top.map(|(_, ink)| ink)
    }
}

/// A covered target as a laser line meets it, at one capture: what
/// [`super::laser_radiance_over_cover`] composites the line from under
/// [`LaserScatter::Pattern`].
#[derive(Clone, Debug)]
pub struct PatternUnderCover<'a> {
    world_se3_target: Isometry3<f64>,
    target_se3_world: Isometry3<f64>,
    cover: TargetCover,
    /// GGX `α` of the top face; 0 for a polished one.
    alpha: f64,
    reflectance: [f64; 2],
    ink: &'a InkMap,
}

/// How far from the top face's plane a glass pixel may be and still be the top face, metres
/// (the depth pass is single precision).
const ON_TOP_M: f64 = 2e-5;

impl<'a> PatternUnderCover<'a> {
    /// The target of `surface` at `world_se3_target`, its pattern `ink`. `None` unless the
    /// surface has a cover whose laser line scatters on the pattern.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a cover calibration-rs does not take.
    pub fn new(
        surface: &SurfaceSpec,
        world_se3_target: Isometry3<f64>,
        ink: &'a InkMap,
    ) -> Result<Option<Self>> {
        let Some(c) = surface
            .cover
            .as_ref()
            .filter(|c| c.laser_scatter() == LaserScatter::Pattern)
        else {
            return Ok(None);
        };
        Ok(Some(Self {
            world_se3_target,
            target_se3_world: world_se3_target.inverse(),
            cover: TargetCover::new(c.thickness_m, c.refractive_index)
                .map_err(|e| Error::InvalidInput(format!("cover: {e}")))?,
            alpha: match c.finish {
                CoverFinish::Clear => 0.0,
                CoverFinish::AntiGlare { lobe_fwhm_rad } => ggx_alpha(lobe_fwhm_rad),
            },
            reflectance: [surface.white_reflectance, surface.black_reflectance],
            ink,
        }))
    }

    /// The laser radiance a camera at `eye` (world) sees at the world point `seen` of this
    /// cover's top face (module docs); `None` if `seen` is not on it.
    #[must_use]
    pub fn radiance(&self, eye: &Point3<f64>, seen: &Point3<f64>, beams: &[&Beam]) -> Option<f64> {
        let t = self.cover.thickness_m();
        let n = self.cover.refractive_index();
        let x = self.target_se3_world * seen;
        if (x.z - t).abs() > ON_TOP_M {
            return None;
        }
        let x = Point3::new(x.x, x.y, t);
        let eye = self.target_se3_world * eye;
        let pattern = refract_to_pattern(&self.cover, &x, &(x - eye))?;
        let dark = self.ink.dark_at(pattern.x, pattern.y)?;
        let rho = self.reflectance[usize::from(dark)];
        let up = Vector3::z();
        let world_up = self.world_se3_target * up;
        let to_viewer = (eye - x).normalize();
        let out = (1.0 - reflectance(to_viewer.z, n)) / (n * n);
        let mut radiance = 0.0;
        for beam in beams {
            let apex = self.target_se3_world * beam.apex();
            if apex.z <= t {
                continue;
            }
            // The line on the pattern, lit through the entry point.
            let entry = laser_entry_point(&self.cover, &apex, &pattern);
            let lit = beam.irradiance(&(self.world_se3_target * entry), &world_up);
            if lit > 0.0 {
                let cos_l = (apex - entry).normalize().z;
                radiance += rho / PI * lit * (1.0 - reflectance(cos_l, n)) * out;
            }
            // The top face's own reflection, at the unrefracted point.
            if self.alpha > 0.0 {
                let on_top = beam.irradiance(&(self.world_se3_target * x), &world_up);
                if on_top > 0.0 {
                    let to_light = (apex - x).normalize();
                    radiance += ggx_reflection(self.alpha, n, &to_light, &to_viewer, &up) * on_top;
                }
            }
        }
        Some(radiance)
    }
}

/// The covers of a scene as the laser compositor takes them at one capture.
#[derive(Clone, Debug)]
pub struct LaserCovers<'a> {
    /// The Lambertian albedo of a pixel without a diffuse colour that is on no cover of
    /// `on_pattern`: a top face that scatters the line ([`cover_scatter_albedo`]), or any other
    /// surface without one (a bare metal part), lit the same way.
    pub top_albedo: f64,
    /// The covers whose line scatters on the pattern.
    pub on_pattern: Vec<PatternUnderCover<'a>>,
}

impl LaserCovers<'_> {
    /// Covers that all scatter the line on their top face with `top_albedo`.
    #[must_use]
    pub fn on_top(top_albedo: f64) -> Self {
        Self {
            top_albedo,
            on_pattern: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
