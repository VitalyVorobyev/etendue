//! The optical model: [`PhysicalCamera`] (ADR 0008), a body (mechanical frame) with a sensor and
//! a thick lens with pupils, focused at a distance, and its equivalent calibration-rs pinhole.
//!
//! The optics themselves (the lens, its points, the sensor, images, the defocus footprint, the
//! plane of best focus, the blur budget) are the `etendue-optics` crate's, the ecosystem's single
//! home for lens and blur math (ADR 0012). They are re-exported here, so
//! `etendue_core::optics::CameraOptics`, `Lens`, `BlurBudget`, … name the same types.
//!
//! - [`camera`] — [`PhysicalCamera`]: a [`CameraOptics`] and its equivalent calibration-rs
//!   pinhole, and projection through it.
//! - [`equivalent`] — the thin lens of a calibrated camera (P24d).
//! - [`paraxial`] — a paraxial ray trace through a [`PhysicalCamera`]: the reference its closed
//!   forms are tested against, and the ray fans for drawing.
//!
//! The thick-lens circle-of-confusion formulas of the egui era (`coc`, `ThickLens`, the Gaussian
//! PSF) were removed in P19f: nothing used them once `PhysicalCamera` replaced them. Their
//! derivation stays in `docs/derivations/scheimpflug_pobf.md`.

pub mod camera;
pub mod equivalent;
pub mod paraxial;

pub use camera::PhysicalCamera;
pub use equivalent::{blur_optics, thin_lens_optics};
pub use etendue_optics::{
    AIRY_SIGMA_PER_LAMBDA_N, BlurBudget, BlurSettings, CameraOptics, CardinalPoints,
    DEFAULT_DETECTOR_RATIO, DefocusFootprint, DepthOfField, FocusPlane, FocusReference, Focusing,
    Lens, MAX_SENSOR_TILT_RAD, PIXEL_APERTURE_VARIANCE_PX2, PupilWeighting, SensorPlane,
    model_tilt_from_physical, physical_tilt_from_model,
};
