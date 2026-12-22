//! A render's images as the cameras see them: the light mixed as asked, and through the polarising
//! films on the lights and in front of the cameras (`etendue_synth::films`).

use std::path::Path;

use anyhow::{Result, anyhow};
use etendue_scene::{BakedSample, BakedScenario, SceneSpec};
use etendue_synth::CanonicalCamera;
use etendue_synth::films::{self, FilmedView};
use etendue_synth::images::{LinearImage, read_exr_passes};
use etendue_synth::job::RenderJob;

use super::kept::Mix;

/// Reads the linear images of a render.
pub(super) struct Images<'a> {
    pub scene: &'a SceneSpec,
    pub baked: &'a BakedScenario,
    pub job: &'a RenderJob,
    pub mix: Mix,
}

impl Images<'_> {
    /// The linear image of `camera` at `sample` from its EXR, in the canonical camera's pixels.
    pub fn read(
        &self,
        exr: &Path,
        camera: &str,
        canonical: &CanonicalCamera,
        sample: &BakedSample,
    ) -> Result<LinearImage> {
        let camera = self
            .scene
            .cameras
            .iter()
            .find(|c| c.id == camera)
            .ok_or_else(|| anyhow!("no camera `{camera}`"))?;
        if !films::any(self.scene, camera) {
            return self.mix.read(exr);
        }
        let pose = |frame: &str| {
            let i = self.baked.frames.iter().position(|f| f == frame);
            i.map(|i| sample.world_se3_frame[i])
                .ok_or_else(|| anyhow!("frame `{frame}` is not in the baked scenario"))
        };
        let rect = |target: &str| {
            let target = self.job.targets.iter().find(|t| t.id == target)?;
            Some(target.surface.as_ref()?.cover.as_ref()?.rect_m)
        };
        let view = FilmedView::new(self.scene, camera, canonical, pose, rect)?;
        let depth = read_exr_passes(exr)?.depth;
        Ok(view.apply(&self.mix.read_branches(exr)?, &depth))
    }
}
