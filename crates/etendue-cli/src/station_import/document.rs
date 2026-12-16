//! The parts of calib-light's station document (`calib-light station-design --export`,
//! version 1) that the import reads. Every other field is ignored: the document is another
//! project's, and it grows.

use nalgebra::Isometry3;
use serde::Deserialize;

/// A station document.
#[derive(Clone, Debug, Deserialize)]
pub struct StationDocument {
    /// Document version; the import reads version 1.
    pub version: u32,
    /// The station: its emitters and wavelength.
    pub station: Station,
    /// What the station emits in all.
    pub power: Power,
    /// The rigs it was designed for.
    pub rigs: Vec<Rig>,
    /// The exposure of each rig's frame kinds.
    pub exposures: Vec<FrameExposure>,
    /// Predicted levels at named poses.
    #[serde(default)]
    pub pose_levels: Vec<PoseLevel>,
    /// What the design assumed, in its own words.
    #[serde(default)]
    pub assumptions: Vec<String>,
}

/// The light.
#[derive(Clone, Debug, Deserialize)]
pub struct Station {
    /// Its id.
    pub id: String,
    /// Wavelength, nanometres.
    pub wavelength_nm: f64,
    /// The emitters.
    pub emitters: Vec<Emitter>,
    /// Drive level, a factor on every emitter.
    #[serde(default = "one")]
    pub drive: f64,
    /// Crossed polarisers, when the station has them (not importable).
    #[serde(default)]
    pub polarizers: Option<serde_json::Value>,
}

fn one() -> f64 {
    1.0
}

/// An emitter, tagged on `kind`.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Emitter {
    /// A Lambertian surface of revolution about +Z with a straight meridian.
    Revolved {
        /// Its id.
        id: String,
        /// Start of the meridian, `[r, z]`, metres.
        start_rz_m: [f64; 2],
        /// End of the meridian.
        end_rz_m: [f64; 2],
        /// Radiance of the untapered surface at unit drive, W/(m²·sr).
        radiance_w_m2_sr: f64,
        /// Raised-cosine ramps at the start and the end, metres.
        #[serde(default)]
        edge_taper_m: [f64; 2],
    },
    /// Anything else (a ring of LEDs): not importable.
    #[serde(other)]
    Other,
}

/// The station's total.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Power {
    /// Radiant flux leaving the emitters, watts.
    pub emitted_flux_w: f64,
}

/// A rig the station was designed for.
#[derive(Clone, Debug, Deserialize)]
pub struct Rig {
    /// Its id (`rig6`, `rig3`).
    pub id: String,
    /// The cameras.
    pub rig: RigCameras,
}

/// A rig's cameras.
#[derive(Clone, Debug, Deserialize)]
pub struct RigCameras {
    /// The cameras.
    pub cameras: Vec<Camera>,
}

/// A value with where it comes from (`measured`, `datasheet`, `assumed`, …).
#[derive(Clone, Debug, Deserialize)]
pub struct Sourced<T> {
    /// The value.
    pub value: T,
    /// Its provenance.
    #[serde(default)]
    pub provenance: Option<String>,
    /// A note on it.
    #[serde(default)]
    pub note: Option<String>,
}

/// A curve against wavelength, `[[nm, value], …]`.
#[derive(Clone, Debug, Deserialize)]
pub struct Curve {
    /// The points, wavelengths increasing.
    pub points: Vec<[f64; 2]>,
}

/// A camera's sensor and lens as the design took them.
#[derive(Clone, Debug, Deserialize)]
pub struct Camera {
    /// Its id.
    pub id: String,
    /// Image width, pixels.
    pub width_px: u32,
    /// Image height, pixels.
    pub height_px: u32,
    /// Pixel pitch, micrometres.
    pub pixel_pitch_um: Sourced<f64>,
    /// The lens's f-number.
    pub f_number: Sourced<f64>,
    /// The lens's transmission against wavelength.
    pub lens_transmission: Sourced<Curve>,
    /// Quantum efficiency against wavelength.
    pub qe: Sourced<Curve>,
    /// Full well, electrons.
    pub full_well_e: Sourced<f64>,
    /// Read noise, electrons.
    pub read_noise_e: Sourced<f64>,
    /// Dark current, electrons per second.
    pub dark_current_e_s: Sourced<f64>,
    /// ADC bits.
    pub bit_depth: u32,
    /// Conversion gain, DN per electron.
    pub gain_dn_per_e: Sourced<f64>,
    /// Black level, DN.
    pub black_level_dn: f64,
}

/// The exposure of one frame kind of one rig.
#[derive(Clone, Debug, Deserialize)]
pub struct FrameExposure {
    /// The rig's id.
    pub rig: String,
    /// `target` or `laser`.
    pub frame: String,
    /// Exposure, milliseconds.
    pub exposure_ms: f64,
    /// Analogue gain.
    pub gain: f64,
}

/// The predicted levels of one camera at one pose.
#[derive(Clone, Debug, Deserialize)]
pub struct PoseLevel {
    /// The pose's id.
    pub pose_id: String,
    /// The target in the station frame (the document's target frame: +Y print-down, the front
    /// face along −Z).
    pub station_se3_target: Isometry3<f64>,
    /// The rig's id.
    pub rig: String,
    /// The camera's id.
    pub camera: String,
    /// The exposure the electrons are for, milliseconds.
    pub exposure_ms: f64,
    /// The probed points.
    pub probes: Vec<Probe>,
}

/// One probed point of the target.
#[derive(Clone, Debug, Deserialize)]
pub struct Probe {
    /// The point in the document's target frame, metres.
    pub target_xy_m: [f64; 2],
    /// Its radiances.
    pub radiance: ProbeRadiance,
    /// Electrons of white ink's diffuse signal.
    pub white_e: f64,
    /// Electrons of black ink's diffuse signal.
    pub black_e: f64,
    /// Electrons of the station's mirror image in the cover, added to both.
    pub specular_e: f64,
}

/// A probe's radiometry.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ProbeRadiance {
    /// Irradiance on the target, W/m².
    pub irradiance_w_m2: f64,
}
