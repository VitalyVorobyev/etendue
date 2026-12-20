//! The criterion's inputs and results: the emitter, the print and its interface, the pattern,
//! the camera as its pixel rays, the thresholds and sampling options, and what one view gives.

use nalgebra::{Isometry3, Vector3};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::emitter::EmitterShape;

/// A flat Lambertian emitter posed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct Emitter {
    /// Its pose; it lies in its `z = 0` plane and emits along +Z.
    pub world_se3_light: Isometry3<f64>,
    /// The radiance of its full part, W/(m²·sr).
    pub radiance: f64,
    /// Its shape.
    pub shape: EmitterShape,
}

impl Emitter {
    /// The emitter at `world_se3_light` of full `radiance` (W/(m²·sr)) and `shape`.
    #[must_use]
    pub const fn new(world_se3_light: Isometry3<f64>, radiance: f64, shape: EmitterShape) -> Self {
        Self {
            world_se3_light,
            radiance,
            shape,
        }
    }
}

/// The specular interface over a print.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Interface {
    /// A matte print: nothing mirrors.
    None,
    /// A transparent cover on the print: it mirrors at its top face.
    Cover {
        /// Refractive index.
        index: f64,
        /// Thickness, metres: the mirror lies this far above the pattern.
        thickness_m: f64,
        /// A polished top (an anti-glare one spreads the mirror image into a lobe, which this
        /// criterion does not model).
        clear: bool,
    },
    /// The print's own glossy front (an e-paper's film), of a lobe this criterion takes as a
    /// mirror.
    Front {
        /// Refractive index.
        index: f64,
    },
}

/// A target's print as the criterion takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct Print {
    /// Diffuse reflectance of the light state.
    pub white: f64,
    /// Diffuse reflectance of the dark state.
    pub black: f64,
    /// Its specular interface.
    pub interface: Interface,
}

impl Print {
    /// A print of diffuse reflectances `white` and `black` under `interface`.
    #[must_use]
    pub const fn new(white: f64, black: f64, interface: Interface) -> Self {
        Self {
            white,
            black,
            interface,
        }
    }
}

/// A target's planar pattern posed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Pattern {
    /// The target's pose; the pattern lies in its `z = 0` plane, facing +Z.
    pub world_se3_target: Isometry3<f64>,
    /// The pattern's rectangle `[x0, y0, x1, y1]` in the target frame, metres.
    pub rect_m: [f64; 4],
    /// The pattern's feature pitch, metres (the step the veil's gradient is taken over).
    pub pitch_m: f64,
}

impl Pattern {
    /// The pattern of the target at `world_se3_target` over `rect_m` (`[x0, y0, x1, y1]`, target
    /// frame) with feature pitch `pitch_m`.
    #[must_use]
    pub const fn new(world_se3_target: Isometry3<f64>, rect_m: [f64; 4], pitch_m: f64) -> Self {
        Self {
            world_se3_target,
            rect_m,
            pitch_m,
        }
    }
}

/// A camera at a pose as the criterion sees through it: the world direction of each pixel's ray,
/// its image size, its projection frame (the entrance pupil) in the world. The rays carry the
/// camera model (distortion, sensor tilt); etendue-core's `radiometry::mirror::View` builds them
/// from calibration-rs's back-projection.
#[derive(Clone, Copy)]
pub struct RayView<'a> {
    /// The world direction of the ray of pixel `[u, v]` (integer pixel centres) from the
    /// projection frame's origin; any length.
    pub pixel_ray: &'a dyn Fn([f64; 2]) -> Vector3<f64>,
    /// Image size, pixels.
    pub resolution: [u32; 2],
    /// The projection frame's pose: its origin is the entrance pupil.
    pub world_se3_camera: Isometry3<f64>,
}

impl core::fmt::Debug for RayView<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RayView")
            .field("resolution", &self.resolution)
            .field("world_se3_camera", &self.world_se3_camera)
            .finish_non_exhaustive()
    }
}

/// The thresholds of tiers 2 and 3.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct GlareCriteria {
    /// Tier 2 passes when no hard edge is in the footprint and the veil changes by at most this
    /// share of the white's radiance across one pitch.
    #[cfg_attr(feature = "serde", serde(default = "default_gradient"))]
    pub max_gradient: f64,
    /// Tier 3 passes when the contrast with the veil is at least this everywhere in view.
    #[cfg_attr(feature = "serde", serde(default = "default_contrast"))]
    pub min_contrast: f64,
}

fn default_gradient() -> f64 {
    0.05
}

fn default_contrast() -> f64 {
    2.0
}

impl GlareCriteria {
    /// Thresholds: tier 2's `max_gradient`, tier 3's `min_contrast`.
    #[must_use]
    pub const fn new(max_gradient: f64, min_contrast: f64) -> Self {
        Self {
            max_gradient,
            min_contrast,
        }
    }
}

impl Default for GlareCriteria {
    fn default() -> Self {
        Self {
            max_gradient: default_gradient(),
            min_contrast: default_contrast(),
        }
    }
}

/// How finely [`evaluate_glare`](crate::evaluate_glare) samples.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(deny_unknown_fields)
)]
#[non_exhaustive]
pub struct GlareOptions {
    /// Samples of the image border per side, for the footprint polygon.
    #[cfg_attr(feature = "serde", serde(default = "default_border"))]
    pub border_samples: u32,
    /// Columns of the image grid the veil is sampled on (rows follow the image's aspect).
    #[cfg_attr(feature = "serde", serde(default = "default_cols"))]
    pub grid_cols: u32,
    /// The irradiance is computed every this many grid samples and interpolated between (it
    /// varies slowly; 1 computes it at every sample).
    #[cfg_attr(feature = "serde", serde(default = "default_stride"))]
    pub irradiance_stride: u32,
    /// Return the sampled veil per grid cell ([`Glare::grid`]).
    #[cfg_attr(feature = "serde", serde(default))]
    pub keep_grid: bool,
    /// The tiers' thresholds.
    #[cfg_attr(feature = "serde", serde(default))]
    pub criteria: GlareCriteria,
    /// A uniform ambient light, W/(m²·sr) (0: none; the scene's `ambient`). See the module docs.
    #[cfg_attr(feature = "serde", serde(default))]
    pub ambient_radiance: f64,
}

fn default_border() -> u32 {
    16
}

fn default_cols() -> u32 {
    64
}

fn default_stride() -> u32 {
    4
}

impl Default for GlareOptions {
    fn default() -> Self {
        Self {
            border_samples: default_border(),
            grid_cols: default_cols(),
            irradiance_stride: default_stride(),
            keep_grid: false,
            criteria: GlareCriteria::default(),
            ambient_radiance: 0.0,
        }
    }
}

/// Which tiers a view passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct GlareTiers {
    /// 1: the light is not mirrored in view.
    pub dark_field: bool,
    /// 2: dark field, or a veil with no edge across the pattern.
    pub edge_free: bool,
    /// 3: the contrast with the veil is at least the criterion's.
    pub contrast: bool,
}

/// The veil sampled on the image grid: per cell, row by row, `255` where the cell does not see
/// the pattern, else the veil's share of the white's radiance, `Lₘ / (L_w + Lₘ)`, in 254ths.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct VeilGrid {
    /// Columns.
    pub cols: u32,
    /// Rows.
    pub rows: u32,
    /// `cols × rows` cells.
    pub veil: Vec<u8>,
}

/// The glare criterion of one camera at one pose, for one emitter.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Glare {
    /// The camera sees the pattern's specular interface, and its mirror image of the pupil is
    /// above the emitter: a reflection is possible.
    pub reflects: bool,
    /// Area of the pattern in view, m².
    pub visible_area_m2: f64,
    /// Area of the mirror footprint on the emitter's plane, m².
    pub footprint_area_m2: f64,
    /// Tier 1: the footprint's share of its area on the emitter.
    pub overlap_fraction: f64,
    /// The share of the pattern in view (image area) that the veil covers.
    pub veiled_fraction: f64,
    /// An annulus: the footprint's nearest and farthest distance from the emitter's axis, m. Zero
    /// overlap needs an inner radius at least the farthest.
    pub radius_range_m: Option<[f64; 2]>,
    /// The azimuths of the emitter the footprint covers, degrees counter-clockwise from the
    /// emitter frame's +x, `[start, end]` (`end` may pass 360).
    pub azimuth_deg: Option<[f64; 2]>,
    /// Tier 2: a hard edge of the emitter crosses the footprint.
    pub hard_edge: bool,
    /// Tier 2: the veil's largest change across one pitch, relative to the veiled white.
    pub max_gradient: f64,
    /// Tier 3: the lowest contrast `(L_w + Lₘ)/(L_b + Lₘ)` in view (`None`: no pattern in view).
    pub contrast_min: Option<f64>,
    /// Tier 3: the median contrast in view.
    pub contrast_median: Option<f64>,
    /// The print's contrast without the veil, the cover's transfer included.
    pub contrast_unveiled: f64,
    /// The tiers this view passes.
    pub tiers: GlareTiers,
    /// The footprint polygon on the emitter's plane, world points.
    pub footprint: Vec<[f64; 3]>,
    /// The footprint's share of the emitter as convex pieces, world points.
    pub overlap: Vec<Vec<[f64; 3]>>,
    /// The veil per image cell, with [`GlareOptions::keep_grid`].
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub grid: Option<VeilGrid>,
}

impl Glare {
    /// No pattern in view, or nothing mirrored.
    pub(super) fn none(contrast_unveiled: f64, criteria: &GlareCriteria) -> Self {
        Self {
            reflects: false,
            visible_area_m2: 0.0,
            footprint_area_m2: 0.0,
            overlap_fraction: 0.0,
            veiled_fraction: 0.0,
            radius_range_m: None,
            azimuth_deg: None,
            hard_edge: false,
            max_gradient: 0.0,
            contrast_min: None,
            contrast_median: None,
            contrast_unveiled,
            tiers: GlareTiers {
                dark_field: true,
                edge_free: true,
                contrast: contrast_unveiled >= criteria.min_contrast,
            },
            footprint: Vec::new(),
            overlap: Vec::new(),
            grid: None,
        }
    }
}
