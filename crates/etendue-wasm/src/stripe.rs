//! A head's stripe radiometry (`etendue_core::head::Head::stripe_map`, P22b): electrons, noise
//! and SNR of the peak pixel over a window, and the exposure and laser power a target SNR asks
//! for.

use serde::Deserialize;
use wasm_bindgen::prelude::*;

use etendue_core::head::{Exposure, StripeSummary, summarise_stripes};
use etendue_core::radiometry::{DEFAULT_REFLECTANCE, SensorNoise, qe_at};

use crate::head::design_of;
use crate::{Error, Result, js_error, json_text, parse};

/// A sensor's radiometric data, named as a library sensor part names them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorSpec {
    /// Peak quantum efficiency, used at every wavelength without a curve.
    #[serde(default)]
    pub peak_qe: Option<f64>,
    /// `[[nm, qe], …]`, interpolated at the laser's wavelength.
    #[serde(default)]
    pub qe_curve: Option<Vec<[f64; 2]>>,
    /// Full-well capacity (electrons).
    pub well_depth_e: f64,
    /// Read noise, RMS (electrons).
    pub read_noise_e: f64,
    /// Dark current (electrons per pixel per second); 0 when absent.
    #[serde(default)]
    pub dark_current_e_per_s: Option<f64>,
}

/// How a head's stripe is exposed. The laser's power is the design's (`laser.power_mw`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripeSpec {
    /// Exposure time (s).
    pub exposure_s: f64,
    /// The surface's Lambertian reflectance; `DEFAULT_REFLECTANCE` (0.5) when absent.
    #[serde(default)]
    pub reflectance: Option<f64>,
    /// The sensor.
    pub sensor: SensorSpec,
}

/// The values [`head_stripe_map`] gives per sample, in order.
pub const STRIPE_MAP_FIELDS: [&str; 9] = [
    "visible",
    "irradiance_w_m2",
    "pixel_fraction",
    "pixel_power_w",
    "signal_e",
    "dark_e",
    "noise_e",
    "snr",
    "saturated",
];

/// The head, window and exposure of a stripe query.
fn stripe_of(
    design_json: &str,
    window_json: Option<&str>,
    spec_json: &str,
) -> Result<(
    etendue_core::head::Head,
    etendue_core::head::Window,
    Exposure,
)> {
    let (design, head, window) = design_of(design_json, window_json)?;
    let window = window.ok_or_else(|| Error::Input("the head has no window".into()))?;
    let spec: StripeSpec = parse("stripe exposure", spec_json)?;
    let power_mw = design
        .laser
        .power_mw
        .ok_or_else(|| Error::Input("the head's laser has no power (`power_mw`)".into()))?;
    let s = &spec.sensor;
    let qe = qe_at(s.peak_qe, s.qe_curve.as_deref(), design.laser.wavelength_nm)
        .ok_or_else(|| Error::Input("the sensor has no QE (`peak_qe` or `qe_curve`)".into()))?;
    let exposure = Exposure {
        power_w: power_mw * 1e-3,
        exposure_s: spec.exposure_s,
        reflectance: spec.reflectance.unwrap_or(DEFAULT_REFLECTANCE),
        sensor: SensorNoise {
            qe,
            full_well_e: s.well_depth_e,
            read_noise_e: s.read_noise_e,
            dark_current_e_per_s: s.dark_current_e_per_s.unwrap_or(0.0),
        },
    };
    Ok((head, window, exposure))
}

/// A head's stripe over a window (the design's, or `window_json`'s), exposed as `spec_json`
/// ([`StripeSpec`]) says: [`STRIPE_MAP_FIELDS`] per sample, in `head_map`'s order.
///
/// # Errors
///
/// [`Error::Parse`] for malformed documents; [`Error::Input`] for a head without optics, a window
/// or a laser power, a sensor without a QE, or an exposure out of its physical range.
pub fn head_stripe_map(
    design_json: &str,
    window_json: Option<&str>,
    grid: [usize; 2],
    spec_json: &str,
) -> Result<Vec<f64>> {
    let (head, window, exposure) = stripe_of(design_json, window_json, spec_json)?;
    let stripes = head
        .stripe_map(&window, grid, &exposure)
        .map_err(|e| Error::Input(e.to_string()))?;
    let mut out = Vec::with_capacity(stripes.len() * STRIPE_MAP_FIELDS.len());
    for s in stripes {
        out.extend([
            f64::from(u8::from(s.visible)),
            s.irradiance_w_m2,
            s.pixel_fraction,
            s.pixel_power_w,
            s.signal.signal_e,
            s.signal.dark_e,
            s.signal.noise_e,
            s.signal.snr,
            f64::from(u8::from(s.signal.saturated)),
        ]);
    }
    Ok(out)
}

/// What [`head_stripe_map`]'s samples give at their dimmest and brightest visible points, and
/// the exposure and laser power that give the dimmest `target_snr`.
///
/// # Errors
///
/// As [`head_stripe_map`].
pub fn head_stripe_summary(
    design_json: &str,
    window_json: Option<&str>,
    grid: [usize; 2],
    spec_json: &str,
    target_snr: f64,
) -> Result<StripeSummary> {
    let (head, window, exposure) = stripe_of(design_json, window_json, spec_json)?;
    let stripes = head
        .stripe_map(&window, grid, &exposure)
        .map_err(|e| Error::Input(e.to_string()))?;
    Ok(summarise_stripes(&stripes, &exposure, target_snr))
}

/// See [`head_stripe_map`]. `window_json` may be `undefined` (the design's window).
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = headStripeMap)]
pub fn head_stripe_map_js(
    design_json: &str,
    window_json: Option<String>,
    across: usize,
    along: usize,
    spec_json: &str,
) -> std::result::Result<Vec<f64>, JsValue> {
    head_stripe_map(
        design_json,
        window_json.as_deref(),
        [across, along],
        spec_json,
    )
    .map_err(|e| js_error(&e))
}

/// See [`head_stripe_summary`]; JSON text.
///
/// # Errors
///
/// Throws an `Error` with `kind`.
#[wasm_bindgen(js_name = headStripeSummary)]
pub fn head_stripe_summary_js(
    design_json: &str,
    window_json: Option<String>,
    across: usize,
    along: usize,
    spec_json: &str,
    target_snr: f64,
) -> std::result::Result<String, JsValue> {
    json_text(
        &head_stripe_summary(
            design_json,
            window_json.as_deref(),
            [across, along],
            spec_json,
            target_snr,
        )
        .map_err(|e| js_error(&e))?,
    )
}
