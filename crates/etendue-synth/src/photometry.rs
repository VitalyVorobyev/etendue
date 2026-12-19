//! A photometric sensor (P24c): the [`SensorModel`] of a library sensor part behind a camera's
//! lens, built from physical quantities instead of a hand-set `electrons_per_unit`.
//!
//! The render is scene radiance in W/(m²·sr). A pixel imaging radiance `L` collects
//!
//! ```text
//! e = L · RI(pixel) · r · t + i_dark · t
//! ```
//!
//! electrons over the exposure `t`:
//! - `r` is the rate on the axis, `etendue_core::photometry::electrons_per_radiance_s`: QE at the
//!   wavelength, lens transmission, working f-number, pixel area and photon energy;
//! - `RI` is the camera's relative illumination (falloff), [`CameraPhotometry::falloff_map`];
//! - `i_dark` is the part's dark current.
//!
//! The model is then `SensorModel { electrons_per_unit: r·t, dark_electrons: i_dark·t, … }`, so
//! the noise chain, quantisation and their P4-6 gate are unchanged. The image is multiplied by the
//! falloff before it is exposed.
//!
//! One exposure serves a camera's whole run, as in a real fixed-exposure capture. [`Exposure::Auto`]
//! chooses it from every image the camera takes ([`BrightTail`], [`CameraPhotometry::exposure`]).

use std::collections::BTreeMap;

use etendue_core::from_scene::physical_camera;
use etendue_core::optics::PhysicalCamera;
use etendue_core::photometry::{electrons_per_radiance_s, relative_illumination};
use etendue_core::radiometry::{SensorNoise, qe_at};
use etendue_scene::{OpticsSpec, SensorPart};
use nalgebra::Point2;
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraParams;

use crate::sensor::{SensorModel, rec709};
use crate::{Error, PixelCentre, Result};

/// The share of the full well [`Exposure::Auto`] fills by default.
pub const DEFAULT_FILL: f64 = 0.7;

/// The percentile of a camera's pixels that [`Exposure::Auto`] exposes for: a high one rather than
/// the maximum, so a specular glint does not set the exposure.
pub const AUTO_PERCENTILE: f64 = 0.999;

/// The ADC bit depth when the document gives none.
pub const DEFAULT_BITS: u32 = 12;

fn default_fill() -> f64 {
    DEFAULT_FILL
}

fn unit() -> f64 {
    1.0
}

/// How long the sensor integrates.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Exposure {
    /// One exposure time.
    Fixed {
        /// Seconds.
        exposure_s: f64,
    },
    /// The exposure at which the [`AUTO_PERCENTILE`] of a camera's pixels, over every image of the
    /// run, reaches `fill` of the full well; clamped to `[min_s, max_s]`.
    Auto {
        /// Share of the full well, in `(0, 1]` ([`DEFAULT_FILL`]).
        #[serde(default = "default_fill")]
        fill: f64,
        /// The shortest exposure, seconds.
        min_s: f64,
        /// The longest exposure, seconds.
        max_s: f64,
    },
}

/// A photometric sensor: a sensor part, the light's wavelength, the lens's transmission, the
/// exposure, and the readout that the part does not give. `S` is the sensor: a [`SensorPart`], or
/// what a document names it by (the CLI reads a library file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Photometric<S = SensorPart> {
    /// The sensor: pitch, full well, read noise, QE, dark current.
    pub sensor: S,
    /// The wavelength the scene is lit at, nanometres: the QE and the photon energy (the model is
    /// monochromatic).
    pub wavelength_nm: f64,
    /// The lens's transmission, in `(0, 1]` (1 by default).
    #[serde(default = "unit")]
    pub lens_transmission: f64,
    /// The exposure.
    pub exposure: Exposure,
    /// ADC bit depth, 1 … 16 ([`DEFAULT_BITS`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<u32>,
    /// Conversion gain, DN per electron. By default the full well reaches the top code:
    /// `(2^bits − 1 − black_level_dn) / well_depth_e`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain_dn_per_electron: Option<f64>,
    /// Black level, DN (0 by default).
    #[serde(default)]
    pub black_level_dn: f64,
    /// Photo-response non-uniformity, as [`SensorModel::prnu`] (0 by default).
    #[serde(default)]
    pub prnu: f64,
    /// The mono response to the render's linear RGB, as [`SensorModel::rgb_weights`] (Rec. 709
    /// luminance by default; a grey radiance passes unchanged).
    #[serde(default = "rec709")]
    pub rgb_weights: [f64; 3],
    /// Seed of the fixed pattern and of the temporal noise, as [`SensorModel::seed`].
    #[serde(default)]
    pub seed: u64,
    /// A noise-free linear sensor, as [`SensorModel::noiseless`]: no shot, dark-current or read
    /// noise (`prnu` still applies). False by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub noiseless: bool,
    /// The optics of cameras whose scene gives none, by camera id: a calibrated camera keeps its
    /// calibrated model (`fx ≠ fy`) with no optics in the scene, and the camera equation takes
    /// its f-number, focus and pitch from here (`etendue real replay`, P24d). A camera with
    /// optics in its scene must not be named.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub optics: BTreeMap<String, OpticsSpec>,
    /// The blur of cameras, by camera id (P25b): each named camera's image is blurred before the
    /// sensor by its optics' defocus over the scene's depth, diffraction at `wavelength_nm` and
    /// a floor ([`CameraBlur`]). A camera not named stays sharp, as with no `blur` at all.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blur: BTreeMap<String, CameraBlur>,
    /// The exposure of laser images, when it is not the scene images' (P27). Absent, a laser
    /// image is its scene image's exposure with the scene's light dimmed by the render's laser
    /// ambient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser_frame: Option<LaserFrame>,
}

/// A laser image's own exposure: a second, short frame of each camera with its laser on and the
/// scene's light as it is (not dimmed).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LaserFrame {
    /// Exposure time, seconds.
    pub exposure_s: f64,
    /// Analogue gain relative to the scene images': the conversion gain (DN per electron) is
    /// multiplied by it, so the top code is reached at `1 / gain` of the well (1 by default).
    #[serde(default = "unit")]
    pub gain: f64,
}

/// A camera's blur (P25b). The camera still projects with its model; its optics give only how a
/// point's light spreads about its pixel (`etendue_synth::blur`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CameraBlur {
    /// The optics of the blur: the lens (its pupil magnification by its entrance pupil), its
    /// focus from the image-plane datum, the sensor's physical tilt and pitch. By default the
    /// camera's own (its scene optics, else this document's `optics`); given here, they override
    /// them for the blur only (`etendue real replay`'s lens of another pupil magnification), with
    /// the camera's pixel pitch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optics: Option<OpticsSpec>,
    /// The camera's blur floor beyond defocus and diffraction, σ in pixels (0 by default).
    #[serde(default)]
    pub floor_sigma_px: f64,
    /// How far beyond the frame the render reaches for the light the blur brings into it, px.
    /// Given, it binds: an image whose blur reaches farther is refused. Absent, the render takes
    /// [`DEFAULT_BLUR_MARGIN_PX`], or the farthest the blur reaches over the render's views when
    /// that is more (P29 step 1d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_px: Option<u32>,
}

/// The least margin a [`CameraBlur`] without `margin_px` is rendered with: the reach of a defocus
/// σ of about 12 px.
pub const DEFAULT_BLUR_MARGIN_PX: u32 = 32;

impl CameraBlur {
    /// The optics of camera `id`'s blur: these settings' own, else `own`, the camera's (its
    /// scene's, else the photometric document's `optics`). Checks the floor too.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a floor σ that is negative or not finite, blur optics of
    /// another pixel pitch than the camera's, or no optics at all.
    pub fn optics_for<'a>(
        &'a self,
        id: &str,
        own: Option<&'a OpticsSpec>,
    ) -> Result<&'a OpticsSpec> {
        let sigma = self.floor_sigma_px;
        if !(sigma.is_finite() && sigma >= 0.0) {
            return Err(Error::InvalidInput(format!(
                "camera `{id}`: the blur floor σ must be ≥ 0, got {sigma}"
            )));
        }
        match (&self.optics, own) {
            (Some(o), Some(own))
                if (o.sensor.pixel_pitch_m - own.sensor.pixel_pitch_m).abs()
                    > 1e-12 * own.sensor.pixel_pitch_m =>
            {
                Err(Error::InvalidInput(format!(
                    "camera `{id}`: the blur optics' pixel pitch {} m is not the camera's {} m",
                    o.sensor.pixel_pitch_m, own.sensor.pixel_pitch_m
                )))
            }
            (Some(o), _) => Ok(o),
            (None, Some(own)) => Ok(own),
            (None, None) => Err(Error::InvalidInput(format!(
                "camera `{id}` has no optics for its blur: give them in its scene, under the \
                 photometric document's `optics`, or as `blur.{id}.optics`"
            ))),
        }
    }
}

impl<S> Photometric<S> {
    /// The same settings with the sensor `f(sensor)`.
    ///
    /// # Errors
    ///
    /// What `f` returns.
    pub fn try_map_sensor<T, E>(
        self,
        f: impl FnOnce(S) -> std::result::Result<T, E>,
    ) -> std::result::Result<Photometric<T>, E> {
        Ok(Photometric {
            sensor: f(self.sensor)?,
            wavelength_nm: self.wavelength_nm,
            lens_transmission: self.lens_transmission,
            exposure: self.exposure,
            bits: self.bits,
            gain_dn_per_electron: self.gain_dn_per_electron,
            black_level_dn: self.black_level_dn,
            prnu: self.prnu,
            rgb_weights: self.rgb_weights,
            seed: self.seed,
            noiseless: self.noiseless,
            optics: self.optics,
            blur: self.blur,
            laser_frame: self.laser_frame,
        })
    }
}

fn bad<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::InvalidInput(format!(
        "photometric sensor: {}",
        message.into()
    )))
}

fn positive(name: &str, x: f64) -> Result<()> {
    if x.is_finite() && x > 0.0 {
        Ok(())
    } else {
        bad(format!("{name} must be positive, got {x}"))
    }
}

impl Photometric {
    fn check(&self) -> Result<()> {
        positive("wavelength_nm", self.wavelength_nm)?;
        if !(self.lens_transmission > 0.0 && self.lens_transmission <= 1.0) {
            return bad("lens_transmission must be in (0, 1]");
        }
        match self.exposure {
            Exposure::Fixed { exposure_s } => positive("exposure_s", exposure_s)?,
            Exposure::Auto { fill, min_s, max_s } => {
                if !(fill > 0.0 && fill <= 1.0) {
                    return bad("fill must be in (0, 1]");
                }
                positive("min_s", min_s)?;
                positive("max_s", max_s)?;
                if min_s > max_s {
                    return bad(format!("min_s ({min_s}) exceeds max_s ({max_s})"));
                }
            }
        }
        if let Some(laser) = self.laser_frame {
            positive("laser_frame.exposure_s", laser.exposure_s)?;
            positive("laser_frame.gain", laser.gain)?;
        }
        if !(1..=16).contains(&self.bits()) {
            return bad("bits must be in 1 … 16");
        }
        if let Some(g) = self.gain_dn_per_electron {
            positive("gain_dn_per_electron", g)?;
        }
        let top = f64::from((1u32 << self.bits()) - 1);
        if !(self.black_level_dn >= 0.0 && self.black_level_dn < top) {
            return bad(format!("black_level_dn must be in [0, {top})"));
        }
        Ok(())
    }

    fn bits(&self) -> u32 {
        self.bits.unwrap_or(DEFAULT_BITS)
    }
}

/// Whether an exposure was clamped to its range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Clamp {
    /// To `min_s`: the scene is brighter than the shortest exposure can take.
    Min,
    /// To `max_s`: the scene is darker than the longest exposure fills.
    Max,
}

/// The exposure a camera's run used.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ResolvedExposure {
    /// Seconds.
    pub exposure_s: f64,
    /// An automatic exposure clamped to its range; `None` for a fixed one or one within range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clamped: Option<Clamp>,
}

/// A photometric sensor behind one camera's lens.
#[derive(Clone, Debug)]
pub struct CameraPhotometry {
    camera: PhysicalCamera,
    settings: Photometric,
    sensor: SensorNoise,
    rate: f64,
}

impl CameraPhotometry {
    /// `photometric` behind the camera of `optics`, built as `params` (its principal point and
    /// distortion; `etendue_core::from_scene::physical_camera`).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for settings out of range, a part without a full well or a QE, a
    /// part whose pixel pitch is not the camera's, or optics that are not physical.
    pub fn new(
        photometric: &Photometric,
        optics: &OpticsSpec,
        params: &CameraParams,
    ) -> Result<Self> {
        photometric.check()?;
        let part = &photometric.sensor;
        let pitch = optics.sensor.pixel_pitch_m;
        if (part.pixel_pitch_m - pitch).abs() > 1e-9 * pitch {
            return bad(format!(
                "the sensor's pixel pitch {} m is not the camera's {pitch} m",
                part.pixel_pitch_m
            ));
        }
        let Some(full_well_e) = part.well_depth_e else {
            return bad("the sensor has no full well (`well_depth_e`)");
        };
        positive("well_depth_e", full_well_e)?;
        let qe = qe_at(
            part.peak_qe,
            part.qe_curve.as_deref(),
            photometric.wavelength_nm,
        )
        .filter(|qe| (0.0..=1.0).contains(qe))
        .map_or_else(
            || bad("the sensor has no QE in [0, 1] (`peak_qe` or `qe_curve`)"),
            Ok,
        )?;
        let sensor = SensorNoise {
            qe,
            full_well_e,
            read_noise_e: part.read_noise_e.unwrap_or(0.0),
            dark_current_e_per_s: part.dark_current_e_per_s.unwrap_or(0.0),
        };
        let camera = physical_camera(optics, params)
            .map_err(|e| Error::InvalidInput(format!("photometric sensor: {e}")))?;
        let rate = electrons_per_radiance_s(
            &camera,
            &sensor,
            photometric.wavelength_nm * 1e-9,
            photometric.lens_transmission,
        );
        Ok(Self {
            camera,
            settings: photometric.clone(),
            sensor,
            rate,
        })
    }

    /// The physical camera.
    #[must_use]
    pub fn camera(&self) -> &PhysicalCamera {
        &self.camera
    }

    /// The sensor as the radiometry sees it: QE at the wavelength, full well, read noise, dark
    /// current.
    #[must_use]
    pub fn sensor(&self) -> &SensorNoise {
        &self.sensor
    }

    /// Electrons per second per unit radiance (W/(m²·sr)) at the principal point.
    #[must_use]
    pub fn electrons_per_radiance_s(&self) -> f64 {
        self.rate
    }

    /// The relative illumination of every pixel of a `resolution` image, row-major, pixel `(i, j)`
    /// at `(i, j)` plus `centre`'s offset (`etendue_core::photometry::relative_illumination`).
    #[must_use]
    pub fn falloff_map(&self, resolution: [u32; 2], centre: PixelCentre) -> Vec<f32> {
        let off = centre.offset();
        let [w, h] = resolution;
        let mut out = Vec::with_capacity(w as usize * h as usize);
        for j in 0..h {
            for i in 0..w {
                let pixel = Point2::new(f64::from(i) + off, f64::from(j) + off);
                out.push(relative_illumination(&self.camera, &pixel) as f32);
            }
        }
        out
    }

    /// The exposure: the fixed one, or the automatic one for `bright`, the [`AUTO_PERCENTILE`] of
    /// the camera's falloff-weighted radiance over its run ([`BrightTail`]). That pixel collects
    /// `(r · bright + i_dark) · t = fill · full well`; no light at all gives `max_s`.
    #[must_use]
    pub fn exposure(&self, bright: Option<f64>) -> ResolvedExposure {
        let (fill, min_s, max_s) = match self.settings.exposure {
            Exposure::Fixed { exposure_s } => {
                return ResolvedExposure {
                    exposure_s,
                    clamped: None,
                };
            }
            Exposure::Auto { fill, min_s, max_s } => (fill, min_s, max_s),
        };
        let per_s = self.rate * bright.unwrap_or(0.0).max(0.0) + self.sensor.dark_current_e_per_s;
        let t = fill * self.sensor.full_well_e / per_s;
        if t.is_nan() || t > max_s {
            ResolvedExposure {
                exposure_s: max_s,
                clamped: Some(Clamp::Max),
            }
        } else if t < min_s {
            ResolvedExposure {
                exposure_s: min_s,
                clamped: Some(Clamp::Min),
            }
        } else {
            ResolvedExposure {
                exposure_s: t,
                clamped: None,
            }
        }
    }

    /// The sensor model at `exposure_s`, for images already multiplied by the falloff.
    #[must_use]
    pub fn sensor_model(&self, exposure_s: f64) -> SensorModel {
        let s = &self.settings;
        let bits = s.bits();
        let full_scale = f64::from((1u32 << bits) - 1) - s.black_level_dn;
        SensorModel {
            electrons_per_unit: self.rate * exposure_s,
            rgb_weights: s.rgb_weights,
            prnu: s.prnu,
            dark_electrons: self.sensor.dark_current_e_per_s * exposure_s,
            read_noise_electrons: self.sensor.read_noise_e,
            full_well_electrons: self.sensor.full_well_e,
            gain_dn_per_electron: s
                .gain_dn_per_electron
                .unwrap_or(full_scale / self.sensor.full_well_e),
            black_level_dn: s.black_level_dn,
            bits,
            seed: s.seed,
            noiseless: s.noiseless,
        }
    }

    /// The sensor model of a laser image under the settings' [`LaserFrame`], or `None` without
    /// one: [`Self::sensor_model`] at its exposure with the conversion gain times its `gain`. The
    /// converter then clips before the well fills, so the model's well is what reaches the top
    /// code.
    #[must_use]
    pub fn laser_sensor_model(&self) -> Option<SensorModel> {
        let laser = self.settings.laser_frame?;
        let mut model = self.sensor_model(laser.exposure_s);
        model.gain_dn_per_electron *= laser.gain;
        let full_scale = f64::from((1u32 << model.bits) - 1) - model.black_level_dn;
        model.full_well_electrons = model
            .full_well_electrons
            .min(full_scale / model.gain_dn_per_electron);
        Some(model)
    }
}

/// Multiply each pixel's RGB (`rgb`, three values per pixel) by its `falloff`.
pub fn apply_falloff(rgb: &mut [f32], falloff: &[f32]) {
    for (px, f) in rgb.chunks_exact_mut(3).zip(falloff) {
        for v in px {
            *v *= f;
        }
    }
}

/// The mono response of each pixel of `rgb` under `weights`, as [`SensorModel::expose`] forms it.
pub fn response<'a>(rgb: &'a [f32], weights: &'a [f64; 3]) -> impl Iterator<Item = f64> + 'a {
    rgb.chunks_exact(3).map(|px| {
        weights[0] * f64::from(px[0])
            + weights[1] * f64::from(px[1])
            + weights[2] * f64::from(px[2])
    })
}

/// How many pixels of `rgb` fill `model`'s well on average: signal and dark electrons, before
/// noise and PRNU.
#[must_use]
pub fn saturated_pixels(model: &SensorModel, rgb: &[f32]) -> usize {
    response(rgb, &model.rgb_weights)
        .filter(|r| {
            r.max(0.0) * model.electrons_per_unit + model.dark_electrons
                >= model.full_well_electrons
        })
        .count()
}

/// The `percentile` of every value pushed, exactly, keeping only the brightest values: those at
/// or above the percentile's rank among `expected` values (the nearest-rank percentile, the
/// `⌈p·n⌉`-th smallest of `n`). Non-finite values count as 0.
#[derive(Clone, Debug)]
pub struct BrightTail {
    percentile: f64,
    keep: usize,
    count: usize,
    values: Vec<f32>,
}

/// How many of `n` values lie at or above the nearest-rank `percentile`.
fn tail_len(percentile: f64, n: usize) -> usize {
    let rank = ((percentile * n as f64).ceil() as usize).clamp(1, n.max(1));
    n + 1 - rank
}

impl BrightTail {
    /// A tail for the `percentile` (in `(0, 1]`) of `expected` values in all.
    #[must_use]
    pub fn new(percentile: f64, expected: usize) -> Self {
        Self {
            percentile,
            keep: tail_len(percentile, expected),
            count: 0,
            values: Vec::new(),
        }
    }

    /// Add values.
    pub fn push(&mut self, values: impl IntoIterator<Item = f32>) {
        for v in values {
            self.count += 1;
            self.values.push(if v.is_finite() { v } else { 0.0 });
            if self.values.len() >= 2 * self.keep.max(1 << 16) {
                self.prune();
            }
        }
    }

    fn prune(&mut self) {
        let n = self.values.len();
        if n > self.keep {
            self.values
                .select_nth_unstable_by(n - self.keep, f32::total_cmp);
            self.values.drain(..n - self.keep);
        }
    }

    /// The percentile of the values pushed; `None` before any. Exact while no more than
    /// `expected` values were pushed.
    #[must_use]
    pub fn value(&self) -> Option<f64> {
        if self.count == 0 {
            return None;
        }
        let k = tail_len(self.percentile, self.count).min(self.values.len());
        let mut v = self.values.clone();
        let at = v.len() - k;
        let (_, nth, _) = v.select_nth_unstable_by(at, f32::total_cmp);
        Some(f64::from(*nth))
    }
}
