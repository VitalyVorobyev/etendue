//! Image blur (P25b): defocus over a scene's depth, diffraction and a per-camera floor, applied
//! to a remapped linear-radiance image before the sensor model. The operator and its input
//! (`BlurOperator`, `remap_subpixels`, `remap_depth`) are behind feature `images`; the PSF of a
//! camera's pixels ([`BlurCamera`], [`PsfField`], [`kernel_outline`]) is not, so the studio's
//! kernel (`etendue-wasm`) previews a camera's blur without rendering.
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
//!   depth map; and, for a preview without an image, its PSF pixel by pixel on one plane
//!   ([`BlurCamera::psf_on_surface`]), the line where its plane of best focus crosses that plane
//!   ([`BlurCamera::focus_line`]) and the outline of the kernel the operator draws
//!   ([`kernel_outline`]).
//! - `reference` (feature `blur-reference`, and the crate's tests): the exact image of a planar
//!   target by pupil sampling, which the operator is measured against (gate G25.2).
//!
//! Ground truth is not touched: a feature's true pixel stays its chief ray's projection, and a
//! centre shift the blur causes is the detector's bias.

#[cfg(all(test, feature = "images"))]
mod accuracy;
mod camera;
mod field;
mod grid;
#[cfg(feature = "images")]
mod input;
#[cfg(feature = "images")]
mod kernel;
#[cfg(feature = "images")]
mod operator;
#[cfg(any(test, feature = "blur-reference"))]
pub mod reference;
mod shape;

pub use camera::{BlurCamera, BlurSurface, FieldSources, SurfacePsf, gaussian_sigma_px};
pub use field::PsfField;
#[cfg(feature = "images")]
pub use input::{remap_depth, remap_subpixels};
#[cfg(feature = "images")]
pub use operator::{BlurOperator, DEFAULT_LEVEL_SIGMA_PX};
pub use shape::kernel_outline;
