//! The optical model: [`PhysicalCamera`] (ADR 0008), a body (mechanical frame) with a sensor and
//! a thick lens with pupils, focused at a distance. It owns every conversion between the
//! mechanical frame and the lens's optical points, and gives the equivalent calibration-rs
//! pinhole, projection, blur and depth of field.
//!
//! - [`lens`] — the lens, its optical points, the sensor plane.
//! - [`camera_optics`] — [`CameraOptics`]: the lens and sensor placed in the mechanical frame,
//!   images and sensor points.
//! - [`blur`] — blur on a [`CameraOptics`] as the design tool's diameters: the circle of
//!   confusion, the plane of best focus, the depth of field, the Airy disc.
//! - [`psf`] — the geometric defocus footprint: its second moments and centroid, in closed form.
//! - [`budget`] — the blur budget in the detectors' vocabulary: a covariance in px², with
//!   diffraction, a floor, the pixel and the detector constant.
//! - [`camera`] — [`PhysicalCamera`]: a [`CameraOptics`] and its equivalent calibration-rs
//!   pinhole.
//! - [`equivalent`] — the thin lens of a calibrated camera (P24d).
//! - [`paraxial`] — a paraxial ray trace through a [`PhysicalCamera`]: the reference its closed
//!   forms are tested against, and the ray fans for drawing.
//!
//! The thick-lens circle-of-confusion formulas of the egui era (`coc`, `ThickLens`, the Gaussian
//! PSF) were removed in P19f: nothing used them once `PhysicalCamera` replaced them. Their
//! derivation stays in `docs/derivations/scheimpflug_pobf.md`.

pub mod blur;
pub mod budget;
pub mod camera;
pub mod camera_optics;
pub mod equivalent;
pub mod lens;
pub mod paraxial;
pub mod psf;

pub use blur::FocusPlane;
pub use budget::{
    AIRY_SIGMA_PER_LAMBDA_N, BlurBudget, BlurSettings, DEFAULT_DETECTOR_RATIO,
    PIXEL_APERTURE_VARIANCE_PX2,
};
pub use camera::PhysicalCamera;
pub use camera_optics::CameraOptics;
pub use equivalent::thin_lens_optics;
pub use lens::{CardinalPoints, DepthOfField, Focusing, Lens, SensorPlane};
pub use psf::DefocusFootprint;
