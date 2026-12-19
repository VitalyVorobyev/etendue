//! `etendue real noise` (P29): a dataset's pixel noise against level, from single 8-bit frames,
//! and the photon-transfer law it fits; optionally against a photometric document's sensor model
//! under the same estimator.
//!
//! Per camera (each in its region of the frames, `roi_xywh`), for the target frames and for the
//! laser frames if the dataset has them:
//! - the codes ([`Codes`]): the floor a clipped black piles up at, percentiles, saturation;
//! - the noise per level bin ([`estimator`]: a high-pass residual on flat pixels), the law
//!   `var = a + b·(level − black)` fitted to it ([`fit`]), the noise the fit gives at a few levels,
//!   and the sensor it implies ([`EquivalentSensor`]);
//! - with a sensor model ([`model`]), the model's noise at each bin's level, measured by the same
//!   estimator on the model's own frames, and the ratio.
//!
//! The black level the signal is counted from is given, else the floor of the laser frames (dark
//! but for the stripe), else the floor of the target frames.
//!
//! Single frames hold temporal and fixed-pattern noise alike, and the estimator's biases are those
//! of [`estimator`]'s docs; `tests` measures them on etendue's sensor model.

mod estimator;
mod fit;
mod frames;
mod model;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use anyhow::{Context, Result};
use etendue_synth::photometry::Photometric;
use serde::{Deserialize, Serialize};
use vision_calibration_dataset::DatasetSpec;

pub use estimator::{EstimatorSettings, LevelBin};
pub use fit::{EquivalentSensor, PhotonTransfer};
pub use frames::Codes;
pub use model::SensorTemplate;

use super::DatasetSource;
use estimator::{Bins, Frame};
use frames::{CameraFrames, Histogram, camera_frames, read_frame};

/// The report's version.
pub const NOISE_REPORT_VERSION: u32 = 1;

/// What [`noise`] measures with.
#[derive(Clone, Debug)]
pub struct NoiseOptions {
    pub estimator: EstimatorSettings,
    /// The black level, DN; by default the frames' floor (module docs).
    pub black_level_dn: Option<f64>,
    /// A photometric document whose sensor the frames are set against.
    pub sensor: Option<Photometric>,
    /// The levels the report gives the fitted noise at, DN.
    pub levels_dn: Vec<f64>,
}

impl Default for NoiseOptions {
    fn default() -> Self {
        Self {
            estimator: EstimatorSettings::default(),
            black_level_dn: None,
            sensor: None,
            levels_dn: vec![30.0, 80.0, 150.0],
        }
    }
}

/// Where the black level came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlackFrom {
    Given,
    LaserFrames,
    TargetFrames,
}

/// `etendue real noise`'s report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NoiseReport {
    pub version: u32,
    /// The dataset, by id (or its manifest's path).
    pub dataset: String,
    pub estimator: EstimatorSettings,
    pub black_level_dn: f64,
    pub black_level_from: BlackFrom,
    pub cameras: Vec<CameraNoise>,
    /// Every camera's pixels together (`camera` is `all`).
    pub pooled: CameraNoise,
    /// The sensor model's frame settings under the estimator (empty without one).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model: Vec<ModelNoise>,
}

/// One camera's noise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraNoise {
    pub camera: String,
    pub target: FrameNoise,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laser: Option<FrameNoise>,
}

/// The noise of one kind of frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameNoise {
    pub codes: Codes,
    pub bins: Vec<LevelBin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<PhotonTransfer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equivalent: Option<EquivalentSensor>,
    /// The fitted noise at the options' levels.
    pub sigma_at: Vec<SigmaAt>,
    /// Each bin against the sensor model's same frame (empty without a model).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versus_model: Vec<LevelVersus>,
}

/// The noise at one level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SigmaAt {
    pub level_dn: f64,
    pub sigma_dn: f64,
    /// Whether the level is within the fitted bins' range (else the fit is extrapolated).
    pub within_bins: bool,
}

/// One bin against the model.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelVersus {
    pub level_dn: f64,
    pub sigma_dn: f64,
    pub model_sigma_dn: f64,
    /// `sigma_dn / model_sigma_dn`.
    pub ratio: f64,
}

/// A sensor model's frame setting under the estimator.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelNoise {
    pub template: SensorTemplate,
    pub bins: Vec<LevelBin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit: Option<PhotonTransfer>,
    /// The fitted noise at the options' levels.
    pub sigma_at: Vec<SigmaAt>,
    /// The template's law at the same levels (no estimator), DN.
    pub law_sigma_at: Vec<f64>,
}

/// The pixel noise of `source`'s frames.
///
/// # Errors
///
/// A manifest that does not read, images calibration-rs cannot list, or a frame that does not
/// read or is not an 8-bit grayscale PNG.
pub fn noise(source: &DatasetSource, options: &NoiseOptions) -> Result<NoiseReport> {
    let spec = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let cameras = camera_frames(&spec, &source.base_dir())?;
    // The codes first: the black level, and each camera's ceiling, which the estimator's clipping
    // mask needs.
    let mut codes = Vec::with_capacity(cameras.len());
    for camera in &cameras {
        codes.push([
            histogram(camera, &camera.target)?,
            histogram(camera, &camera.laser)?,
        ]);
    }
    let (black, from) = black_level(&codes, options.black_level_dn);
    let models: Vec<ModelNoise> = options
        .sensor
        .iter()
        .flat_map(model::templates)
        .map(|template| {
            let bins = model::measure(&template, &options.estimator);
            let fit = fit::fit(&bins, template.black_level_dn);
            ModelNoise {
                sigma_at: sigma_at(fit.as_ref(), &options.levels_dn),
                law_sigma_at: options
                    .levels_dn
                    .iter()
                    .map(|&l| template.sigma_at(l))
                    .collect(),
                template,
                bins,
                fit,
            }
        })
        .collect();
    let model_of = |frame: &str| models.iter().find(|m| m.template.frame == frame);
    let summarise = |acc: &Accumulated, frame: &str| -> Option<FrameNoise> {
        let codes = acc.codes.codes()?;
        let bins = acc.bins.finish(&options.estimator);
        let fit = fit::fit(&bins, black);
        let versus_model = model_of(frame)
            .map(|m| versus(&bins, &m.bins))
            .unwrap_or_default();
        Some(FrameNoise {
            equivalent: fit
                .as_ref()
                .and_then(|f| fit::equivalent(f, f64::from(codes.ceiling_dn))),
            codes,
            sigma_at: sigma_at(fit.as_ref(), &options.levels_dn),
            bins,
            fit,
            versus_model,
        })
    };
    let floor = black.floor().max(0.0) as u16;
    let (mut all_target, mut all_laser) = (Accumulated::default(), Accumulated::default());
    let mut out = Vec::with_capacity(cameras.len());
    for (camera, [target_codes, laser_codes]) in cameras.iter().zip(&codes) {
        // A laser frame clips where the camera's target frames do.
        let clips = [floor, target_codes.ceiling()];
        let target = Accumulated {
            bins: bins(camera, &camera.target, clips, &options.estimator)?,
            codes: target_codes.clone(),
        };
        let laser = Accumulated {
            bins: bins(camera, &camera.laser, clips, &options.estimator)?,
            codes: laser_codes.clone(),
        };
        all_target.merge(&target);
        all_laser.merge(&laser);
        out.push(CameraNoise {
            camera: camera.id.clone(),
            target: summarise(&target, "target").context("no target frames")?,
            laser: summarise(&laser, "laser"),
        });
    }
    Ok(NoiseReport {
        version: NOISE_REPORT_VERSION,
        dataset: source.name(),
        estimator: options.estimator,
        black_level_dn: black,
        black_level_from: from,
        cameras: out,
        pooled: CameraNoise {
            camera: "all".to_owned(),
            target: summarise(&all_target, "target").context("no target frames")?,
            laser: summarise(&all_laser, "laser"),
        },
        model: models,
    })
}

/// A set of frames' residual bins and code histogram.
#[derive(Clone, Default)]
struct Accumulated {
    bins: Bins,
    codes: Histogram,
}

impl Accumulated {
    fn merge(&mut self, other: &Self) {
        self.bins.merge(&other.bins);
        self.codes.merge(&other.codes);
    }
}

fn histogram(camera: &CameraFrames, paths: &[PathBuf]) -> Result<Histogram> {
    let mut hist = Histogram::default();
    for path in paths {
        let (image, roi) = read_frame(path, camera.roi)?;
        hist.add(&image, roi);
    }
    Ok(hist)
}

/// The residual bins of `paths`, whose codes clip at `[floor, ceiling]`.
fn bins(
    camera: &CameraFrames,
    paths: &[PathBuf],
    [floor, ceiling]: [u16; 2],
    settings: &EstimatorSettings,
) -> Result<Bins> {
    let mut bins = Bins::default();
    for path in paths {
        let (image, roi) = read_frame(path, camera.roi)?;
        let frame = Frame {
            dn: &image.dn,
            width: image.width as usize,
            roi,
            floor,
            ceiling,
        };
        bins.add(&frame, settings);
    }
    Ok(bins)
}

/// The black level: `given`, else the laser frames' floor, else the target frames' (`codes` is
/// each camera's `[target, laser]`).
fn black_level(codes: &[[Histogram; 2]], given: Option<f64>) -> (f64, BlackFrom) {
    if let Some(black) = given {
        return (black, BlackFrom::Given);
    }
    let floor = |which: usize| {
        let mut all = Histogram::default();
        for c in codes {
            all.merge(&c[which]);
        }
        all.codes().map(|c| f64::from(c.floor_dn))
    };
    match floor(1) {
        Some(f) => (f, BlackFrom::LaserFrames),
        None => (floor(0).unwrap_or(0.0), BlackFrom::TargetFrames),
    }
}

fn sigma_at(fit: Option<&PhotonTransfer>, levels: &[f64]) -> Vec<SigmaAt> {
    let Some(fit) = fit else {
        return Vec::new();
    };
    levels
        .iter()
        .map(|&level_dn| SigmaAt {
            level_dn,
            sigma_dn: fit.sigma_at(level_dn),
            within_bins: level_dn >= fit.levels_dn[0] && level_dn <= fit.levels_dn[1],
        })
        .collect()
}

fn versus(bins: &[LevelBin], model: &[LevelBin]) -> Vec<LevelVersus> {
    bins.iter()
        .filter_map(|b| {
            let m = model::sigma_between(model, b.level_dn)?;
            Some(LevelVersus {
                level_dn: b.level_dn,
                sigma_dn: b.sigma_dn,
                model_sigma_dn: m,
                ratio: b.sigma_dn / m,
            })
        })
        .collect()
}
