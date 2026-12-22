//! The light transport and readout of the etendue ecosystem: the closed forms that take light
//! from a source to a pixel's electrons (ADR 0013).
//!
//! This crate is the single home for these formulas, as `etendue-optics` is for the lens and
//! blur: etendue (`etendue-core` re-exports it as `radiometry::*`), and the light-design tools
//! that predict an image's brightness, call it. It depends on `nalgebra` and `libm` only; it does
//! no I/O and draws no entropy, and native and wasm builds agree to the bit (every transcendental
//! is `libm`'s, and every sum has a fixed order). It takes points, normals and plain parameters,
//! never a scene document or a target frame.
//!
//! # Find a function by task
//!
//! - **Irradiance of a source on a surface element of any orientation** (the part of the source
//!   below the element's horizon cut off): a disc, an annulus, an annulus with raised-cosine
//!   edges ([`disc_irradiance_at`], [`annulus_irradiance_at`],
//!   [`tapered_annulus_irradiance_at`]; on an element parallel to the ring the closed forms
//!   [`disc_irradiance`], [`annulus_irradiance`], [`tapered_annulus_irradiance`]); a Lambertian
//!   polygon ([`polygon_irradiance`]); a point source ([`point_irradiance`]); an LED's
//!   cosine-power beam ([`cosine_power_irradiance`], [`cosine_power_exponent`]); a matte box lit
//!   by strips ([`solve_radiosity`], [`Radiosity::irradiance`]). Radiance from power:
//!   [`annulus_radiance`], [`tapered_annulus_radiance`]; soft edges: [`taper_profile`],
//!   [`raised_cosine_ramp`].
//! - **Ink under a cover**: [`PrintTransfer`] (bonded, over an air gap, bare; with the print's
//!   glossy front and the cover's absorption), the refraction shift
//!   ([`cover_refraction_shift`]).
//! - **Reflection at an interface**: [`fresnel_reflectance`], [`fresnel_reflectance_sp`],
//!   [`fresnel_amplitudes_sp`], [`fresnel_hemispherical_reflectance`],
//!   [`fresnel_internal_reflectance`], [`fresnel_conductor_sp`], [`fresnel_f0`]; a GGX lobe
//!   ([`ggx_alpha`], [`ggx_ndf`], [`smith_g1`], [`ggx_reflection`], [`principled_roughness`]).
//! - **Polarising films** on the light and the camera ([`Film`]): [`film_reflectance`],
//!   [`ggx_film_reflection`], [`film_diffuse_transmission`], [`reflected_field`].
//! - **A light mirrored in a target's cover** (the glare criterion): [`evaluate_glare`] with a
//!   [`RayView`] (the camera as its pixel rays; `etendue-core` adapts calibration-rs's model),
//!   [`Plane`], [`MirrorMap`], [`EmitterShape`].
//! - **Radiance to electrons**: [`sensor_irradiance_per_radiance`],
//!   [`paraxial_irradiance_per_radiance`], [`relative_illumination`],
//!   [`electrons_per_radiance_s`], [`pupil_solid_angle_sr`], [`photon_energy_j`], [`qe_at`],
//!   [`curve_at`]; a laser stripe's [`line_density_w_per_m`], [`gaussian_peak_w_per_m2`],
//!   [`pixel_fraction`].
//! - **Readout**: [`signal`] with a [`SensorNoise`] and its inverses ([`exposure_for_snr`],
//!   [`signal_for_snr`], [`saturating_exposure_s`]); EMVA 1288's mean and variance in electrons
//!   and DN ([`readout`], [`Readout`]) and one exposure's digitisation ([`Readout::digitise`]).
//!   Random draws stay with the caller.
//!
//! # Conventions
//!
//! - **Units.** SI: metres, watts, seconds, steradians, electrons. Radiance in W/(m²·sr),
//!   irradiance in W/m².
//! - **Surfaces** are Lambertian unless named otherwise; an emitter emits into the side its `+z`
//!   (or normal) points to. A surface element is given by its point and unit normal, in the
//!   frame of the emitter or the box it is evaluated against.
//! - **Frames.** Poses are `nalgebra` 0.34 isometries named `a_se3_b` (maps b to a), as
//!   calibration-rs names them; converting a light-design tool's own frames is the caller's job.
//! - **nalgebra.** Points, vectors and isometries in this API are `nalgebra` 0.34 types, so a
//!   consumer uses the same `nalgebra` 0.34.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod annulus;
mod annulus_taper;
mod camera_equation;
mod cover;
mod error;
mod fresnel;
mod led;
mod lobe;
mod mirror;
mod polarization;
mod polygon_irradiance;
mod radiosity;
mod readout;
mod signal;
mod tilted;

pub use annulus::{
    INDIRECT_LED_BAND_HEIGHT_M, INDIRECT_LED_BAND_OFFSET_M, annulus_irradiance,
    annulus_irradiance_on_axis, annulus_radiance, disc_irradiance, indirect_annular_led_area,
    indirect_annular_radiance,
};
pub use annulus_taper::{
    raised_cosine_ramp, taper_profile, tapered_annulus_area, tapered_annulus_irradiance,
    tapered_annulus_radiance,
};
pub use camera_equation::{
    electrons_per_radiance_s, paraxial_irradiance_per_radiance, relative_illumination,
    sensor_irradiance_per_radiance,
};
pub use cover::{PrintTransfer, cover_refraction_shift};
pub use error::{Error, Result};
pub use fresnel::{
    fresnel_amplitudes_sp, fresnel_conductor_sp, fresnel_hemispherical_reflectance,
    fresnel_internal_reflectance, fresnel_reflectance, fresnel_reflectance_sp,
};
pub use led::{
    COSINE_POWER_FWHM_RANGE_RAD, cosine_power_exponent, cosine_power_intensity,
    cosine_power_irradiance, point_irradiance,
};
pub use lobe::{fresnel_f0, ggx_alpha, ggx_ndf, ggx_reflection, principled_roughness, smith_g1};
pub use mirror::emitter::{EmitterShape, azimuth_arc};
pub use mirror::footprint::{MirrorMap, Plane, field_on_plane};
pub use mirror::polygon::{
    Pt, clip_convex, clip_half_plane, polygon_area, polygon_contains, polygon_disc_area,
    polygon_radius_range,
};
pub use mirror::{
    Emitter, Glare, GlareCriteria, GlareOptions, GlareTiers, Interface, Pattern, Print, RayView,
    Surround, VeilGrid, evaluate_glare, evaluate_glare_in,
};
pub use polarization::{
    Film, film_diffuse_transmission, film_reflectance, ggx_film_reflection, reflected_field,
};
pub use polygon_irradiance::polygon_irradiance;
pub use radiosity::{
    BoxCavity, BoxFace, BoxIrradiance, BoxPatch, BoxSeen, RADIOSITY_TOLERANCE, Radiosity,
    RectEmitter, solve_radiosity,
};
pub use readout::{Readout, ReadoutLevel, readout};
pub use signal::{
    DEFAULT_REFLECTANCE, LIGHT_SPEED_M_S, PLANCK_J_S, SensorNoise, Signal, curve_at,
    exposure_for_snr, gaussian_peak_w_per_m2, lambertian_radiance, line_density_w_per_m,
    photon_energy_j, pixel_fraction, pupil_solid_angle_sr, qe_at, saturating_exposure_s, signal,
    signal_for_snr,
};
pub use tilted::{annulus_irradiance_at, disc_irradiance_at, tapered_annulus_irradiance_at};
