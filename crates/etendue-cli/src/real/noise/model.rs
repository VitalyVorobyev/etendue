//! The sensor model's own noise under the same estimator: a photometric document's sensor applied
//! to noise-free frames at known levels, measured as the real frames are.
//!
//! The frames are a staircase: per level bin, one 128×128 tile at the bin's centre with a ramp of
//! 1 DN across it (so the levels' fractional parts, and with them the rounding, are spread as on a
//! real image's smooth areas), exposed by etendue-synth's [`SensorModel`] (shot, dark and read
//! noise, PRNU, full well, gain, black level, rounding) and measured by [`super::estimator`].

use etendue_synth::photometry::{Exposure, Photometric};
use etendue_synth::sensor::SensorModel;
use serde::{Deserialize, Serialize};

use super::estimator::{Bins, EstimatorSettings, Frame, LEVEL_EDGES, LevelBin};

/// The side of a staircase tile, px.
const TILE: u32 = 128;

/// A frame setting of a photometric document's sensor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SensorTemplate {
    /// `target` (the scene frames) or `laser` (the document's `laser_frame`).
    pub frame: String,
    pub exposure_s: Option<f64>,
    /// Conversion gain at the readout, DN per electron (a laser frame's analogue gain included).
    pub gain_dn_per_electron: f64,
    pub read_noise_electrons: f64,
    /// Dark-current electrons over the exposure (0 for an automatic exposure).
    pub dark_electrons: f64,
    pub black_level_dn: f64,
    /// Electrons at which the readout clips: the well, or the top code at the gain if lower.
    pub full_well_electrons: f64,
    pub prnu: f64,
    pub bits: u32,
}

impl SensorTemplate {
    /// The noise the template gives at `level_dn` by its law (shot, dark and read noise, PRNU and
    /// rounding's 1/12), DN.
    #[must_use]
    pub fn sigma_at(&self, level_dn: f64) -> f64 {
        let k = self.gain_dn_per_electron;
        let s = (level_dn - self.black_level_dn).max(0.0);
        (k * s
            + k * k * (self.read_noise_electrons.powi(2) + self.dark_electrons)
            + (self.prnu * s).powi(2)
            + super::fit::QUANTISATION_DN2)
            .sqrt()
    }

    fn model(&self, seed: u64) -> SensorModel {
        SensorModel {
            // Unit radiance is one DN above black.
            electrons_per_unit: 1.0 / self.gain_dn_per_electron,
            rgb_weights: [1.0, 0.0, 0.0],
            prnu: self.prnu,
            dark_electrons: self.dark_electrons,
            read_noise_electrons: self.read_noise_electrons,
            full_well_electrons: self.full_well_electrons,
            gain_dn_per_electron: self.gain_dn_per_electron,
            black_level_dn: self.black_level_dn,
            bits: self.bits,
            seed,
            noiseless: false,
        }
    }
}

/// The document's target-frame template, and its laser-frame one if it has a `laser_frame`.
#[must_use]
pub fn templates(doc: &Photometric) -> Vec<SensorTemplate> {
    let bits = doc.bits.unwrap_or(etendue_synth::photometry::DEFAULT_BITS);
    let top = f64::from((1u32 << bits) - 1) - doc.black_level_dn;
    let well = doc.sensor.well_depth_e.unwrap_or(f64::INFINITY);
    let gain = doc.gain_dn_per_electron.unwrap_or(top / well);
    let dark = doc.sensor.dark_current_e_per_s.unwrap_or(0.0);
    let template = |frame: &str, exposure_s: Option<f64>, analogue: f64| {
        let k = gain * analogue;
        SensorTemplate {
            frame: frame.to_owned(),
            exposure_s,
            gain_dn_per_electron: k,
            read_noise_electrons: doc.sensor.read_noise_e.unwrap_or(0.0),
            dark_electrons: dark * exposure_s.unwrap_or(0.0),
            black_level_dn: doc.black_level_dn,
            full_well_electrons: well.min(top / k),
            prnu: doc.prnu,
            bits,
        }
    };
    let exposure = match doc.exposure {
        Exposure::Fixed { exposure_s } => Some(exposure_s),
        Exposure::Auto { .. } => None,
    };
    let mut out = vec![template("target", exposure, 1.0)];
    if let Some(laser) = doc.laser_frame {
        out.push(template("laser", Some(laser.exposure_s), laser.gain));
    }
    out
}

/// The template's noise under the estimator, bin by bin, from its black level to the top code.
#[must_use]
pub fn measure(template: &SensorTemplate, settings: &EstimatorSettings) -> Vec<LevelBin> {
    let model = template.model(29);
    let top = f64::from((1u32 << template.bits) - 1);
    let mut bins = Bins::default();
    let mut low = 1.0;
    for (i, &high) in LEVEL_EDGES.iter().enumerate() {
        let centre = 0.5 * (low + high);
        low = high;
        if centre - 0.5 <= template.black_level_dn || centre + 0.5 >= top - 1.0 {
            continue;
        }
        let n = (TILE * TILE) as usize;
        let mut rgb = vec![0.0_f32; 3 * n];
        for (p, px) in rgb.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let ramp = (p as u32 % TILE) as f64 / f64::from(TILE - 1) - 0.5;
            px[0] = (centre + ramp - template.black_level_dn) as f32;
        }
        let Ok(image) = model.expose(&rgb, TILE, TILE, i as u64) else {
            continue;
        };
        let frame = Frame {
            dn: &image.dn,
            width: TILE as usize,
            roi: [0, 0, TILE as usize, TILE as usize],
            floor: template.black_level_dn.floor() as u16,
            ceiling: top as u16,
        };
        bins.add(&frame, settings);
    }
    bins.finish(settings)
}

/// `bins`' variance at `level_dn`, interpolated linearly in level (clamped to the end bins'), as
/// σ, DN; `None` without bins or outside them by more than a bin.
#[must_use]
pub fn sigma_between(bins: &[LevelBin], level_dn: f64) -> Option<f64> {
    let first = bins.first()?;
    let last = bins.last()?;
    if level_dn < first.level_dn * 0.8 || level_dn > last.level_dn * 1.25 {
        return None;
    }
    if level_dn <= first.level_dn {
        return Some(first.sigma_dn);
    }
    if level_dn >= last.level_dn {
        return Some(last.sigma_dn);
    }
    bins.windows(2).find_map(|w| {
        let (a, b) = (&w[0], &w[1]);
        (level_dn >= a.level_dn && level_dn <= b.level_dn).then(|| {
            let t = (level_dn - a.level_dn) / (b.level_dn - a.level_dn);
            (a.variance_dn2 + t * (b.variance_dn2 - a.variance_dn2)).sqrt()
        })
    })
}
