//! Image blur (P25b, feature `images`): defocus over a scene's depth, diffraction and a
//! per-camera floor, applied to a remapped linear-radiance image before the sensor model.
//!
//! The math of the blur is `etendue-optics`'s (ADR 0012): each pixel's defocus PSF is the
//! geometric footprint of the scene point it sees (`CameraOptics::defocus_footprint`: its
//! covariance and its centroid's offset from the chief ray, with the pupil filled as the surface
//! fills it), and the rest is a Gaussian of `√(σ_airy² + σ_floor²)`. This module turns that into
//! an image operator:
//!
//! - [`PsfField`]: the per-pixel defocus PSF (covariance, centroid offset), in the image's pixels.
//!   Any caller with a depth map and a camera can fill it.
//! - [`BlurOperator`]: the operator. Each pixel's light is spread over a uniform ellipse with its
//!   PSF's covariance, at its centroid (scatter: the PSF is the source point's), then the image is
//!   convolved with the Gaussian. The pixel aperture is already in the input (the box remap), so
//!   the operator adds none ([`keys`]: why the Keys cubic).
//! - [`BlurCamera`]: the PSF field of a calibrated camera (it projects with its calibrated model,
//!   distortion included, and takes only its blur from its optics) over planar targets and a
//!   depth map.
//! - [`reference`]: the exact image of a planar target by pupil sampling, which the operator is
//!   measured against (gate G25.2).
//!
//! Ground truth is not touched: a feature's true pixel stays its chief ray's projection, and a
//! centre shift the blur causes is the detector's bias.

#[cfg(test)]
mod accuracy;
mod camera;
mod field;
mod input;
mod kernel;
mod operator;
pub mod reference;
mod shape;

pub use camera::{BlurCamera, BlurSurface, FieldSources, GRID_STEP_PX};
pub use field::PsfField;
pub use input::{remap_depth, remap_subpixels};
pub use kernel::{DEFAULT_NODE_SPACING_PX, gaussian_taps, keys};
pub use operator::{BlurOperator, DEFAULT_LEVEL_SIGMA_PX, box_down};
