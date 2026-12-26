//! `etendue render --photometric photometric.json` (P24c): the render's radiance to digital
//! numbers through the camera equation, a library sensor part and an exposure, instead of a
//! hand-set `electrons_per_unit` (etendue-synth `photometry`).
//!
//! Per camera, once: its physical camera from the scene's optics, the rate on the axis and the
//! falloff map. An automatic exposure reads every image of the camera first (one exposure per
//! camera for the whole run). Each image is then multiplied by the falloff and exposed, and
//! `photometric_report.json` records the exposure, the rate and the saturation per camera.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use etendue_scene::{CameraSpec, SensorPart};
use etendue_synth::images::LinearImage;
use etendue_synth::photometry::{
    AUTO_PERCENTILE, BrightTail, CameraPhotometry, Exposure, LaserFrame, Photometric,
    ResolvedExposure, apply_falloff, response, saturated_pixels,
};
use etendue_synth::sensor::{RawImage, SensorModel};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::PIXEL_CENTRE;
use crate::load::{Loaded, read_json};

/// The file [`Cameras::write_report`] writes in the output directory.
pub const REPORT: &str = "photometric_report.json";

/// Where a photometric document finds its sensor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SensorSource {
    /// A library item file that holds a sensor (`library/sensors/<id>.json`), relative to the
    /// document.
    File(PathBuf),
    /// The sensor itself.
    Part(SensorPart),
}

/// The document `--photometric` reads: the sensor (inline or a library file), the wavelength,
/// the lens's transmission, the exposure and the readout.
pub type PhotometricDocument = Photometric<SensorSource>;

/// Read the photometric document at `path` and its sensor.
///
/// # Errors
///
/// If a file does not read or parse, or the library file holds no sensor.
pub fn read(path: &Path) -> Result<Photometric> {
    let doc: PhotometricDocument = read_json(path, "photometric document")?;
    let dir = path.parent().unwrap_or(Path::new("."));
    doc.try_map_sensor(|source| sensor_of(source, dir))
}

/// Whether `settings` fit the cameras of `loaded` as a render of every one of them would find:
/// each camera's optics (its scene's, else the document's), and the blur of every camera the
/// document names (`etendue project check` checks a cell's own document with it).
///
/// # Errors
///
/// What the render would fail on: a camera without optics, optics the document must not name,
/// the blur of a camera the scene does not have, or blur optics that do not fit their camera.
pub fn check(loaded: &Loaded, settings: &Photometric) -> Result<()> {
    let cameras: Vec<&CameraSpec> = loaded.scene.cameras.iter().collect();
    Cameras::new(loaded, &cameras, &vec![1; cameras.len()], settings)?;
    if !settings.blur.is_empty() {
        super::blur::Blurs::new(
            &loaded.scene,
            &loaded.optics,
            &loaded.prints,
            &cameras,
            settings,
            None,
        )?;
    }
    Ok(())
}

/// The sensor `source` names, a library file read relative to `dir`.
///
/// # Errors
///
/// If the file does not read or parse, or holds no sensor.
pub fn sensor_of(source: SensorSource, dir: &Path) -> Result<SensorPart> {
    match source {
        SensorSource::Part(part) => Ok(part),
        SensorSource::File(file) => {
            let item = crate::library::read_item_file(&dir.join(file))?;
            item.1
                .sensor
                .with_context(|| format!("{}: holds no sensor", item.0.display()))
        }
    }
}

/// One camera's photometric sensor over a run.
struct Camera {
    id: String,
    photometry: CameraPhotometry,
    falloff: Vec<f32>,
    tail: Option<BrightTail>,
    exposure: Option<ResolvedExposure>,
    model: Option<SensorModel>,
    /// The laser images' own sensor model (the document's `laser_frame`).
    laser_model: Option<SensorModel>,
    /// Pixels exposed and saturated, in scene images and in laser images.
    counts: [[usize; 2]; 2],
}

/// The photometric sensors of a render's cameras.
pub struct Cameras {
    settings: Photometric,
    cameras: Vec<Camera>,
}

impl Cameras {
    /// The cameras of `selected` behind `settings`, each to take `images[i]` images: their
    /// physical cameras and falloff maps.
    ///
    /// # Errors
    ///
    /// If a camera has no optics, or `settings` do not fit it.
    pub fn new(
        loaded: &Loaded,
        selected: &[&CameraSpec],
        images: &[usize],
        settings: &Photometric,
    ) -> Result<Self> {
        let auto = matches!(settings.exposure, Exposure::Auto { .. });
        if let Some(id) = settings
            .optics
            .keys()
            .find(|id| loaded.optics.contains_key(*id))
        {
            bail!(
                "camera `{id}` has optics in its scene: the photometric document's must not name it"
            );
        }
        let mut cameras = Vec::with_capacity(selected.len());
        for (c, &n) in selected.iter().zip(images) {
            let optics = loaded
                .optics
                .get(&c.id)
                .or_else(|| settings.optics.get(&c.id))
                .with_context(|| {
                    format!(
                        "camera `{}` has no optics: a photometric render needs its f-number and \
                         focus (in the scene, or the photometric document's `optics`)",
                        c.id
                    )
                })?;
            let photometry = CameraPhotometry::new(settings, optics, &c.params)
                .with_context(|| format!("camera `{}`", c.id))?;
            let falloff = photometry.falloff_map(c.resolution, PIXEL_CENTRE);
            let pixels = falloff.len() * n;
            let laser_model = photometry.laser_sensor_model();
            let mut camera = Camera {
                id: c.id.clone(),
                photometry,
                falloff,
                tail: auto.then(|| BrightTail::new(AUTO_PERCENTILE, pixels)),
                exposure: None,
                model: None,
                laser_model,
                counts: [[0; 2]; 2],
            };
            if !auto {
                camera.resolve();
            }
            cameras.push(camera);
        }
        Ok(Self {
            settings: settings.clone(),
            cameras,
        })
    }

    /// Whether laser images have their own exposure (the document's `laser_frame`): the scene's
    /// light is then left as it is in them.
    #[must_use]
    pub fn has_laser_frame(&self) -> bool {
        self.settings.laser_frame.is_some()
    }

    /// Whether the exposures wait for every image ([`Exposure::Auto`]).
    #[must_use]
    pub fn needs_survey(&self) -> bool {
        self.cameras.iter().any(|c| c.model.is_none())
    }

    fn camera(&mut self, id: &str) -> Result<&mut Camera> {
        self.cameras
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(|| anyhow!("camera `{id}` has no photometric sensor"))
    }

    /// Survey one of `camera`'s scene images for its automatic exposure.
    ///
    /// # Errors
    ///
    /// For a camera that is not rendered.
    pub fn survey(&mut self, camera: &str, mut image: LinearImage) -> Result<()> {
        let weights = self.settings.rgb_weights;
        let c = self.camera(camera)?;
        apply_falloff(&mut image.rgb, &c.falloff);
        if let Some(tail) = &mut c.tail {
            tail.push(response(&image.rgb, &weights).map(|r| r as f32));
        }
        Ok(())
    }

    /// Settle every exposure after the survey.
    pub fn resolve(&mut self) {
        for c in &mut self.cameras {
            if c.model.is_none() {
                c.resolve();
            }
        }
    }

    /// Expose one of `camera`'s images (a laser image if `laser`): falloff, then the sensor.
    ///
    /// # Errors
    ///
    /// For a camera that is not rendered, before [`Cameras::resolve`], or for an image of the
    /// wrong size.
    pub fn expose(
        &mut self,
        camera: &str,
        mut image: LinearImage,
        laser: bool,
        frame: u64,
    ) -> Result<RawImage> {
        let c = self.camera(camera)?;
        let scene_model = c
            .model
            .as_ref()
            .ok_or_else(|| anyhow!("camera `{camera}`: the exposure is not resolved"))?;
        // A laser image has its own exposure when the document gives one.
        let model = c
            .laser_model
            .as_ref()
            .filter(|_| laser)
            .unwrap_or(scene_model);
        if image.rgb.len() != 3 * c.falloff.len() {
            bail!("camera `{camera}`: an image of the wrong size");
        }
        apply_falloff(&mut image.rgb, &c.falloff);
        let counts = &mut c.counts[usize::from(laser)];
        counts[0] += c.falloff.len();
        counts[1] += saturated_pixels(model, &image.rgb);
        Ok(model.expose(&image.rgb, image.width, image.height, frame)?)
    }

    /// The report of the run so far.
    #[must_use]
    pub fn report(&self) -> PhotometricReport {
        let fraction = |[n, s]: [usize; 2]| (n > 0).then_some(s as f64 / n as f64);
        PhotometricReport {
            wavelength_nm: self.settings.wavelength_nm,
            lens_transmission: self.settings.lens_transmission,
            exposure: self.settings.exposure,
            laser_frame: self.settings.laser_frame,
            cameras: self
                .cameras
                .iter()
                .map(|c| {
                    let p = &c.photometry;
                    let bright_radiance = c.tail.as_ref().and_then(BrightTail::value);
                    let exposure = c.exposure.unwrap_or_else(|| p.exposure(bright_radiance));
                    let model = c
                        .model
                        .clone()
                        .unwrap_or_else(|| p.sensor_model(exposure.exposure_s));
                    CameraReport {
                        camera: c.id.clone(),
                        exposure,
                        bright_radiance,
                        qe: p.sensor().qe,
                        working_f_number: p.camera().optics().working_f_number(),
                        electrons_per_radiance_s: p.electrons_per_radiance_s(),
                        min_falloff: c.falloff.iter().copied().fold(1.0, f32::min).into(),
                        electrons_per_unit: model.electrons_per_unit,
                        dark_electrons: model.dark_electrons,
                        gain_dn_per_electron: model.gain_dn_per_electron,
                        bits: model.bits,
                        saturated_fraction: fraction(c.counts[0]),
                        laser_saturated_fraction: fraction(c.counts[1]),
                    }
                })
                .collect(),
        }
    }

    /// Write [`Cameras::report`] to `dir`/[`REPORT`].
    ///
    /// # Errors
    ///
    /// If the file cannot be written.
    pub fn write_report(&self, dir: &Path) -> Result<()> {
        let path = dir.join(REPORT);
        std::fs::write(&path, serde_json::to_string_pretty(&self.report())? + "\n")
            .with_context(|| format!("writing {}", path.display()))
    }
}

impl Camera {
    fn resolve(&mut self) {
        let exposure = self
            .photometry
            .exposure(self.tail.as_ref().and_then(BrightTail::value));
        self.model = Some(self.photometry.sensor_model(exposure.exposure_s));
        self.exposure = Some(exposure);
    }
}

/// `photometric_report.json`: what a photometric render exposed with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhotometricReport {
    /// The wavelength the scene was lit at, nanometres.
    pub wavelength_nm: f64,
    /// The lens's transmission.
    pub lens_transmission: f64,
    /// The exposure the document asked for.
    pub exposure: Exposure,
    /// The laser images' own exposure, when the document gave one (they then keep the scene's
    /// light undimmed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_frame: Option<LaserFrame>,
    /// Per rendered camera.
    pub cameras: Vec<CameraReport>,
}

/// One camera of a [`PhotometricReport`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraReport {
    /// The camera's id.
    pub camera: String,
    /// The exposure every image of the camera was taken at, and whether an automatic one was
    /// clamped.
    pub exposure: ResolvedExposure,
    /// An automatic exposure's reference: the 99.9th percentile of the camera's radiance times
    /// its falloff over the run, W/(m²·sr).
    pub bright_radiance: Option<f64>,
    /// The quantum efficiency at the wavelength.
    pub qe: f64,
    /// The working f-number at the focus setting.
    pub working_f_number: f64,
    /// Electrons per second per unit radiance (W/(m²·sr)) at the principal point.
    pub electrons_per_radiance_s: f64,
    /// The smallest relative illumination over the image (the falloff at its darkest pixel).
    pub min_falloff: f64,
    /// The sensor model's electrons per unit radiance at the exposure.
    pub electrons_per_unit: f64,
    /// Dark electrons per exposure.
    pub dark_electrons: f64,
    /// Conversion gain, DN per electron.
    pub gain_dn_per_electron: f64,
    /// ADC bit depth.
    pub bits: u32,
    /// The share of the scene images' pixels whose mean signal fills the well (absent without
    /// images).
    pub saturated_fraction: Option<f64>,
    /// The same over the laser images (absent without laser images).
    pub laser_saturated_fraction: Option<f64>,
}
