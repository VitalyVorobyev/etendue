//! The scene's covers as the laser compositor takes them (`etendue_synth::laser_render::cover`):
//! the top-face albedo of the covers a line scatters on, and for each cover it passes through,
//! the pattern beneath as the render job draws it.

use anyhow::{Result, anyhow, bail};
use etendue_scene::{LaserScatter, SceneSpec, SurfaceSpec};
use etendue_synth::job::RenderJob;
use etendue_synth::laser_render::{InkMap, LaserCovers, PatternUnderCover, cover_scatter_albedo};
use nalgebra::Isometry3;

/// A covered target whose laser line scatters on its pattern.
struct Covered {
    frame: String,
    surface: SurfaceSpec,
    ink: InkMap,
}

/// The covers of a scene with lasers.
pub(super) struct SceneCovers {
    top_albedo: f64,
    on_pattern: Vec<Covered>,
}

impl SceneCovers {
    /// The covers of `scene`'s targets, their patterns from `job`; `None` when no target has a
    /// cover.
    ///
    /// # Errors
    ///
    /// If the scene's covers differ in refractive index (the laser image is composited with
    /// one top-face albedo for the scene), or a covered target is not in the job.
    pub(super) fn new(scene: &SceneSpec, job: &RenderJob) -> Result<Option<Self>> {
        let covered = || {
            scene
                .targets
                .iter()
                .filter_map(|t| Some((t, t.surface.as_ref()?, t.surface.as_ref()?.cover.as_ref()?)))
        };
        let mut albedos = covered().map(|(_, _, c)| cover_scatter_albedo(c));
        let Some(top_albedo) = albedos.next() else {
            return Ok(None);
        };
        if albedos.any(|a| a != top_albedo) {
            bail!(
                "the scene's covers differ in refractive index: a laser image takes one top-face \
                 albedo for the scene"
            );
        }
        let on_pattern = covered()
            .filter(|(_, _, c)| c.laser_scatter() == LaserScatter::Pattern)
            .map(|(target, surface, _)| {
                let drawn = job
                    .targets
                    .iter()
                    .find(|t| t.id == target.id)
                    .ok_or_else(|| anyhow!("target `{}` is not in the render job", target.id))?;
                Ok(Covered {
                    frame: drawn.frame.clone(),
                    surface: surface.clone(),
                    ink: InkMap::new(&drawn.positions, &drawn.triangles, &drawn.dark)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Self {
            top_albedo,
            on_pattern,
        }))
    }

    /// The covers at one capture, each target where `world_se3_frame` puts its frame.
    pub(super) fn at(
        &self,
        world_se3_frame: impl Fn(&str) -> Result<Isometry3<f64>>,
    ) -> Result<LaserCovers<'_>> {
        let mut on_pattern = Vec::with_capacity(self.on_pattern.len());
        for c in &self.on_pattern {
            on_pattern.extend(PatternUnderCover::new(
                &c.surface,
                world_se3_frame(&c.frame)?,
                &c.ink,
            )?);
        }
        Ok(LaserCovers {
            top_albedo: self.top_albedo,
            on_pattern,
        })
    }
}
