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
//!   Any caller with a depth map and a camera can fill it ([`PsfField::set`]) and hand it to the
//!   operator with its own linear image: another simulator needs nothing else of this module.
//! - [`BlurOperator`]: the operator. Each pixel's light is spread over its footprint's shape, the
//!   projective image of a uniform disc recovered from the covariance and centroid and corrected
//!   to have them exactly, at its centroid (scatter: the PSF is the source point's), then the
//!   image is convolved with the Gaussian. On a supersampled input
//!   ([`BlurOperator::apply_supersampled`]) each source is drawn at the coarsest sub-pixel level
//!   that resolves it, and the result is integrated over each pixel. The pixel aperture is
//!   already in the input (the box remap), so the operator adds none (the Keys cubic, `kernel`).
//!   Light from beyond the frame comes from a margin the caller supplies
//!   ([`BlurOperator::apply_with_margin`]).
//! - [`BlurCamera`]: the PSF field of a calibrated camera (it projects with its calibrated model,
//!   distortion included, and takes only its blur from its optics) over planar targets and a
//!   depth map.
//! - `reference` (feature `blur-reference`, and the crate's tests): the exact image of a planar
//!   target by pupil sampling, which the operator is measured against (gate G25.2).
//!
//! Ground truth is not touched: a feature's true pixel stays its chief ray's projection, and a
//! centre shift the blur causes is the detector's bias.

#[cfg(test)]
mod accuracy;
mod camera;
mod field;
mod grid;
mod input;
mod kernel;
mod operator;
#[cfg(any(test, feature = "blur-reference"))]
pub mod reference;
mod shape;

pub use camera::{BlurCamera, BlurSurface, FieldSources, gaussian_sigma_px};
pub use field::PsfField;
pub use input::{remap_depth, remap_subpixels};
pub use operator::{BlurOperator, DEFAULT_LEVEL_SIGMA_PX};
