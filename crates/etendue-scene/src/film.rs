//! A linear polarising film on a light or in front of a camera.

use serde::{Deserialize, Serialize};

use crate::validate::Issues;

/// A linear polariser: a flat film that passes light polarised along its axis.
///
/// On a light it lies in the emitter's plane, on a camera across its optical axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PolariserSpec {
    /// Direction of its axis in the plane of the film, radians from the local +X towards +Y (on a
    /// camera +X is to the right in the image and +Y down).
    pub axis_rad: f64,
    /// Share of light polarised along the axis that passes, in `(0, 1]`; default 0.8.
    #[serde(default = "default_transmittance")]
    pub transmittance: f64,
    /// Extinction ratio, `≥ 1`: the transmittance along the axis over the one across it; default
    /// 500.
    #[serde(default = "default_extinction")]
    pub extinction: f64,
}

fn default_transmittance() -> f64 {
    0.8
}

fn default_extinction() -> f64 {
    500.0
}

impl PolariserSpec {
    /// Transmittances along and across the axis.
    #[must_use]
    pub fn transmittances(&self) -> [f64; 2] {
        [self.transmittance, self.transmittance / self.extinction]
    }

    /// Transmittance of unpolarised light.
    #[must_use]
    pub fn mean_transmittance(&self) -> f64 {
        let [along, across] = self.transmittances();
        0.5 * (along + across)
    }

    /// Range checks, reported under `path`.
    pub(crate) fn check(&self, issues: &mut Issues, path: &str) {
        if !self.axis_rad.is_finite() {
            issues.push(format!("{path}.axis_rad"), "must be finite");
        }
        if !(self.transmittance > 0.0 && self.transmittance <= 1.0) {
            issues.push(
                format!("{path}.transmittance"),
                format!("must be in (0, 1], got {}", self.transmittance),
            );
        }
        if !(self.extinction.is_finite() && self.extinction >= 1.0) {
            issues.push(
                format!("{path}.extinction"),
                format!("must be finite and ≥ 1, got {}", self.extinction),
            );
        }
    }
}
