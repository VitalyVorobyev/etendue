//! A rig's sensor as measured (`etendue station import --sensor <rig>=<file>`, P29 step 1d): the
//! readout values `etendue real noise` matched on the real cameras' frames, which replace the
//! design's for that rig.
//!
//! The design's levels stay where they were: the exposure of every frame kind is scaled by the
//! design's conversion gain over the measured one (both at the measured bit depth), so that
//! gain × exposure, the DN a given radiance gives, is unchanged. Noise can tell the conversion
//! gain but not whether the design's photometry (QE, transmission, f-number) or the real
//! cameras' gain settings carry the difference (`docs/measurements/p29_real_noise.md`); the
//! exposure is where the import puts it. A laser frame keeps its gain relative to the target
//! frame's.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use etendue_synth::photometry::{DEFAULT_BITS, Exposure};
use serde::{Deserialize, Serialize};

use crate::render::photometric::{PhotometricDocument, SensorSource};

/// A rig's measured readout, as the file `--sensor <rig>=<file>` names holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredSensor {
    /// The readout's bit depth the gain and black level are at.
    pub bits: u32,
    /// Conversion gain of the target frame, DN per electron.
    pub gain_dn_per_electron: f64,
    /// Read noise, electrons.
    pub read_noise_e: f64,
    /// Black level, DN.
    pub black_level_dn: f64,
    /// Where the values come from, carried into the import's report as their provenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// What [`apply`] changed, for the report.
#[derive(Clone, Debug, Serialize)]
pub struct MeasuredReport {
    /// The file the values were read from.
    pub file: PathBuf,
    /// The values.
    pub sensor: MeasuredSensor,
    /// The factor every frame's exposure was scaled by (the design's gain over the measured one).
    pub exposure_factor: f64,
}

/// Parse `<rig>=<file>`.
///
/// # Errors
///
/// Without an `=`, or with an empty rig or file.
pub fn parse_override(text: &str) -> Result<(String, PathBuf)> {
    match text.split_once('=') {
        Some((rig, file)) if !rig.is_empty() && !file.is_empty() => {
            Ok((rig.to_owned(), PathBuf::from(file)))
        }
        _ => bail!("a sensor override is `<rig>=<file>`, got `{text}`"),
    }
}

fn check(m: &MeasuredSensor, file: &Path) -> Result<()> {
    let positive = |x: f64| x.is_finite() && x > 0.0;
    if !(1..=16).contains(&m.bits) {
        bail!("{}: bits must be 1 … 16, got {}", file.display(), m.bits);
    }
    if !positive(m.gain_dn_per_electron) {
        bail!("{}: gain_dn_per_electron must be positive", file.display());
    }
    if !(m.read_noise_e.is_finite() && m.read_noise_e >= 0.0) {
        bail!("{}: read_noise_e must be ≥ 0", file.display());
    }
    if !(m.black_level_dn.is_finite() && m.black_level_dn >= 0.0) {
        bail!("{}: black_level_dn must be ≥ 0", file.display());
    }
    Ok(())
}

/// Put `measured` into `document` (module docs); returns the exposure factor.
///
/// # Errors
///
/// For values out of range, or a document without a conversion gain or with an automatic
/// exposure (the import writes neither).
pub fn apply(
    document: &mut PhotometricDocument,
    measured: &MeasuredSensor,
    file: &Path,
) -> Result<f64> {
    check(measured, file)?;
    let Some(design_gain) = document.gain_dn_per_electron else {
        bail!("the design gives no conversion gain to scale the exposure by");
    };
    let design_bits = document.bits.unwrap_or(DEFAULT_BITS);
    let at_bits = design_gain * 2f64.powi(measured.bits as i32 - design_bits as i32);
    let factor = at_bits / measured.gain_dn_per_electron;
    let Exposure::Fixed { exposure_s } = &mut document.exposure else {
        bail!("the design's exposure is not fixed");
    };
    *exposure_s *= factor;
    if let Some(laser) = document.laser_frame.as_mut() {
        laser.exposure_s *= factor;
    }
    document.bits = Some(measured.bits);
    document.gain_dn_per_electron = Some(measured.gain_dn_per_electron);
    document.black_level_dn = measured.black_level_dn;
    if let SensorSource::Part(part) = &mut document.sensor {
        part.read_noise_e = Some(measured.read_noise_e);
    }
    Ok(factor)
}
