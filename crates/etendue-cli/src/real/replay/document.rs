//! The photometric cell (`cell.json`, P24d): what `etendue real replay` sets around a real
//! calibration's cameras and robot poses — the light table, the ambient light, the sensor and
//! lens, the exposure, the target's print and surface, and the render.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use etendue_scene::{SensorPart, SurfaceSpec, TargetGeometry};
use etendue_synth::photometry::Exposure;
use nalgebra::Isometry3;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::blur::CellBlur;
use crate::load::read_json;
use crate::render::photometric::{SensorSource, sensor_of};

/// The version of [`PhotometricCell`] this build writes. Version 1 (no `blur`) still reads.
pub const CELL_VERSION: u32 = 2;

/// A real cell, lit and imaged (`cell.json`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhotometricCell {
    /// Format version: [`CELL_VERSION`], or 1 for a cell without `blur`.
    pub version: u32,
    /// The light table: an annular Lambertian emitter.
    pub table: LightTable,
    /// Radiance of a uniform white environment around the cell, W/(m²·sr) (0 by default: the
    /// table alone lights it).
    #[serde(default)]
    pub ambient_radiance: f64,
    /// The wavelength the cell is lit at, nanometres.
    pub wavelength_nm: f64,
    /// The lens's transmission, in `(0, 1]` (1 by default).
    #[serde(default = "one")]
    pub lens_transmission: f64,
    /// The sensor: a library file holding one (relative to the cell file), or the sensor itself.
    pub sensor: SensorSource,
    /// What the calibration does not give about the lens.
    pub optics: CellOptics,
    /// The exposure: fixed, or automatic per camera.
    pub exposure: Exposure,
    /// The target's print (`as_captured` by default: the manifest's).
    #[serde(default)]
    pub target: CellTarget,
    /// The target's surface: its optics and cover, or a library target file whose surface it is
    /// (relative to the cell file).
    pub surface: CellSurface,
    /// The render.
    #[serde(default)]
    pub render: CellRender,
    /// How the images are blurred (version 2; absent: sharp images).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<CellBlur>,
}

fn one() -> f64 {
    1.0
}

/// An annular light table or indirect calibration station, emitting along its +Z.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LightTable {
    /// Inner radius, metres (0.125 by default).
    #[serde(default = "inner")]
    pub inner_radius_m: f64,
    /// Outer radius, metres (0.350 by default).
    #[serde(default = "outer")]
    pub outer_radius_m: f64,
    /// Total radiant power, watts (0: off).
    pub power_w: f64,
    /// Where the table is (`auto` by default).
    #[serde(default)]
    pub placement: Placement,
    /// Illumination geometry (`flat_annulus` by default).
    #[serde(default, skip_serializing_if = "TableKind::is_flat")]
    pub kind: TableKind,
}

/// Illumination geometry of a replay light table.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TableKind {
    /// Flat Lambertian annulus emitting directly along +Z.
    #[default]
    FlatAnnulus,
    /// Narrow unbaffled LED ring at the mid-radius, for direct-glare comparisons.
    DirectRing {
        /// Radial half-width of the direct LED ring, metres (0.008 by default).
        #[serde(default = "ring_half_width")]
        band_half_width_m: f64,
    },
    /// `calib-light` indirect annular PTFE bowl + outer side wall + inner baffle + 16 LED sectors.
    IndirectAnnular {
        /// Concave bowl rise from `inner_radius_m` to `outer_radius_m`, metres (0.075 by default).
        #[serde(default = "default_bowl_rise")]
        bowl_rise_m: f64,
        /// Vertical outer side-wall height above the bowl rim, metres (0.039 by default).
        #[serde(default = "default_side_wall")]
        side_wall_height_m: f64,
        /// Inner cylindrical matte-black baffle height at `inner_radius_m`, metres (0.071 by default).
        #[serde(default = "default_baffle")]
        baffle_height_m: f64,
        /// Diffuse PTFE reflector albedo at the operating wavelength (0.955 by default).
        #[serde(default = "default_albedo")]
        reflector_albedo: f64,
        /// Optional per-sector relative weights (e.g. 16 sectors for 2-shot multi-shot); `None` = uniform.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sector_weights: Option<Vec<f64>>,
    },
}

impl TableKind {
    fn is_flat(&self) -> bool {
        matches!(self, Self::FlatAnnulus)
    }
}

fn ring_half_width() -> f64 {
    0.008
}

fn default_bowl_rise() -> f64 {
    0.075
}

fn default_side_wall() -> f64 {
    0.039
}

fn default_baffle() -> f64 {
    0.071
}

fn default_albedo() -> f64 {
    0.955
}

fn inner() -> f64 {
    0.125
}

fn outer() -> f64 {
    0.350
}

/// Where the light table is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Placement {
    /// `"auto"`: at the rig's station, the rig looking up through the table's hole: the cameras'
    /// entrance-pupil centroid at the table's centre, their mean optical axis along its normal.
    /// Under an eye-to-hand rig the station is the world; an eye-in-hand rig carries the table
    /// there.
    Auto(Auto),
    /// A pose in the robot's base frame or the rig's.
    Fixed {
        /// The frame `pose` is in.
        frame: PlacementFrame,
        /// The table in that frame (`frame_se3_table`).
        #[schemars(with = "vision_calibration_core::Iso3Schema")]
        pose: Isometry3<f64>,
    },
}

impl Default for Placement {
    fn default() -> Self {
        Self::Auto(Auto::Auto)
    }
}

/// The keyword `"auto"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Auto {
    #[serde(rename = "auto")]
    Auto,
}

/// The frame a fixed table placement is given in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlacementFrame {
    /// The robot's base.
    Base,
    /// The camera rig (the reference camera's frame; a single camera's own).
    Rig,
}

/// The lens beyond what the calibration gives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellOptics {
    /// The f-number.
    pub f_number: f64,
    /// Distance from the image plane to the plane in focus, metres (by default the median
    /// distance from the cameras to the target over the views).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_distance_m: Option<f64>,
    /// The cameras' pixel pitch, metres, when it is not the sensor's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_pitch_m: Option<f64>,
}

/// The target's print.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CellTarget {
    /// `"as_captured"`: the manifest's target.
    AsCaptured(AsCaptured),
    /// Another print, centred where the captured one is.
    Geometry(TargetGeometry),
}

impl Default for CellTarget {
    fn default() -> Self {
        Self::AsCaptured(AsCaptured::AsCaptured)
    }
}

/// The keyword `"as_captured"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AsCaptured {
    #[serde(rename = "as_captured")]
    AsCaptured,
}

/// The target's surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CellSurface {
    /// A library target file (`library/targets/<id>.json`): its surface.
    File(PathBuf),
    /// The surface itself.
    Surface(SurfaceSpec),
}

/// How the cell is rendered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellRender {
    /// Cycles samples per pixel (256 by default).
    #[serde(default = "samples")]
    pub samples: u32,
    /// The images' bit depth (8 by default).
    #[serde(default = "bits")]
    pub bits: u32,
    /// The sensor's temporal noise (shot, dark, read): `on` by default, `off` for a noise-free
    /// linear sensor.
    #[serde(default)]
    pub noise: Noise,
}

impl Default for CellRender {
    fn default() -> Self {
        Self {
            samples: samples(),
            bits: bits(),
            noise: Noise::On,
        }
    }
}

fn samples() -> u32 {
    256
}

fn bits() -> u32 {
    8
}

/// The fewest samples per pixel a covered cell renders cleanly with: light reaches a print under
/// a cover only through the glass, which Cycles samples poorly, and below this the render's
/// noise is several times a sensor's (about 10 % per pixel at 256), so the cell's photometric
/// numbers (contrast, detection rate, detection error) are the render's, not the cell's (G24.5,
/// `docs/measurements/g24_5_cover_study.md`). A misassigned image is not a sample-count effect.
pub const COVER_MIN_SAMPLES: u32 = 1024;

/// The note a replay's report carries when a cell with a cover renders with fewer than
/// [`COVER_MIN_SAMPLES`] samples per output pixel; `None` otherwise. A blurred cell renders at
/// `supersample` times the resolution and averages `supersample²` render pixels into each output
/// pixel (independent estimates, so their noise falls by `supersample`): it renders
/// `samples · supersample²` per output pixel.
#[must_use]
pub fn cover_samples_note(covered: bool, samples: u32, supersample: u32) -> Option<String> {
    let per_pixel = samples.saturating_mul(supersample.max(1).pow(2));
    (covered && per_pixel < COVER_MIN_SAMPLES).then(|| {
        format!(
            "the cell has a cover and renders with {per_pixel} samples per output pixel: under a \
             cover the render's noise is several times a sensor's below {COVER_MIN_SAMPLES} \
             (about 10 % per pixel at 256), so its contrast, detection rate and detection error \
             are the render's, not the cell's; replay with more `--samples` for those"
        )
    })
}

/// A sensor's temporal noise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Noise {
    #[default]
    On,
    Off,
}

/// A cell with its files read: the sensor and the surface.
#[derive(Clone, Debug)]
pub struct ReadCell {
    pub cell: PhotometricCell,
    pub sensor: SensorPart,
    pub surface: SurfaceSpec,
}

/// Read the cell at `path`, and the library files it names.
///
/// # Errors
///
/// If a file does not read or parse, the version is not 1 … [`CELL_VERSION`] (or 1 with a
/// `blur`), a library file holds
/// no sensor or target surface, or a value is out of range.
pub fn read_cell(path: &Path) -> Result<ReadCell> {
    let cell: PhotometricCell = read_json(path, "photometric cell")?;
    let dir = path.parent().unwrap_or(Path::new("."));
    resolve(cell, dir).with_context(|| format!("cell {}", path.display()))
}

/// `cell` with its library files read relative to `dir`.
///
/// # Errors
///
/// As [`read_cell`].
pub fn resolve(cell: PhotometricCell, dir: &Path) -> Result<ReadCell> {
    ensure!(
        (1..=CELL_VERSION).contains(&cell.version),
        "unsupported cell version {} (this build reads 1 … {CELL_VERSION})",
        cell.version
    );
    if let Some(blur) = &cell.blur {
        ensure!(
            cell.version >= 2,
            "a cell with `blur` is version 2 (this one is version {})",
            cell.version
        );
        blur.check()?;
    }
    let t = &cell.table;
    ensure!(
        t.inner_radius_m >= 0.0 && t.outer_radius_m > t.inner_radius_m,
        "the table needs 0 ≤ inner_radius_m < outer_radius_m"
    );
    ensure!(
        t.power_w >= 0.0 && t.power_w.is_finite(),
        "the table's power must be ≥ 0"
    );
    match &t.kind {
        TableKind::FlatAnnulus => {}
        TableKind::DirectRing { band_half_width_m } => {
            ensure!(
                band_half_width_m.is_finite() && *band_half_width_m > 0.0,
                "table.kind.band_half_width_m must be > 0"
            );
        }
        TableKind::IndirectAnnular {
            bowl_rise_m,
            side_wall_height_m,
            baffle_height_m,
            reflector_albedo,
            sector_weights,
        } => {
            ensure!(
                t.inner_radius_m > 0.0,
                "indirect_annular requires inner_radius_m > 0"
            );
            ensure!(
                bowl_rise_m.is_finite()
                    && *bowl_rise_m >= 0.0
                    && side_wall_height_m.is_finite()
                    && *side_wall_height_m >= 0.0
                    && baffle_height_m.is_finite()
                    && *baffle_height_m >= 0.0,
                "indirect_annular heights must be finite and ≥ 0"
            );
            ensure!(
                reflector_albedo.is_finite() && *reflector_albedo > 0.0 && *reflector_albedo <= 1.0,
                "indirect_annular reflector_albedo must be in (0, 1]"
            );
            if let Some(weights) = sector_weights {
                ensure!(
                    !weights.is_empty()
                        && weights.iter().all(|w| w.is_finite() && *w >= 0.0)
                        && weights.iter().sum::<f64>() > 0.0,
                    "indirect_annular sector_weights must be non-empty, non-negative, with sum > 0"
                );
            }
        }
    }
    ensure!(
        cell.ambient_radiance >= 0.0 && cell.ambient_radiance.is_finite(),
        "ambient_radiance must be ≥ 0"
    );
    let o = &cell.optics;
    ensure!(o.f_number > 0.0, "optics.f_number must be > 0");
    if let Some(d) = o.focus_distance_m {
        ensure!(d > 0.0, "optics.focus_distance_m must be > 0");
    }
    if let Some(p) = o.pixel_pitch_m {
        ensure!(p > 0.0, "optics.pixel_pitch_m must be > 0");
    }
    ensure!(
        (1..=16).contains(&cell.render.bits),
        "render.bits must be in 1 … 16"
    );
    ensure!(cell.render.samples > 0, "render.samples must be > 0");
    let sensor = sensor_of(cell.sensor.clone(), dir)?;
    let surface = match &cell.surface {
        CellSurface::Surface(s) => s.clone(),
        CellSurface::File(file) => {
            let (file, item) = crate::library::read_item_file(&dir.join(file))?;
            let Some(part) = item.target else {
                bail!("{}: holds no target", file.display());
            };
            part.surface
                .with_context(|| format!("{}: its target has no surface", file.display()))?
        }
    };
    Ok(ReadCell {
        cell,
        sensor,
        surface,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn minimal() -> serde_json::Value {
        json!({
            "version": 1,
            "table": {"power_w": 2.0},
            "wavelength_nm": 405,
            "sensor": "sensor.json",
            "optics": {"f_number": 4},
            "exposure": {"type": "auto", "min_s": 1e-5, "max_s": 0.1},
            "surface": {"white_reflectance": 0.2, "black_reflectance": 0.025}
        })
    }

    #[test]
    fn defaults_and_the_keyword_variants() {
        let cell: PhotometricCell = serde_json::from_value(minimal()).unwrap();
        assert_eq!(cell.table.inner_radius_m, 0.125);
        assert_eq!(cell.table.outer_radius_m, 0.35);
        assert_eq!(cell.table.placement, Placement::default());
        assert!(matches!(cell.target, CellTarget::AsCaptured(_)));
        assert_eq!(cell.render, CellRender::default());
        assert_eq!(cell.lens_transmission, 1.0);
        let text = serde_json::to_value(&cell).unwrap();
        assert_eq!(text["table"]["placement"], "auto");
        assert_eq!(text["target"], "as_captured");
        let again: PhotometricCell = serde_json::from_value(text.clone()).unwrap();
        assert_eq!(serde_json::to_value(&again).unwrap(), text);

        let mut fixed = minimal();
        fixed["table"]["placement"] = json!({
            "frame": "rig",
            "pose": {"rotation": [0, 0, 0, 1], "translation": [0, 0, 0.02]}
        });
        let cell: PhotometricCell = serde_json::from_value(fixed).unwrap();
        assert!(matches!(
            cell.table.placement,
            Placement::Fixed {
                frame: PlacementFrame::Rig,
                ..
            }
        ));
    }

    #[test]
    fn unknown_keys_and_wrong_keywords_are_refused() {
        let mut extra = minimal();
        extra["table"]["colour"] = json!("blue");
        assert!(serde_json::from_value::<PhotometricCell>(extra).is_err());
        let mut keyword = minimal();
        keyword["table"]["placement"] = json!("automatic");
        assert!(serde_json::from_value::<PhotometricCell>(keyword).is_err());
        let mut top = minimal();
        top["lights"] = json!([]);
        assert!(serde_json::from_value::<PhotometricCell>(top).is_err());
    }

    #[test]
    fn version_two_adds_the_blur_and_version_one_still_reads() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut v1 = minimal();
        v1["sensor"] = json!("library/sensors/imx174.json");
        let cell: PhotometricCell = serde_json::from_value(v1.clone()).unwrap();
        assert!(resolve(cell, &dir).is_ok());
        let mut blurred = v1.clone();
        blurred["blur"] = json!({"floor_sigma_px": 0.4});
        let cell: PhotometricCell = serde_json::from_value(blurred.clone()).unwrap();
        assert!(resolve(cell, &dir).is_err(), "version 1 with a blur");
        blurred["version"] = json!(2);
        let cell: PhotometricCell = serde_json::from_value(blurred).unwrap();
        let read = resolve(cell, &dir).unwrap();
        assert_eq!(read.cell.blur.unwrap().floor_sigma_px, 0.4);
        let mut future = v1;
        future["version"] = json!(3);
        let cell: PhotometricCell = serde_json::from_value(future).unwrap();
        assert!(resolve(cell, &dir).is_err());
    }

    #[test]
    fn a_covered_cell_below_the_cover_samples_is_noted() {
        assert!(
            cover_samples_note(true, 256, 1)
                .unwrap()
                .contains("256 samples per output pixel")
        );
        assert!(cover_samples_note(true, COVER_MIN_SAMPLES, 1).is_none());
        assert!(cover_samples_note(false, 256, 1).is_none());
        // A blurred render at supersample 2 averages 4 render pixels per output pixel.
        assert!(cover_samples_note(true, 256, 2).is_none());
    }

    #[test]
    fn the_example_cells_read() {
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let table = read_cell(&examples.join("cell_table.json")).unwrap();
        assert_eq!(table.surface.white_reflectance, 0.2);
        assert!(table.surface.cover.is_none());
        let cover = read_cell(&examples.join("cell_table_cover.json")).unwrap();
        assert_eq!(cover.surface.cover.unwrap().thickness_m, 0.0016);
        assert_eq!(cover.cell.render.samples, COVER_MIN_SAMPLES);
        let closure = read_cell(&examples.join("cell_closure.json")).unwrap();
        assert_eq!(closure.cell.render.noise, Noise::Off);
        assert!(closure.surface.cover.is_none());
        let blurred = read_cell(&examples.join("cell_table_blur.json")).unwrap();
        let blur = blurred.cell.blur.unwrap();
        assert!(blur.enabled && blur.focus.is_none());
        assert_eq!(blur.supersample, 4);
    }
}
