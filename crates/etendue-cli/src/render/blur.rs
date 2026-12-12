//! The blur of a photometric render (P25b): each camera the photometric document names under
//! `blur` has its image blurred before the falloff and the sensor (etendue-synth `blur`).
//!
//! Per image: the canonical render is resampled at the remap's sub-pixels (the supersampling's
//! taps), every pixel's defocus PSF is taken from the scene point it sees — on a flat target's
//! paper, the target's plane (exact, its pupil filled as a Lambertian surface fills it);
//! elsewhere the render's depth pass (its pupil filled uniformly) — and the operator blurs the
//! sub-pixels and integrates them over each pixel. The automatic exposure surveys the sharp
//! images: the blur moves light, it adds none.

use anyhow::{Context, Result, bail};
use etendue_core::from_scene::camera_optics;
use etendue_scene::{BakedSample, CameraSpec, SceneSpec};
use etendue_synth::RemapLut;
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface, remap_depth, remap_subpixels};
use etendue_synth::images::{LinearImage, RenderPasses};
use etendue_synth::job::flat_half_size_m;
use etendue_synth::photometry::Photometric;
use etendue_synth::ringgrid::TargetPrints;
use nalgebra::Isometry3;

/// One camera's blur over a run.
pub struct CameraBlur {
    camera: BlurCamera,
    operator: BlurOperator,
}

/// The blurred cameras of a run, and the flat targets they may see.
pub struct Blurs {
    cameras: Vec<(String, CameraBlur)>,
    /// Each flat target's id and half extent (m).
    targets: Vec<(String, [f64; 2])>,
}

impl Blurs {
    /// The blur of every camera in `selected` that `settings` names (a camera of the scene that
    /// is not rendered is skipped).
    ///
    /// # Errors
    ///
    /// If `settings` names a camera the scene does not have, or a camera's blur optics are
    /// invalid.
    pub fn new(
        scene: &SceneSpec,
        prints: &TargetPrints,
        selected: &[&CameraSpec],
        settings: &Photometric,
    ) -> Result<Self> {
        let mut cameras = Vec::new();
        for (id, blur) in &settings.blur {
            if !scene.cameras.iter().any(|c| &c.id == id) {
                bail!(
                    "the photometric document blurs camera `{id}`, which the scene does not have"
                );
            }
            let Some(spec) = selected.iter().find(|c| &c.id == id) else {
                continue;
            };
            let k = &spec.params.intrinsics;
            let optics = camera_optics(&blur.optics, [k.cx, k.cy])
                .with_context(|| format!("camera `{id}`'s blur optics"))?;
            let camera =
                BlurCamera::new(optics, &spec.params, spec.resolution[0], spec.resolution[1])
                    .with_context(|| format!("camera `{id}`'s blur"))?;
            ensure_floor(blur.floor_sigma_px, id)?;
            let sigma =
                camera.gaussian_sigma_px(settings.wavelength_nm * 1e-9, blur.floor_sigma_px);
            cameras.push((
                id.clone(),
                CameraBlur {
                    camera,
                    operator: BlurOperator::new(sigma),
                },
            ));
        }
        let mut targets = Vec::new();
        for t in &scene.targets {
            if let Some(half) = flat_half_size_m(t, prints.get(&t.id))? {
                targets.push((t.id.clone(), half));
            }
        }
        Ok(Self { cameras, targets })
    }

    /// Camera `id`'s blur, if it has one.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&CameraBlur> {
        self.cameras.iter().find(|(c, _)| c == id).map(|(_, b)| b)
    }

    /// The flat targets in camera `world_se3_camera`'s frame at `sample`; `frame_of` gives a
    /// frame's index.
    ///
    /// # Errors
    ///
    /// What `frame_of` returns.
    pub fn surfaces(
        &self,
        sample: &BakedSample,
        world_se3_camera: &Isometry3<f64>,
        frame_of: impl Fn(&str) -> Result<usize>,
    ) -> Result<Vec<BlurSurface>> {
        let camera_se3_world = world_se3_camera.inverse();
        self.targets
            .iter()
            .map(|(id, half)| {
                Ok(BlurSurface {
                    camera_se3_surface: camera_se3_world * sample.world_se3_frame[frame_of(id)?],
                    half_size_m: *half,
                })
            })
            .collect()
    }
}

fn ensure_floor(sigma: f64, id: &str) -> Result<()> {
    if !(sigma.is_finite() && sigma >= 0.0) {
        bail!("camera `{id}`: the blur floor σ must be ≥ 0, got {sigma}");
    }
    Ok(())
}

impl CameraBlur {
    /// The canonical `render` (and its `passes`' depth) resampled through `lut` at `taps × taps`
    /// sub-pixels, blurred over `surfaces` and the depth, and integrated over each pixel.
    ///
    /// # Errors
    ///
    /// If the depth pass does not match the render, or the operator refuses the image.
    pub fn apply(
        &self,
        render: &LinearImage,
        passes: &RenderPasses,
        lut: &RemapLut,
        taps: u32,
        surfaces: &[BlurSurface],
    ) -> Result<LinearImage> {
        if (passes.width, passes.height) != (render.width, render.height) {
            bail!(
                "a {}×{} depth pass for a {}×{} render",
                passes.width,
                passes.height,
                render.width,
                render.height
            );
        }
        let taps = taps.max(1);
        let depth = remap_depth(&passes.depth, passes.width, passes.height, lut);
        let (field, _) = self.camera.field(surfaces, Some(&depth))?;
        let fine = remap_subpixels(render, lut, taps);
        Ok(self.operator.apply_supersampled(&fine, &field, taps)?)
    }
}
