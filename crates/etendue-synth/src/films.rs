//! Polarising films on the lights and in front of the cameras, applied to a render (ADR 0016).
//!
//! Cycles traces unpolarised light. A film on a light is in the render as the power it takes
//! ([`LightSpec::power_out_w`]); what polarisation does beyond that is applied here, pixel by
//! pixel, to the linear image of the canonical camera. Three kinds of light reach a pixel:
//!
//! - **Scattered light** (a print, a wall, a robot) is taken as unpolarised: the camera's film
//!   passes its mean transmittance. Seen through a cover it is partly polarised by the crossing,
//!   `1 − Rₛ` against `1 − Rₚ`, exactly.
//! - **A light seen directly** keeps the polarisation its own film gave it.
//! - **A light mirrored in a clear cover**: its field is reflected with the Fresnel amplitudes
//!   (`etendue_radiometry::film_reflectance`). The mirror image of anything else is unpolarised
//!   light, polarised by the reflection.
//!
//! The render keeps the cover's mirror image apart ([`read_exr_branches`]), but not which part of
//! it is a light: that part is the light's own radiance where the mirrored ray meets it, at most
//! what the render has there, so that a light hidden by something counts as hidden.
//!
//! Polarised light also crosses the cover on its way *to* the print by a share of its own. With no
//! other light than the scene's lights, that is the mean over them at the point (`Entry`).
//!
//! **Left out**: the print scrambles polarisation completely; light mirrored twice counts as
//! scattered; in an enclosure or under ambient light, whose share of the print's light is not
//! known here, all light counts as unpolarised on its way to the print (a few per cent of the
//! print's level, black and white alike). Circular
//! polarisation does not arise at these faces. Anti-glare covers and glossy prints without a cover
//! mix the mirrored light into the image and are refused.
//!
//! [`read_exr_branches`]: crate::images::read_exr_branches

use etendue_core::radiometry::mirror::Emitter;
use etendue_core::radiometry::mirror::emitter::EmitterShape;
use etendue_core::radiometry::mirror::footprint::Plane;
use etendue_core::radiometry::polarization::{
    Film, film_diffuse_transmission, film_reflectance, fresnel_reflectance, fresnel_reflectance_sp,
};
use etendue_scene::{CameraSpec, CoverFinish, LightSpec, PolariserSpec, SceneSpec};
use nalgebra::{Isometry3, Vector3};

use crate::images::LinearImage;
use crate::remap::CanonicalCamera;
use crate::{Error, Result};

/// Samples per pixel and axis when a light's edge crosses it.
const TAPS: usize = 3;
/// Two surfaces count as one within this share of their distance: the depth pass has one sample
/// anywhere in the pixel.
const SAME_DEPTH: f64 = 0.01;

/// Whether a render of `camera` in `scene` needs its films applied.
#[must_use]
pub fn any(scene: &SceneSpec, camera: &CameraSpec) -> bool {
    camera.film.is_some() || scene.lights.iter().any(|l| l.film.is_some())
}

/// Check that films can be applied to `scene`'s renders.
///
/// # Errors
///
/// [`Error::InvalidInput`] naming a target whose mirrored light the render does not keep apart.
pub fn check(scene: &SceneSpec) -> Result<()> {
    if !scene.cameras.iter().any(|c| any(scene, c)) {
        return Ok(());
    }
    for t in &scene.targets {
        let Some(s) = &t.surface else { continue };
        let mixed = match &s.cover {
            Some(c) => !matches!(c.finish, CoverFinish::Clear),
            None => s.specular.is_some(),
        };
        if mixed {
            return Err(Error::InvalidInput(format!(
                "target `{}` has an anti-glare or glossy front: polarising films can be rendered \
                 with a clear cover or a matte print only",
                t.id
            )));
        }
    }
    Ok(())
}

/// The mean transmittance of `camera`'s film: what it leaves of unpolarised light.
#[must_use]
pub fn camera_transmittance(camera: &CameraSpec) -> f64 {
    camera.film.map_or(1.0, |f| f.mean_transmittance())
}

/// A light as a film pass meets it.
struct Light {
    emitter: Emitter,
    plane: Plane,
    color: [f64; 3],
    film: Option<PolariserSpec>,
    /// The direction its film absorbs along, in the world.
    absorbing: Vector3<f64>,
}

impl Light {
    /// Its film as the light travelling along `ray` leaves it.
    fn film(&self, ray: &Vector3<f64>) -> Film {
        self.film.map_or_else(
            || Film::none(ray),
            |f| Film::sheet(ray, &self.absorbing, f.transmittances()),
        )
    }

    /// Its mean transmittance, which the render's radiance already has.
    fn mean(&self) -> f64 {
        self.film.map_or(1.0, |f| f.mean_transmittance())
    }

    /// Where the ray from `origin` along the unit `dir` meets its bright side: the distance and
    /// the radiance there over the light's own.
    fn meets(&self, origin: &nalgebra::Point3<f64>, dir: &Vector3<f64>) -> Option<(f64, f64)> {
        if dir.dot(&self.plane.normal()) >= 0.0 {
            return None;
        }
        let hit = self.plane.hit(origin, dir)?;
        let share = self
            .emitter
            .shape
            .relative_radiance(self.plane.coords(&hit));
        (share > 0.0).then(|| ((hit - origin).norm(), share))
    }
}

/// A clear cover.
struct Cover {
    top: Plane,
    index: f64,
    /// What the lights' films change of the light that enters it; none without films.
    entry: Option<Entry>,
    /// Its extent on the target, `[x0, y0, x1, y1]`, metres.
    rect: [f64; 4],
}

/// One camera's view of a shot, ready to take the films.
pub struct FilmedView {
    lights: Vec<Light>,
    covers: Vec<Cover>,
    world_se3_camera: Isometry3<f64>,
    film: Option<PolariserSpec>,
    focal_px: f64,
    centre: [f64; 2],
    /// Coordinate of the first pixel's centre.
    first: f64,
}

fn absorbing(pose: &Isometry3<f64>, film: Option<PolariserSpec>) -> Vector3<f64> {
    let angle = film.map_or(0.0, |f| f.axis_rad);
    pose * Vector3::new(-libm::sin(angle), libm::cos(angle), 0.0)
}

impl FilmedView {
    /// The view of `camera`, rendered through `canonical`, with every frame's pose from `pose`
    /// and a covered target's cover
    /// (`[x0, y0, x1, y1]` on the target) from `rect`.
    ///
    /// # Errors
    ///
    /// What `pose` returns.
    pub fn new<E>(
        scene: &SceneSpec,
        camera: &CameraSpec,
        canonical: &CanonicalCamera,
        pose: impl Fn(&str) -> std::result::Result<Isometry3<f64>, E>,
        rect: impl Fn(&str) -> Option<[f64; 4]>,
    ) -> std::result::Result<Self, E> {
        let light = |l: &LightSpec| -> std::result::Result<Option<Light>, E> {
            let world = pose(&l.id)?;
            Ok(crate::glare::emitter(l, world).map(|emitter| Light {
                emitter,
                plane: Plane::of_frame(&world, 0.0),
                color: l.color,
                film: l.film,
                absorbing: absorbing(&world, l.film),
            }))
        };
        let mut lights = Vec::new();
        for l in &scene.lights {
            lights.extend(light(l)?);
        }
        let mut covers = Vec::new();
        for t in &scene.targets {
            let cover = t.surface.as_ref().and_then(|s| s.cover.as_ref());
            if let (Some(c), Some(rect)) = (cover, rect(&t.id)) {
                let top = Plane::of_frame(&pose(&t.id)?, c.thickness_m);
                let only_lights = scene.enclosures.is_empty()
                    && scene.ambient.is_none_or(|a| a.radiance == 0.0)
                    && lights.iter().any(|l: &Light| l.film.is_some());
                covers.push(Cover {
                    entry: only_lights.then(|| Entry::new(&lights, &top, c.refractive_index, rect)),
                    top,
                    index: c.refractive_index,
                    rect,
                });
            }
        }
        let at = |n: u32| f64::from(n) / 2.0 + canonical.pixel_centre.edge();
        Ok(Self {
            lights,
            covers,
            world_se3_camera: pose(&camera.id)?,
            film: camera.film,
            focal_px: canonical.focal_px(),
            centre: canonical.resolution.map(at),
            first: canonical.pixel_centre.offset(),
        })
    }

    /// The image through the films, from the render's two branches (what is seen directly or
    /// through a cover, and what a cover mirrors) and its planar depth.
    ///
    /// # Panics
    ///
    /// If the images differ in size.
    #[must_use]
    pub fn apply(&self, [seen, mirrored]: &[LinearImage; 2], depth: &[f32]) -> LinearImage {
        assert_eq!(seen.rgb.len(), mirrored.rgb.len(), "the branches' sizes");
        assert_eq!(seen.rgb.len(), 3 * depth.len(), "the depth's size");
        let mut out = seen.clone();
        let width = seen.width as usize;
        for (k, px) in out.rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let at = [k % width, k / width].map(|i| i as f64 + self.first);
            let veil = [0, 1, 2].map(|c| f64::from(mirrored.rgb[3 * k + c]));
            let radiance = [0, 1, 2].map(|c| f64::from(px[c]));
            let filmed = self.pixel(at, radiance, veil, f64::from(depth[k]));
            for (p, v) in px.iter_mut().zip(filmed) {
                *p = v as f32;
            }
        }
        out
    }

    /// The unit direction of the ray through canonical pixel `at`, in the world.
    fn ray(&self, at: [f64; 2]) -> Vector3<f64> {
        let [x, y] = [0, 1].map(|i| (at[i] - self.centre[i]) / self.focal_px);
        self.world_se3_camera * Vector3::new(x, y, 1.0).normalize()
    }

    /// The camera's film as light arriving against `dir` meets it.
    fn analyser(&self, dir: &Vector3<f64>) -> Film {
        let ray = -dir;
        self.film.map_or_else(
            || Film::none(&ray),
            |f| {
                Film::sheet(
                    &ray,
                    &absorbing(&self.world_se3_camera, self.film),
                    f.transmittances(),
                )
            },
        )
    }

    fn pixel(&self, at: [f64; 2], seen: [f64; 3], veil: [f64; 3], depth: f64) -> [f64; 3] {
        let dir = self.ray(at);
        let analyser = self.analyser(&dir);
        let mean = 0.5 * (analyser.along + analyser.across);
        let eye = nalgebra::Point3::from(self.world_se3_camera.translation.vector);
        let axis = self.world_se3_camera * Vector3::z();
        let surface = depth / dir.dot(&axis);
        let here = |distance: f64| (distance / surface - 1.0).abs() < SAME_DEPTH;
        // The cover the ray meets with nothing before it. The depth's one sample may miss a cover at
        // its edge and find what lies behind; and the renderer's pixel filter spreads the cover's
        // light a pixel and a half past the edge, where only its mirror image tells it is there.
        let hidden = |distance: f64| surface < distance * (1.0 - SAME_DEPTH);
        let meets = |c: &&Cover, spread_px: f64| {
            let facing = -dir.dot(&c.top.normal());
            facing > 0.0
                && c.top.hit(&eye, &dir).is_some_and(|p| {
                    let (uv, distance) = (c.top.coords(&p), (p - eye).norm());
                    let past = spread_px * distance / (self.focal_px * facing);
                    let [x0, y0, x1, y1] = c.rect;
                    (x0 - past..=x1 + past).contains(&uv[0])
                        && (y0 - past..=y1 + past).contains(&uv[1])
                        && !hidden(distance)
                })
        };
        let mirrors = veil.iter().any(|v| *v > 0.0);
        let cover = self.covers.iter().find(|c| meets(c, 0.0)).or_else(|| {
            let spread = |c: &&Cover| mirrors && meets(c, 1.5);
            self.covers.iter().find(spread)
        });

        // What is seen: scattered light, through the cover when there is one.
        let through = cover.map_or(mean, |c| {
            let entry = c.entry.as_ref().map_or(1.0, |e| {
                c.top
                    .hit(&eye, &dir)
                    .map_or(1.0, |p| e.at(c.top.coords(&p), c.rect))
            });
            entry * transmitted(&analyser, &dir, &c.top.normal(), c.index)
        });
        let mut out = seen.map(|v| v * through);
        if cover.is_none() {
            self.add_lights(at, seen, &mut out, through, |light, ray| {
                let (distance, share) = light.meets(&eye, ray)?;
                here(distance).then(|| {
                    let film = light.film(&-ray);
                    (share, polarised(&film, &self.analyser(ray)) / light.mean())
                })
            });
        }
        // What the cover mirrors.
        if !mirrors {
            return out;
        }
        let Some(c) = cover else {
            // Behind something at its very edge.
            return [0, 1, 2].map(|i| out[i] + mean * veil[i]);
        };
        let normal = c.top.normal();
        let onto = |ray: &Vector3<f64>| normal * (2.0 * ray.dot(&normal)) - ray;
        let share_of = |ray: &Vector3<f64>, source: &Film| {
            film_reflectance(c.index, &onto(ray), &normal, source, &self.analyser(ray))
                / fresnel_reflectance(-ray.dot(&normal), c.index)
        };
        let plain = share_of(&dir, &Film::none(&onto(&dir)));
        let mut mirror = veil.map(|v| v * plain);
        self.add_lights(at, veil, &mut mirror, plain, |light, ray| {
            let p = c.top.hit(&eye, ray)?;
            let (_, share) = light.meets(&p, &-onto(ray))?;
            let factor = share_of(ray, &light.film(&onto(ray))) / light.mean();
            Some((
                share * fresnel_reflectance(-ray.dot(&normal), c.index),
                factor,
            ))
        });
        [0, 1, 2].map(|i| out[i] + mirror[i])
    }

    /// Give the lights' own part of a pixel its factor in place of `plain`. `meet` says what share
    /// of a light's radiance a ray of the pixel brings, and its factor.
    fn add_lights(
        &self,
        at: [f64; 2],
        rendered: [f64; 3],
        out: &mut [f64; 3],
        plain: f64,
        meet: impl Fn(&Light, &Vector3<f64>) -> Option<(f64, f64)>,
    ) {
        for light in &self.lights {
            let (mut share, mut filmed) = (0.0, 0.0);
            for i in 0..TAPS * TAPS {
                let off = |k: usize| (k as f64 + 0.5) / TAPS as f64 - 0.5;
                let ray = self.ray([at[0] + off(i % TAPS), at[1] + off(i / TAPS)]);
                if let Some((s, factor)) = meet(light, &ray) {
                    share += s;
                    filmed += s * factor;
                }
            }
            if share <= 0.0 {
                continue;
            }
            let factor = filmed / share;
            share /= (TAPS * TAPS) as f64;
            for c in 0..3 {
                let own = (light.emitter.radiance * light.color[c] * share).min(rendered[c]);
                out[c] += own * (factor - plain);
            }
        }
    }
}

/// The share of light that passes `source` and `analyser` with nothing in between.
fn polarised(source: &Film, analyser: &Film) -> f64 {
    let cos = source.axis.dot(&analyser.axis);
    film_diffuse_transmission(source, analyser, (cos * cos).min(1.0), 0.0)
}

/// Points per axis of [`Entry`]'s grid, and of each light seen from one.
const ENTRY_POINTS: usize = 7;
const LIGHT_POINTS: usize = 24;

/// The light that enters a cover from the lights through their films, over what would enter of
/// unpolarised light of the same power: on a grid over the cover, interpolated.
struct Entry([[f64; ENTRY_POINTS]; ENTRY_POINTS]);

impl Entry {
    fn new(lights: &[Light], top: &Plane, index: f64, [x0, y0, x1, y1]: [f64; 4]) -> Self {
        let at = |i: usize| i as f64 / (ENTRY_POINTS - 1) as f64;
        Self(std::array::from_fn(|j| {
            std::array::from_fn(|i| {
                let p = top.point([x0 + (x1 - x0) * at(i), y0 + (y1 - y0) * at(j)]);
                let (mut filmed, mut plain) = (0.0, 0.0);
                for l in lights {
                    let [f, u] = l.entering(&p, &top.normal(), index);
                    filmed += f;
                    plain += u;
                }
                if plain > 0.0 { filmed / plain } else { 1.0 }
            })
        }))
    }

    fn at(&self, uv: [f64; 2], [x0, y0, x1, y1]: [f64; 4]) -> f64 {
        let last = (ENTRY_POINTS - 1) as f64;
        let place = |v: f64, a: f64, b: f64| {
            let t = ((v - a) / (b - a)).clamp(0.0, 1.0) * last;
            let i = (t.floor() as usize).min(ENTRY_POINTS - 2);
            (i, t - i as f64)
        };
        let ((i, s), (j, t)) = (place(uv[0], x0, x1), place(uv[1], y0, y1));
        let row = |j: usize| self.0[j][i] * (1.0 - s) + self.0[j][i + 1] * s;
        row(j) * (1.0 - t) + row(j + 1) * t
    }
}

impl Light {
    /// The light from it that enters a face at `p`, through its film and as unpolarised light of
    /// the same power (one arbitrary unit for every light).
    fn entering(&self, p: &nalgebra::Point3<f64>, normal: &Vector3<f64>, index: f64) -> [f64; 2] {
        let size = match self.emitter.shape {
            EmitterShape::Rectangle { size_m } => size_m,
            EmitterShape::Annulus { outer_m, .. } => [2.0 * outer_m; 2],
            _ => return [0.0; 2],
        };
        let place = |i: usize, s: f64| s * ((i as f64 + 0.5) / LIGHT_POINTS as f64 - 0.5);
        let brightness = self.emitter.radiance * self.color.iter().sum::<f64>() * size[0] * size[1];
        let mut sum = [0.0; 2];
        for k in 0..LIGHT_POINTS * LIGHT_POINTS {
            let uv = [
                place(k % LIGHT_POINTS, size[0]),
                place(k / LIGHT_POINTS, size[1]),
            ];
            let to = p - self.plane.point(uv);
            let ray = to.normalize();
            let (leaves, arrives) = (ray.dot(&self.plane.normal()), -ray.dot(normal));
            if leaves <= 0.0 || arrives <= 0.0 {
                continue;
            }
            let weight = brightness * self.emitter.shape.relative_radiance(uv) * leaves * arrives
                / to.norm_squared()
                * (1.0 - fresnel_reflectance(arrives, index));
            sum[0] += weight * transmitted(&self.film(&ray), &ray, normal, index) / self.mean();
            sum[1] += weight;
        }
        sum
    }
}

/// What passes `film` and a face of `index` and unit `normal`, one after the other, of unpolarised
/// light along `dir`, over what the face alone passes.
fn transmitted(film: &Film, dir: &Vector3<f64>, normal: &Vector3<f64>, index: f64) -> f64 {
    let [ts, tp] = fresnel_reflectance_sp(dir.dot(normal).abs(), index).map(|r| 1.0 - r);
    let s = dir.cross(normal);
    let along_s = if s.norm() < 1e-9 {
        0.5
    } else {
        let c = s.normalize().dot(&film.axis);
        c * c
    };
    let passes = |s: f64| ts * s + tp * (1.0 - s);
    (film.along * passes(along_s) + film.across * passes(1.0 - along_s)) / (ts + tp)
}

#[cfg(test)]
#[path = "films_tests.rs"]
mod tests;
