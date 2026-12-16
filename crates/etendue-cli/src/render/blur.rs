//! The blur of a photometric render (P25b): each camera the photometric document names under
//! `blur` has its image blurred before the falloff and the sensor (etendue-synth `blur`).
//!
//! A blurred camera's canonical render covers its frame and a margin around it
//! (`blur.<camera>.margin_px`), so the light the blur brings into the frame from beyond it is in
//! the render. Per image: the canonical render is resampled at the remap's sub-pixels (the
//! supersampling's taps) over the frame and the margin, every pixel's defocus PSF is taken from
//! the scene point it sees — on a flat target's paper, the target's plane (exact, its pupil filled
//! as a Lambertian surface fills it); elsewhere the render's depth pass (its pupil filled
//! uniformly) — and the operator blurs the sub-pixels, integrates them over each pixel and keeps
//! the frame. The automatic exposure surveys the sharp images: the blur moves light, it adds
//! none.

use anyhow::{Context, Result, bail};
use etendue_core::from_scene::camera_optics;
use std::collections::BTreeMap;

use etendue_scene::{BakedSample, CameraSpec, OpticsSpec, SceneSpec};
use etendue_synth::blur::{BlurCamera, BlurOperator, BlurSurface, remap_depth, remap_subpixels};
use etendue_synth::images::{LinearImage, RenderPasses};
use etendue_synth::job::flat_half_size_m;
use etendue_synth::photometry::Photometric;
use etendue_synth::ringgrid::TargetPrints;
use etendue_synth::{CanonicalCamera, RemapLut, remap_lut};
use nalgebra::Isometry3;
use vision_calibration_core::CameraParams;

/// One camera's blur over a run.
pub struct CameraBlur {
    camera: BlurCamera,
    operator: BlurOperator,
    /// The pixels around the frame the render covers.
    margin: u32,
    /// The camera's model and size over the frame and the margin.
    wide: (CameraParams, [u32; 2]),
    /// The remap of the frame and the margin, once the canonical camera is chosen.
    lut: Option<RemapLut>,
}

/// The blurred cameras of a run, and the flat targets they may see.
pub struct Blurs {
    cameras: Vec<(String, CameraBlur)>,
    /// Each flat target's id and half extent (m).
    targets: Vec<(String, [f64; 2])>,
}

impl Blurs {
    /// The blur of every camera in `selected` that `settings` names (a camera of the scene that
    /// is not rendered is skipped). `scene_optics` are the optics the scene gives its cameras
    /// (`Loaded::optics`).
    ///
    /// # Errors
    ///
    /// If `settings` names a camera the scene does not have, a camera has no optics for its blur
    /// or blur optics of another pixel pitch than its own, or a camera's blur optics are invalid.
    pub fn new(
        scene: &SceneSpec,
        scene_optics: &BTreeMap<String, OpticsSpec>,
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
            // The camera's own optics: its scene's, else the photometric document's.
            // (A loaded scene keeps them apart from its cameras, which hold the derived pinhole.)
            let own = scene_optics.get(id).or_else(|| settings.optics.get(id));
            let optics_spec = match (&blur.optics, own) {
                (Some(o), Some(own))
                    if (o.sensor.pixel_pitch_m - own.sensor.pixel_pitch_m).abs()
                        > 1e-12 * own.sensor.pixel_pitch_m =>
                {
                    bail!(
                        "camera `{id}`: the blur optics' pixel pitch {} m is not the camera's {} m",
                        o.sensor.pixel_pitch_m,
                        own.sensor.pixel_pitch_m
                    )
                }
                (Some(o), _) => o,
                (None, Some(own)) => own,
                (None, None) => bail!(
                    "camera `{id}` has no optics for its blur: give them in its scene, under the \
                     photometric document's `optics`, or as `blur.{id}.optics`"
                ),
            };
            let k = &spec.params.intrinsics;
            let optics = camera_optics(optics_spec, [k.cx, k.cy])
                .with_context(|| format!("camera `{id}`'s blur optics"))?;
            ensure_floor(blur.floor_sigma_px, id)?;
            let [w, h] = spec.resolution;
            let margin = blur.margin_px;
            let camera = BlurCamera::with_margin(&optics, &spec.params, w, h, margin)
                .with_context(|| format!("camera `{id}`'s blur"))?;
            let sigma =
                camera.gaussian_sigma_px(settings.wavelength_nm * 1e-9, blur.floor_sigma_px);
            let mut wide = spec.params.clone();
            wide.intrinsics.cx += f64::from(margin);
            wide.intrinsics.cy += f64::from(margin);
            cameras.push((
                id.clone(),
                CameraBlur {
                    camera,
                    operator: BlurOperator::new(sigma),
                    margin,
                    wide: (wide, [w + 2 * margin, h + 2 * margin]),
                    lut: None,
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

    /// What camera `id`'s canonical render must cover: its model and size over the frame and the
    /// margin, if it is blurred.
    #[must_use]
    pub fn coverage(&self, id: &str) -> Option<(&CameraParams, [u32; 2])> {
        self.get(id).map(|b| (&b.wide.0, b.wide.1))
    }

    /// Tabulate camera `id`'s remap over the frame and the margin from `canonical`, which must
    /// cover them ([`Blurs::coverage`]).
    ///
    /// # Errors
    ///
    /// If the remap does not tabulate.
    pub fn set_canonical(&mut self, id: &str, canonical: &CanonicalCamera) -> Result<()> {
        if let Some((_, b)) = self.cameras.iter_mut().find(|(c, _)| c == id) {
            b.lut = Some(remap_lut(&b.wide.0, b.wide.1, canonical)?);
        }
        Ok(())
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

/// The depth (m) [`CameraBlur::check_reach`] puts every pixel no flat target covers at: far enough
/// that the defocus there is the limit at infinity to well under a pixel.
const FAR_DEPTH_M: f32 = 1.0e4;

impl CameraBlur {
    /// Refuse, before anything is rendered, an image whose blur could reach farther beyond the
    /// frame than the margin: the flat targets `surfaces` (their planes, exact) with every other
    /// pixel at infinity. That bounds every surface the render can show at or beyond half the
    /// focus distance: behind the focus the footprint grows with depth toward its limit at
    /// infinity, and in front of it `|1/z − 1/z_f| ≤ 1/z_f` (the value at infinity) down to
    /// `z_f / 2`. A surface nearer than that (none in a replay's cell, whose table lies in the
    /// cameras' plane) is caught after the render, by [`CameraBlur::apply`].
    ///
    /// # Errors
    ///
    /// The blur's reach past the margin, or the field's.
    pub fn check_reach(&self, surfaces: &[BlurSurface]) -> Result<()> {
        let [w, h] = self.camera.size();
        let far = vec![FAR_DEPTH_M; w as usize * h as usize];
        let (field, _) = self.camera.field(surfaces, Some(&far))?;
        let reach = self.operator.reach_px(&field);
        if reach > f64::from(self.margin) {
            bail!(
                "the blur could reach {reach:.1} px beyond the frame (the targets, and whatever \
                 lies behind them at its farthest), past its margin of {} px: raise the camera's \
                 `blur.margin_px` to at least {} (checked before rendering)",
                self.margin,
                reach.ceil()
            );
        }
        Ok(())
    }

    /// The canonical `render` (and its `passes`' depth) resampled at `taps × taps` sub-pixels over
    /// the frame and the margin, blurred over `surfaces` and the depth, integrated over each pixel
    /// and cropped to the frame.
    ///
    /// # Errors
    ///
    /// If the canonical camera was not set ([`Blurs::set_canonical`]), the depth pass does not
    /// match the render, the blur reaches beyond the margin, or the operator refuses the image.
    pub fn apply(
        &self,
        render: &LinearImage,
        passes: &RenderPasses,
        taps: u32,
        surfaces: &[BlurSurface],
    ) -> Result<LinearImage> {
        let Some(lut) = &self.lut else {
            bail!("the blur's canonical camera is not set");
        };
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
        let reach = self.operator.reach_px(&field);
        if reach > f64::from(self.margin) {
            bail!(
                "the blur reaches {reach:.1} px beyond the frame, past its margin of {} px: raise \
                 the camera's `blur.margin_px`",
                self.margin
            );
        }
        let fine = remap_subpixels(render, lut, taps);
        Ok(self
            .operator
            .apply_with_margin(&fine, &field, taps, self.margin)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::OpticsSpec;
    use serde_json::json;

    /// A 320×240 camera (f 8 mm, f/2, 5 µm pixels) focused at 0.2 m, its blur over `margin` px.
    fn camera(margin: u32) -> CameraBlur {
        let params: CameraParams = serde_json::from_value(json!({
            "projection": {"type": "pinhole"},
            "distortion": {"type": "none"},
            "sensor": {"type": "identity"},
            "intrinsics": {"fx": 1600.0, "fy": 1600.0, "cx": 160.0, "cy": 120.0}
        }))
        .unwrap();
        let spec: OpticsSpec = serde_json::from_value(json!({
            "sensor": {"name": "test", "pixel_pitch_m": 5e-6},
            "lens": {
                "name": "ideal",
                "focal_length_m": 0.008,
                "f_number": 2.0,
                "principal_gap_m": 0.0,
                "entrance_pupil_m": 0.0,
                "focusing": {"type": "unit"}
            },
            "focus_distance_m": 0.2
        }))
        .unwrap();
        let optics = camera_optics(&spec, [160.0, 120.0]).unwrap();
        let camera = BlurCamera::with_margin(&optics, &params, 320, 240, margin).unwrap();
        let sigma = camera.gaussian_sigma_px(500e-9, 0.0);
        CameraBlur {
            camera,
            operator: BlurOperator::new(sigma),
            margin,
            wide: (params, [320 + 2 * margin, 240 + 2 * margin]),
            lut: None,
        }
    }

    /// A target filling the view, square to the axis at `z` m.
    fn target(z: f64) -> BlurSurface {
        BlurSurface {
            camera_se3_surface: Isometry3::translation(0.0, 0.0, z),
            half_size_m: [1.0, 1.0],
        }
    }

    #[test]
    fn a_target_blurred_past_the_margin_is_refused_before_rendering() {
        // In focus and filling the view: well within the default margin.
        camera(32).check_reach(&[target(0.2)]).unwrap();
        // Far out of focus, its blur reaches past a small margin, not past a large one.
        let far = [target(0.6)];
        let e = camera(8).check_reach(&far).unwrap_err().to_string();
        assert!(e.contains("before rendering"), "{e}");
        camera(256).check_reach(&far).unwrap();
    }

    #[test]
    fn what_lies_behind_a_small_target_is_bounded_at_infinity() {
        // A target in focus covering only the middle of the view, sharp itself: the rest of the
        // frame may show anything behind it, bounded by the blur at infinity (f 8 mm at f/2,
        // focused at 0.2 m: a disc 32 px across), which an 8 px margin does not hold.
        let small = BlurSurface {
            camera_se3_surface: Isometry3::translation(0.0, 0.0, 0.2),
            half_size_m: [0.005, 0.005],
        };
        let e = camera(8).check_reach(&[small]).unwrap_err().to_string();
        assert!(e.contains("behind them"), "{e}");
        camera(32).check_reach(&[small]).unwrap();
    }
}
