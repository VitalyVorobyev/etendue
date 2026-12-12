//! The optical model: [`PhysicalCamera`] (ADR 0008), a body (mechanical frame) with a sensor and
//! a thick lens with pupils, focused at a distance. It owns every conversion between the
//! mechanical frame and the lens's optical points, and gives the equivalent calibration-rs
//! pinhole, projection, blur and depth of field.
//!
//! - [`lens`] — the lens, its optical points, the sensor plane.
//! - [`camera_optics`] — [`CameraOptics`]: the lens and sensor placed in the mechanical frame,
//!   images and sensor points.
//! - [`blur`] — blur on a [`CameraOptics`]: the circle of confusion, the plane of best focus,
//!   the depth of field, the Airy disc.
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
pub mod camera;
pub mod camera_optics;
pub mod equivalent;
pub mod lens;
pub mod paraxial;

pub use camera::PhysicalCamera;
pub use camera_optics::CameraOptics;
pub use equivalent::thin_lens_optics;
pub use lens::{CardinalPoints, DepthOfField, Focusing, Lens, SensorPlane};
