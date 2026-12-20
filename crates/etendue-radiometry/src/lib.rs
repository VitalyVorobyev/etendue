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
//! # What it holds
//!
//! - **A pixel's signal** (the laser stripe's chain, P22b): the line's density and a Gaussian
//!   stripe's peak irradiance, a Lambertian surface's radiance ([`lambertian_radiance`]), the
//!   entrance pupil's solid angle ([`pupil_solid_angle_sr`]), photons to electrons with dark
//!   current, shot and read noise and the full well ([`signal`], [`SensorNoise`]), and their
//!   inverses for a target SNR ([`exposure_for_snr`], [`saturating_exposure_s`]).
//! - **Fresnel and a print under a cover**: unpolarised Fresnel reflectance
//!   ([`fresnel_reflectance`]) and its hemispherical and internal averages, and what a clear
//!   cover in optical contact does to a diffuse print's radiance (Saunderson,
//!   [`PrintTransfer`]); a specular lobe's GGX roughness and BRDF ([`ggx_alpha`],
//!   [`ggx_reflection`]).
//! - **Lambertian annuli** (the light table, P24): radiance from power, the irradiance of a disc
//!   or an annulus on a parallel element ([`annulus_irradiance`]), and with soft (raised-cosine)
//!   edges ([`tapered_annulus_irradiance`], P27).
//! - **The radiosity of a matte box** lit by rectangular strips ([`solve_radiosity`], P28): wall
//!   radiance, the irradiance of a surface element inside, what a ray sees.
//! - **The mirror criterion** (P27): where a camera sees a light mirrored in a target's clear
//!   cover, and what the veil does to the print's contrast ([`evaluate_glare`]). The camera
//!   enters as its pixel rays ([`RayView`]), so the criterion needs no camera model;
//!   `etendue-core` adapts calibration-rs's.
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
mod error;
mod lobe;
mod mirror;
mod polygon_irradiance;
mod radiosity;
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
pub use error::{Error, Result};
pub use lobe::{fresnel_f0, ggx_alpha, ggx_reflection, principled_roughness};
pub use mirror::emitter::{EmitterShape, azimuth_arc};
pub use mirror::footprint::{MirrorMap, Plane, field_on_plane};
pub use mirror::fresnel::{
    PrintTransfer, hemispherical_reflectance as fresnel_hemispherical_reflectance,
    internal_reflectance as fresnel_internal_reflectance, reflectance as fresnel_reflectance,
};
pub use mirror::polygon::{
    Pt, area as polygon_area, clip_convex, clip_half_plane, contains as polygon_contains,
    disc_area as polygon_disc_area, radius_range as polygon_radius_range,
};
pub use mirror::{
    Criteria as GlareCriteria, Emitter, Glare, Interface, Options as GlareOptions, Pattern, Print,
    RayView, Surround, Tiers as GlareTiers, VeilGrid, evaluate as evaluate_glare,
    evaluate_in as evaluate_glare_in,
};
pub use polygon_irradiance::polygon_irradiance;
pub use radiosity::{
    BoxCavity, Face as BoxFace, Irradiance as BoxIrradiance, Patch as BoxPatch, Radiosity,
    RectEmitter, Seen as BoxSeen, TOLERANCE as RADIOSITY_TOLERANCE, solve as solve_radiosity,
};
pub use signal::{
    DEFAULT_REFLECTANCE, LIGHT_SPEED_M_S, PLANCK_J_S, SensorNoise, Signal, exposure_for_snr,
    gaussian_peak_w_per_m2, lambertian_radiance, line_density_w_per_m, photon_energy_j,
    pixel_fraction, pupil_solid_angle_sr, qe_at, saturating_exposure_s, signal, signal_for_snr,
};
pub use tilted::{annulus_irradiance_at, disc_irradiance_at, tapered_annulus_irradiance_at};
