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
//!   focus scale is, not from the lens or a pupil. Thin-lens users measure the object distance
//!   `d` from the front principal plane H, simulators often from the entrance pupil E;
//!   [`Lens::datum_focus_distance_m`] converts either to `D` exactly ([`FocusReference`]), and
//!   [`CameraOptics::focus_distance_from_m`] gives a camera's focus from any of the three. For a
//!   thin lens (`g = e = 0`) focused at `d`, `D = d + v₀` with `v₀ = f d / (d − f)`.
//! - **The tilt.** [`CameraOptics::physical_tilt`] `[τx, τy]` is the physical sensor's tilt about
//!   S: its axes are the rows of `Ry(τy) · Rx(τx)` with OpenCV's sensor-frame signs, the rotation
//!   calibration-rs's `ScheimpflugParams` uses ([`SensorPlane`]). [`CameraOptics::model_tilt`] is
//!   the tilt a calibration recovers (calibration-rs's model tilt). With `m_p = 1` they are equal;
//!   otherwise pupil magnification moves the plane of best focus through the tilt, and
//!   [`model_tilt_from_physical`] and [`physical_tilt_from_model`] convert: exactly about one
//!   axis (`tan τ = m_p tan τ′`), and about both with a bounded error (no skew-free model holds
//!   such a camera exactly). Tilts are limited to [`MAX_SENSOR_TILT_RAD`] (45°) about each axis.
//! - **Pixels.** The lens axis meets the sensor at the principal point; the image is read out
//!   upright, so pixel `u` grows against the sensor's physical `x` ([`CameraOptics::sensor_point`]).
//!   Distortion is not modelled here: a consumer that needs the footprint in distorted pixels maps
//!   it through its distortion's Jacobian.
//! - **nalgebra.** Points, vectors and matrices in this API are `nalgebra` 0.34 types, so a
//!   consumer uses the same `nalgebra` 0.34 (a second, semver-incompatible `nalgebra` would make
//!   them different types).
//!
//! # Blur
//!
//! What each result is exact for: an **ideal lens** (a collineation: no aberrations, no
//! vignetting), **geometric optics** for defocus, and the **pupil weighting** named
//! ([`PupilWeighting`]).
//!
//! - [`CameraOptics::defocus_footprint`]: the geometric defocus footprint of a point, its
//!   covariance (px²) and its centroid's offset from the chief ray, for any tilt and pupil
//!   magnification. With a uniformly filled pupil it is in closed form; with a point source's or a
//!   Lambertian surface's weighting, by a quadrature with a bounded error (gate G25.1 checks
//!   both against a ray trace).
//! - [`CameraOptics::plane_of_best_focus`]: the conjugate of the sensor plane, in closed form.
//! - [`CameraOptics::blur_budget`]: the blur in calibration-rs's detector vocabulary,
//!   `Σ_det = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I` px², with
//!   `sigma_px = √(tr Σ / 2)` as `PointBlur::sigma_px` ([`BlurBudget`]). It is a model of a
//!   Gaussian-fitting detector, not exact: diffraction enters as the Airy pattern's best-fit
//!   Gaussian, and `k_d` scales the defocus term.
//! - The design tool's diameters: [`CameraOptics::coc_m`] (4σ of the uniformly filled
//!   footprint), [`CameraOptics::airy_diameter_m`] (to the first zero),
//!   [`CameraOptics::depth_of_field`] (along the axis, untilted).
//!
//! ```
//! use etendue_optics::{BlurSettings, CameraOptics, Lens, PupilWeighting};
//! use nalgebra::Point3;
//!
//! // 8 mm at f/4 with pupil magnification 2.3, 3.45 µm pixels, focused at 150 mm from the
//! // image plane, the sensor tilted 5° about x.
//! let lens = Lens::new(0.008, 4.0).with_pupil_magnification(2.3);
//! let optics = CameraOptics::new(lens, 3.45e-6, 0.15, [0.087, 0.0], [720.0, 540.0])?;
//! let point = Point3::new(0.0, 0.01, 0.12);
//! let budget = optics.blur_budget(&point, &BlurSettings::new(550e-9))?;
//! assert!(budget.sigma_px() > budget.defocus.sigma_px());
//!
//! // The same point as an isotropic emitter: σ barely moves, the centroid does.
//! let settings = BlurSettings::new(550e-9).with_pupil_weighting(PupilWeighting::PointSource);
//! let emitter = optics.blur_budget(&point, &settings)?;
//! assert!((emitter.sigma_px() / budget.sigma_px() - 1.0).abs() < 1e-3);
//! assert!(emitter.defocus.centroid_offset_px != budget.defocus.centroid_offset_px);
//! # Ok::<(), etendue_optics::Error>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod blur;
mod budget;
mod camera_optics;
mod error;
mod focus;
mod lens;
mod psf;
mod pupil;
mod tilt;

pub use blur::FocusPlane;
pub use budget::{
    AIRY_SIGMA_PER_LAMBDA_N, BlurBudget, BlurSettings, DEFAULT_DETECTOR_RATIO,
    PIXEL_APERTURE_VARIANCE_PX2,
};
pub use camera_optics::CameraOptics;
pub use error::{Error, Result};
pub use focus::FocusReference;
pub use lens::{CardinalPoints, DepthOfField, Focusing, Lens, SensorPlane};
pub use psf::DefocusFootprint;
pub use pupil::PupilWeighting;
pub use tilt::{MAX_SENSOR_TILT_RAD, model_tilt_from_physical, physical_tilt_from_model};
