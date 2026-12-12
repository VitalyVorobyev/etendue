//! The lens and blur model of the etendue ecosystem: an ideal thick lens with pupils, focused,
//! behind a possibly tilted sensor, and the blur it gives a point (ADR 0012).
//!
//! This crate is the single home for lens and blur math: etendue's camera model
//! (`etendue-core`'s `PhysicalCamera` adds the calibration-rs pinhole on top), and the simulators
//! that predict blur, call it. It depends on `nalgebra` and `libm` only; it does no I/O and draws
//! no entropy, and native and wasm builds agree to the bit (every transcendental is `libm`'s).
//!
//! # Conventions
//!
//! - **Units.** Lengths in metres, angles in radians, wavelengths in metres. Blur on the image is
//!   in pixels: σ in px, covariances in px².
//! - **The mechanical frame M** is where a camera body is placed, and where every point is given.
//!   Its origin is the image-plane datum S (where the lens axis meets the nominal image plane);
//!   its axes are calibration-rs's (OpenCV's): `+z` along the lens axis toward the object, `+x`
//!   along the sensor rows, `+y` down. The lens's points (principal points H′ and H, pupils E′ and
//!   E, focal points) lie on M's `z` axis ([`CardinalPoints`]). The pinhole's centre of
//!   projection is the entrance pupil E: [`CameraOptics::mech_se3_projection`].
//! - **The lens** ([`Lens`]): focal length `f`, f-number `N` (entrance pupil diameter `f / N`),
//!   principal-plane gap `g = z_H − z_H′`, and entrance pupil position `e = z_E − z_H`. The pupil
//!   magnification is `m_p = f / (f − e)`; for a lens known by its `m_p`, `e = f (1 − 1/m_p)`.
//! - **The focus distance** `D` is measured from S to the plane in focus on the axis, as a lens's
//!   focus scale is, not from the lens or a pupil. For a thin lens at the projection centre
//!   (`g = e = 0`) focused at `s₀` from the lens, `D = s₀ + v₀` with `v₀ = f s₀ / (s₀ − f)`.
//! - **The tilt** `[τx, τy]` is the physical sensor's tilt about S: its axes are the rows of
//!   `Ry(τy) · Rx(τx)` with OpenCV's sensor-frame signs, the rotation calibration-rs's
//!   `ScheimpflugParams` uses ([`SensorPlane`]). With `m_p = 1` it equals calibration-rs's
//!   (model) tilt; with `m_p ≠ 1` and a tilt about one axis, `tan τ′ = tan τ / m_p`. So a
//!   calibrated tilt τ′ is a physical tilt `atan(m_p tan τ′)`: pupil magnification moves the
//!   plane of best focus through the tilt.
//! - **Pixels.** The lens axis meets the sensor at the principal point; the image is read out
//!   upright, so pixel `u` grows against the sensor's physical `x` ([`CameraOptics::sensor_point`]).
//!   Distortion is not modelled here: a consumer that needs the footprint in distorted pixels maps
//!   it through its distortion's Jacobian.
//!
//! # Blur
//!
//! - [`CameraOptics::defocus_footprint`]: the geometric defocus footprint of a point, its
//!   covariance (px²) and its centroid's offset from the chief ray, exact in closed form for any
//!   tilt and pupil magnification (gate G25.1).
//! - [`CameraOptics::plane_of_best_focus`]: the conjugate of the sensor plane.
//! - [`CameraOptics::blur_budget`]: the blur in calibration-rs's detector vocabulary,
//!   `Σ_det = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I` px², with
//!   `sigma_px = √(tr Σ / 2)` as `PointBlur::sigma_px` (the [`budget`] module).
//! - The design tool's diameters: [`CameraOptics::coc_m`] (4σ of the footprint),
//!   [`CameraOptics::airy_diameter_m`] (to the first zero), [`CameraOptics::depth_of_field`].
//!
//! ```
//! use etendue_optics::{BlurSettings, CameraOptics, Focusing, Lens};
//! use nalgebra::Point3;
//!
//! // 8 mm at f/4 with pupil magnification 2.3, 3.45 µm pixels, focused at 150 mm from the
//! // image plane, the sensor tilted 5° about x.
//! let f = 0.008;
//! let lens = Lens {
//!     focal_length_m: f,
//!     f_number: 4.0,
//!     principal_gap_m: 0.0,
//!     entrance_pupil_m: f * (1.0 - 1.0 / 2.3),
//!     focusing: Focusing::Unit,
//! };
//! let optics = CameraOptics::new(lens, 3.45e-6, 0.15, [0.087, 0.0], [720.0, 540.0])?;
//! let budget = optics.blur_budget(&Point3::new(0.0, 0.01, 0.12), &BlurSettings::new(550e-9))?;
//! assert!(budget.sigma_px() > budget.defocus.sigma_px());
//! # Ok::<(), etendue_optics::Error>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod blur;
pub mod budget;
pub mod camera_optics;
mod error;
pub mod lens;
pub mod psf;

pub use blur::FocusPlane;
pub use budget::{
    AIRY_SIGMA_PER_LAMBDA_N, BlurBudget, BlurSettings, DEFAULT_DETECTOR_RATIO,
    PIXEL_APERTURE_VARIANCE_PX2,
};
pub use camera_optics::CameraOptics;
pub use error::{Error, Result};
pub use lens::{CardinalPoints, DepthOfField, Focusing, Lens, SensorPlane};
pub use psf::DefocusFootprint;
